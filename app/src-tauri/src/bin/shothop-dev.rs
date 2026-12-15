//! `shothop-dev`: runs the screenshot pipeline without the app window.
//! A developer tool for end-to-end tests and latency checks; it isn't part
//! of the installer (built only with `--features dev-cli`).
//!
//! ```text
//! shothop-dev watch [--once] [--timeout SECS] [--serial SERIAL] [--adb PATH]
//!                   [--save-dir DIR | --no-save] [--folder PHONE_PATH]...
//! shothop-dev simulate [--count N] [--width W] [--height H] [--memory-clipboard]
//! shothop-dev wifi cable [--serial USB_SERIAL] [--adb PATH]
//! shothop-dev wifi drop-test --address IP:PORT [--timeout SECS] [--adb PATH]
//! shothop-dev iphone --token TOKEN [--port PORT] [--count N] [--timeout SECS]
//!                    [--save-dir DIR]
//! ```
//!
//! `iphone` turns on the iPhone receiver with the given pairing token and
//! the real clipboard, prints `listening: PORT` once it listens, then
//! `copied NAME WxH latency_ms=MS` for each screenshot received, and exits
//! 0 after `--count` of them (1 by default) or 1 after `--timeout` (60 s).
//!
//! `wifi cable` runs the cable-once setup on the USB phone and prints
//! `wifi-serial: IP:PORT`. `wifi drop-test` drops the Wi-Fi connection with
//! `adb disconnect` and times how long ShotHop's reconnect takes (it fails
//! past `--timeout`, 10 s by default).
//!
//! `watch --once` exits 0 after the first new screenshot reaches the
//! clipboard and prints its latency. Exit codes: 0 done, 1 failed or timed
//! out, 2 bad arguments.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use shothop_lib::adb::manager::POLL_INTERVAL;
use shothop_lib::adb::{Adb, Device, DeviceManager, DeviceState, ProcessRunner, Transport};
use shothop_lib::screenshot::listing::valid_phone_id;
use shothop_lib::screenshot::save::default_save_dir;
use shothop_lib::screenshot::sim::{MemoryClipboard, SimulatedSource, tagged_png};
use shothop_lib::screenshot::{
    AdbSource, ClipboardSink, DEFAULT_FOLDERS, Pipeline, PipelineConfig, PipelineEvent,
    SystemClipboard, WATCH_INTERVAL,
};
use shothop_lib::wifi::{
    ConnectionMode, MemoryStore, PairMethod, SavedPhone, Timing, WifiManager, WifiSettings,
};
use tokio::sync::mpsc;

const USAGE: &str = "usage:
  shothop-dev watch [--once] [--timeout SECS] [--serial SERIAL] [--adb PATH]
                    [--save-dir DIR | --no-save] [--folder PHONE_PATH]...
  shothop-dev simulate [--count N] [--width W] [--height H] [--memory-clipboard]
  shothop-dev wifi cable [--serial USB_SERIAL] [--adb PATH]
  shothop-dev wifi drop-test --address IP:PORT [--timeout SECS] [--adb PATH]
  shothop-dev iphone --token TOKEN [--port PORT] [--count N] [--timeout SECS] [--save-dir DIR]";

#[derive(Debug, Default)]
struct WatchArgs {
    once: bool,
    timeout: Option<Duration>,
    serial: Option<String>,
    adb: Option<PathBuf>,
    save_dir: Option<PathBuf>,
    no_save: bool,
    folders: Vec<String>,
}

#[derive(Debug)]
struct SimulateArgs {
    count: u32,
    width: u32,
    height: u32,
    memory_clipboard: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum WifiAction {
    Cable { serial: Option<String> },
    DropTest { address: String, timeout: Duration },
}

#[derive(Debug)]
struct WifiArgs {
    action: WifiAction,
    adb: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
struct IphoneArgs {
    token: String,
    port: u16,
    count: u32,
    timeout: Duration,
    save_dir: Option<PathBuf>,
}

#[derive(Debug)]
enum Cmd {
    Watch(WatchArgs),
    Simulate(SimulateArgs),
    Wifi(WifiArgs),
    Iphone(IphoneArgs),
}

fn parse_args(args: &[String]) -> Result<Cmd, String> {
    let (cmd, rest) = args.split_first().ok_or("no command given")?;
    let mut it = rest.iter();
    let value = |flag: &str, it: &mut std::slice::Iter<'_, String>| {
        it.next()
            .cloned()
            .ok_or_else(|| format!("{flag} needs a value"))
    };
    let number = |flag: &str, v: String| {
        v.parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("{flag} needs a positive whole number, not {v:?}"))
    };
    match cmd.as_str() {
        "watch" => {
            let mut w = WatchArgs::default();
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--once" => w.once = true,
                    "--timeout" => {
                        let secs = number(flag, value(flag, &mut it)?)?;
                        w.timeout = Some(Duration::from_secs(u64::from(secs)));
                    }
                    "--serial" => w.serial = Some(value(flag, &mut it)?),
                    "--adb" => w.adb = Some(value(flag, &mut it)?.into()),
                    "--save-dir" => w.save_dir = Some(value(flag, &mut it)?.into()),
                    "--no-save" => w.no_save = true,
                    "--folder" => w.folders.push(value(flag, &mut it)?),
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            if w.no_save && w.save_dir.is_some() {
                return Err("use either --save-dir or --no-save".into());
            }
            Ok(Cmd::Watch(w))
        }
        "simulate" => {
            let mut s = SimulateArgs {
                count: 20,
                width: 1080,
                height: 2400,
                memory_clipboard: false,
            };
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--count" => s.count = number(flag, value(flag, &mut it)?)?,
                    "--width" => s.width = number(flag, value(flag, &mut it)?)?,
                    "--height" => s.height = number(flag, value(flag, &mut it)?)?,
                    "--memory-clipboard" => s.memory_clipboard = true,
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            Ok(Cmd::Simulate(s))
        }
        "wifi" => {
            let action = it
                .next()
                .ok_or("wifi needs `cable` or `drop-test`")?
                .clone();
            let mut serial = None;
            let mut address = None;
            let mut timeout = Duration::from_secs(10);
            let mut adb = None;
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--serial" if action == "cable" => serial = Some(value(flag, &mut it)?),
                    "--address" if action == "drop-test" => {
                        address = Some(value(flag, &mut it)?);
                    }
                    "--timeout" if action == "drop-test" => {
                        timeout = Duration::from_secs(number(flag, value(flag, &mut it)?)?.into());
                    }
                    "--adb" => adb = Some(value(flag, &mut it)?.into()),
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            let action = match action.as_str() {
                "cable" => WifiAction::Cable { serial },
                "drop-test" => WifiAction::DropTest {
                    address: address.ok_or("drop-test needs --address")?,
                    timeout,
                },
                other => return Err(format!("unknown wifi action {other:?}")),
            };
            Ok(Cmd::Wifi(WifiArgs { action, adb }))
        }
        "iphone" => {
            let mut token = None;
            let mut port = shothop_lib::iphone::DEFAULT_PORT;
            let mut count = 1;
            let mut timeout = Duration::from_secs(60);
            let mut save_dir = None;
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--token" => token = Some(value(flag, &mut it)?),
                    "--port" => {
                        let v = value(flag, &mut it)?;
                        port = v
                            .parse::<u16>()
                            .ok()
                            .filter(|p| shothop_lib::iphone::valid_port(*p))
                            .ok_or_else(|| format!("--port needs 1024 to 65535, not {v:?}"))?;
                    }
                    "--count" => count = number(flag, value(flag, &mut it)?)?,
                    "--timeout" => {
                        timeout = Duration::from_secs(number(flag, value(flag, &mut it)?)?.into());
                    }
                    "--save-dir" => save_dir = Some(value(flag, &mut it)?.into()),
                    other => return Err(format!("unknown option {other:?}")),
                }
            }
            let token = token.ok_or("iphone needs --token")?;
            if !shothop_lib::iphone::token::is_valid(&token) {
                return Err("--token must be 32 bytes as URL-safe base64 (43 characters)".into());
            }
            Ok(Cmd::Iphone(IphoneArgs {
                token,
                port,
                count,
                timeout,
                save_dir,
            }))
        }
        other => Err(format!("unknown command {other:?}")),
    }
}

/// `--adb`, else the adb fetched into `binaries/`, else `adb.exe` next to this program.
fn find_adb(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        return Ok(path);
    }
    let fetched = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join("adb-x86_64-pc-windows-msvc.exe");
    if fetched.is_file() {
        return Ok(fetched);
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("adb.exe")))
        .filter(|p| p.is_file());
    beside.ok_or_else(|| "can't find adb: run `pnpm fetch-adb` or pass --adb".into())
}

fn median(values: &mut [u64]) -> u64 {
    values.sort_unstable();
    match values.len() {
        0 => 0,
        n if n % 2 == 1 => values[n / 2],
        n => (values[n / 2 - 1] + values[n / 2]) / 2,
    }
}

fn percentile(values: &mut [u64], pct: usize) -> u64 {
    values.sort_unstable();
    if values.is_empty() {
        return 0;
    }
    let index = (values.len() * pct).div_ceil(100).saturating_sub(1);
    values[index.min(values.len() - 1)]
}

async fn watch(args: WatchArgs) -> ExitCode {
    let adb_path = match find_adb(args.adb) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let adb = Adb::new(ProcessRunner::new(adb_path));
    let devices = Arc::new(DeviceManager::new(adb.clone(), |_| {}));
    let save_dir = if args.no_save {
        None
    } else {
        args.save_dir.or_else(default_save_dir)
    };

    let (tx, mut rx) = mpsc::unbounded_channel::<PipelineEvent>();
    let pipeline = Arc::new(Pipeline::new(
        AdbSource::new(adb),
        SystemClipboard,
        PipelineConfig::new(save_dir),
        move |e: &PipelineEvent| {
            let _ = tx.send(e.clone());
        },
    ));
    if let Err(e) = pipeline.set_custom_folders(args.folders) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }

    let device_task = tokio::spawn({
        let devices = devices.clone();
        async move { devices.run(POLL_INTERVAL).await }
    });
    let serial = args.serial;
    let pipeline_task = tokio::spawn({
        let pipeline = pipeline.clone();
        let devices = devices.clone();
        async move {
            pipeline
                .run(WATCH_INTERVAL, || {
                    let status = devices.status();
                    match &serial {
                        Some(s) => status.devices.into_iter().find(|d| &d.serial == s),
                        None => status.active,
                    }
                    .filter(|d| d.state == DeviceState::Device)
                })
                .await
        }
    });

    let deadline = args.timeout.map(|t| tokio::time::Instant::now() + t);
    let mut watching = false;
    let code = loop {
        let event = match deadline {
            Some(d) => match tokio::time::timeout_at(d, rx.recv()).await {
                Ok(e) => e,
                Err(_) => {
                    if watching {
                        eprintln!("error: no new screenshot within the timeout");
                    } else {
                        eprintln!(
                            "error: no phone ready within the timeout ({})",
                            devices.status().message
                        );
                    }
                    break ExitCode::from(1);
                }
            },
            None => rx.recv().await,
        };
        match event {
            Some(PipelineEvent::Watching { serial, existing }) => {
                watching = true;
                println!("ready: watching {serial} ({existing} files already there)");
            }
            Some(PipelineEvent::Copied(c)) => {
                println!(
                    "copied {} {}x{} latency_ms={}{}",
                    c.file,
                    c.width,
                    c.height,
                    c.latency_ms,
                    c.local_path
                        .map(|p| format!(" saved={p}"))
                        .unwrap_or_default()
                );
                if args.once {
                    break ExitCode::SUCCESS;
                }
            }
            Some(PipelineEvent::Error(e)) => eprintln!("pipeline-error: {}", e.message),
            Some(PipelineEvent::Status(_)) => {}
            None => break ExitCode::from(1),
        }
    };

    pipeline.stop().await;
    devices.stop().await;
    pipeline_task.abort();
    device_task.abort();
    code
}

/// Runs the real pipeline (real decode, clipboard and save) against a
/// simulated phone with USB-like timing, and reports latencies.
async fn simulate(args: SimulateArgs) -> ExitCode {
    let clipboard: Arc<dyn ClipboardSink> = if args.memory_clipboard {
        Arc::new(MemoryClipboard::new())
    } else {
        Arc::new(SystemClipboard)
    };
    match simulate_with(args, clipboard).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

/// Lets a shared trait object be used as the pipeline's clipboard.
struct SharedClipboard(Arc<dyn ClipboardSink>);

impl ClipboardSink for SharedClipboard {
    fn set_image(&self, image: &image::RgbaImage) -> Result<(), String> {
        self.0.set_image(image)
    }
}

async fn simulate_with(
    args: SimulateArgs,
    clipboard: Arc<dyn ClipboardSink>,
) -> Result<(), String> {
    // Rough USB 2 numbers: ~40 ms per adb round trip, ~25 MB/s for pulls.
    let source = SimulatedSource::new();
    source.set_timing(Duration::from_millis(40), 25_000_000);
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut config = PipelineConfig::new(Some(tmp.path().join("ShotHop")));
    config.temp_root = Some(tmp.path().to_path_buf());
    let (tx, mut rx) = mpsc::unbounded_channel::<PipelineEvent>();
    let pipeline = Arc::new(Pipeline::new(
        source.clone(),
        SharedClipboard(clipboard),
        config,
        move |e: &PipelineEvent| {
            let _ = tx.send(e.clone());
        },
    ));
    let device = Device {
        serial: "SIMULATED".into(),
        state: DeviceState::Device,
        transport: Transport::Usb,
        model: Some("Simulated phone".into()),
        product: None,
    };
    let task = tokio::spawn({
        let pipeline = pipeline.clone();
        async move {
            pipeline
                .run(WATCH_INTERVAL, move || Some(device.clone()))
                .await
        }
    });

    let folder = DEFAULT_FOLDERS[0];
    let mut detect_to_clipboard = Vec::new();
    let mut saved_to_clipboard = Vec::new();
    // Wait for the first look.
    loop {
        match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
            Ok(Some(PipelineEvent::Watching { .. })) => break,
            Ok(Some(_)) => continue,
            _ => return Err("the pipeline never started watching".into()),
        }
    }
    for i in 1..=args.count {
        let png = tagged_png(args.width, args.height, i);
        // Land at a different point of the 1 s watch cycle each time.
        let offset = Duration::from_millis(u64::from(i * 373 % 1000));
        tokio::time::sleep(offset).await;
        let saved_at = Instant::now();
        source.add(&format!("{folder}/Screenshot_sim_{i:04}.png"), png);
        let copied = loop {
            match tokio::time::timeout(Duration::from_secs(10), rx.recv()).await {
                Ok(Some(PipelineEvent::Copied(c))) => break c,
                Ok(Some(PipelineEvent::Error(e))) => return Err(e.message),
                Ok(Some(_)) => continue,
                _ => return Err(format!("screenshot {i} never reached the clipboard")),
            }
        };
        let total = u64::try_from(saved_at.elapsed().as_millis()).unwrap_or(u64::MAX);
        println!(
            "sim {i}: {}x{} detection->clipboard {} ms, saved->clipboard {total} ms",
            copied.width, copied.height, copied.latency_ms
        );
        detect_to_clipboard.push(copied.latency_ms);
        saved_to_clipboard.push(total);
    }
    pipeline.stop().await;
    task.abort();
    println!(
        "simulated {} screenshots of {}x{}: detection->clipboard median {} ms (p95 {} ms); \
         saved->clipboard median {} ms (p95 {} ms)",
        args.count,
        args.width,
        args.height,
        median(&mut detect_to_clipboard.clone()),
        percentile(&mut detect_to_clipboard, 95),
        median(&mut saved_to_clipboard.clone()),
        percentile(&mut saved_to_clipboard, 95),
    );
    Ok(())
}

type DevWifi = WifiManager<Adb, MemoryStore, Arc<DeviceManager<Adb>>>;

/// Runs the Wi-Fi flows against a real phone, through the app's `WifiManager`.
async fn wifi(args: WifiArgs) -> ExitCode {
    let adb_path = match find_adb(args.adb) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let adb = Adb::new(ProcessRunner::new(adb_path));
    let devices = Arc::new(DeviceManager::new(adb.clone(), |_| {}));
    if let Err(e) = devices.refresh().await {
        eprintln!("error: {e}");
        return ExitCode::from(1);
    }
    match args.action {
        WifiAction::Cable { serial } => {
            let manager: DevWifi = WifiManager::new(
                adb,
                MemoryStore::default(),
                devices,
                Timing::default(),
                |_| {},
            );
            let started = Instant::now();
            match manager.setup_with_cable(serial.as_deref()).await {
                Ok(name) => {
                    let address = manager
                        .status()
                        .saved_phones
                        .first()
                        .map(|p| p.last_address.clone())
                        .unwrap_or_default();
                    println!(
                        "connected to {name} over Wi-Fi in {} ms",
                        started.elapsed().as_millis()
                    );
                    println!("wifi-serial: {address}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(1)
                }
            }
        }
        WifiAction::DropTest { address, timeout } => {
            drop_test(adb, devices, &address, timeout).await
        }
    }
}

/// Whether `address` is listed and ready.
fn ready(devices: &DeviceManager<Adb>, address: &str) -> bool {
    devices
        .status()
        .devices
        .iter()
        .any(|d| d.serial == address && d.state == DeviceState::Device)
}

async fn drop_test(
    adb: Adb,
    devices: Arc<DeviceManager<Adb>>,
    address: &str,
    timeout: Duration,
) -> ExitCode {
    if !ready(&devices, address) {
        eprintln!("error: {address} isn't connected and ready; run `shothop-dev wifi cable` first");
        return ExitCode::from(1);
    }
    let id = adb
        .run_ok(&["-s", address, "shell", "getprop ro.serialno"])
        .await
        .ok()
        .and_then(|out| valid_phone_id(&out))
        .unwrap_or_else(|| address.to_owned());
    let settings = WifiSettings {
        mode: ConnectionMode::Wifi,
        phones: vec![SavedPhone {
            id,
            model: None,
            last_address: address.to_owned(),
            method: PairMethod::Address,
        }],
    };
    let manager: Arc<DevWifi> = Arc::new(WifiManager::new(
        adb.clone(),
        MemoryStore::new(settings),
        devices.clone(),
        Timing::default(),
        |_| {},
    ));
    let poll = tokio::spawn({
        let devices = devices.clone();
        async move { devices.run(POLL_INTERVAL).await }
    });
    let keep = tokio::spawn({
        let manager = manager.clone();
        async move { manager.run(Duration::from_secs(1)).await }
    });

    println!("dropping {address} with adb disconnect");
    if let Err(e) = adb.run_ok(&["disconnect", address]).await {
        eprintln!("error: adb disconnect failed: {e}");
        return ExitCode::from(1);
    }
    let dropped = Instant::now();
    // Wait until the drop shows, then for the reconnect.
    let mut seen_gone = false;
    let code = loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let up = ready(&devices, address);
        if !up {
            seen_gone = true;
        }
        if up && seen_gone {
            println!(
                "reconnected in {} ms (limit {} s)",
                dropped.elapsed().as_millis(),
                timeout.as_secs()
            );
            break ExitCode::SUCCESS;
        }
        if dropped.elapsed() > timeout {
            eprintln!("error: not reconnected within {} s", timeout.as_secs());
            break ExitCode::from(1);
        }
    };
    keep.abort();
    poll.abort();
    code
}

/// Runs the iPhone receiver with the real clipboard until `count`
/// screenshots arrived or `timeout` passed.
async fn iphone(args: IphoneArgs) -> ExitCode {
    use shothop_lib::iphone::{IphoneReceiver, IphoneState, PingInfo, PipelineDelivery};
    use shothop_lib::settings::MemoryJsonStore;

    let (tx, mut rx) = mpsc::unbounded_channel::<PipelineEvent>();
    let pipeline = Arc::new(Pipeline::new(
        SimulatedSource::new(),
        SystemClipboard,
        PipelineConfig::new(args.save_dir),
        move |e: &PipelineEvent| {
            let _ = tx.send(e.clone());
        },
    ));
    let receiver = IphoneReceiver::new(
        PipelineDelivery::new(pipeline.clone()),
        MemoryJsonStore::new(Some(serde_json::json!({ "token": args.token }))),
        PingInfo {
            app: "ShotHop".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            pc_name: shothop_lib::iphone::net::pc_name(),
        },
        |_| {},
    );
    let status = receiver.apply(true, args.port).await;
    let Some(port) = status
        .port
        .filter(|_| status.state == IphoneState::Listening)
    else {
        eprintln!("error: {}", status.message);
        return ExitCode::from(1);
    };
    println!("listening: {port}");

    let mut copied = 0;
    let deadline = tokio::time::Instant::now() + args.timeout;
    let code = loop {
        let event = match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(event)) => event,
            Ok(None) => break ExitCode::from(1),
            Err(_) => {
                eprintln!("error: timed out after {} s", args.timeout.as_secs());
                break ExitCode::from(1);
            }
        };
        match event {
            PipelineEvent::Copied(c) => {
                println!(
                    "copied {} {}x{} latency_ms={}",
                    c.file, c.width, c.height, c.latency_ms
                );
                copied += 1;
                if copied >= args.count {
                    break ExitCode::SUCCESS;
                }
            }
            PipelineEvent::Error(e) => eprintln!("pipeline error: {}", e.message),
            _ => {}
        }
    };
    // Close the port before exiting.
    receiver.shutdown().await;
    code
}

#[tokio::main]
async fn main() -> ExitCode {
    shothop_lib::logging::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Cmd::Watch(w)) => watch(w).await,
        Ok(Cmd::Simulate(s)) => simulate(s).await,
        Ok(Cmd::Wifi(w)) => wifi(w).await,
        Ok(Cmd::Iphone(i)) => iphone(i).await,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn parses_watch() {
        let Cmd::Watch(w) = parse_args(&args(
            "watch --once --timeout 15 --serial R5 --no-save --folder /sdcard/A --folder /sdcard/B",
        ))
        .unwrap() else {
            panic!("not watch");
        };
        assert!(w.once && w.no_save);
        assert_eq!(w.timeout, Some(Duration::from_secs(15)));
        assert_eq!(w.serial.as_deref(), Some("R5"));
        assert_eq!(w.folders, ["/sdcard/A", "/sdcard/B"]);
    }

    #[test]
    fn rejects_bad_arguments() {
        for bad in [
            "",
            "dance",
            "watch --timeout",
            "watch --timeout zero",
            "watch --timeout 0",
            "watch --save-dir C:/x --no-save",
            "watch --bogus",
            "simulate --count -1",
        ] {
            assert!(parse_args(&args(bad)).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn parses_wifi() {
        let Cmd::Wifi(w) = parse_args(&args("wifi cable --serial R5")).unwrap() else {
            panic!("not wifi");
        };
        assert_eq!(
            w.action,
            WifiAction::Cable {
                serial: Some("R5".into())
            }
        );
        let Cmd::Wifi(w) =
            parse_args(&args("wifi drop-test --address 10.0.0.2:5555 --timeout 8")).unwrap()
        else {
            panic!("not wifi");
        };
        assert_eq!(
            w.action,
            WifiAction::DropTest {
                address: "10.0.0.2:5555".into(),
                timeout: Duration::from_secs(8)
            }
        );
        for bad in [
            "wifi",
            "wifi dance",
            "wifi drop-test",
            "wifi cable --address 1:2",
            "wifi drop-test --address 1:2 --timeout x",
        ] {
            assert!(parse_args(&args(bad)).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn parses_iphone() {
        let token = "A".repeat(42) + "Q";
        let Cmd::Iphone(i) = parse_args(&args(&format!(
            "iphone --token {token} --port 47900 --count 3 --timeout 20"
        )))
        .unwrap() else {
            panic!("not iphone");
        };
        assert_eq!(i.port, 47900);
        assert_eq!(i.count, 3);
        assert_eq!(i.timeout, Duration::from_secs(20));
        let Cmd::Iphone(i) = parse_args(&args(&format!("iphone --token {token}"))).unwrap() else {
            panic!("not iphone");
        };
        assert_eq!((i.port, i.count), (47800, 1));
        assert!(parse_args(&args("iphone")).is_err());
        assert!(parse_args(&args("iphone --token short")).is_err());
        assert!(parse_args(&args(&format!("iphone --token {token} --port 80"))).is_err());
    }

    #[test]
    fn parses_simulate_defaults() {
        let Cmd::Simulate(s) = parse_args(&args("simulate --count 5")).unwrap() else {
            panic!("not simulate");
        };
        assert_eq!((s.count, s.width, s.height), (5, 1080, 2400));
        assert!(!s.memory_clipboard);
    }

    #[test]
    fn statistics() {
        assert_eq!(median(&mut [5, 1, 3]), 3);
        assert_eq!(median(&mut [4, 1, 3, 2]), 2);
        assert_eq!(median(&mut []), 0);
        let mut v: Vec<u64> = (1..=20).collect();
        assert_eq!(percentile(&mut v, 95), 19);
        assert_eq!(percentile(&mut [7], 95), 7);
    }

    #[tokio::test]
    async fn simulate_reports_each_screenshot() {
        let args = SimulateArgs {
            count: 2,
            width: 16,
            height: 16,
            memory_clipboard: true,
        };
        let clipboard = MemoryClipboard::new();
        simulate_with(args, Arc::new(clipboard.clone()))
            .await
            .unwrap();
        assert_eq!(clipboard.images().len(), 2);
    }
}
