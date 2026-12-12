//! A stand-in for `adb.exe` that pretends one phone is plugged in over USB
//! and has no new screenshots. Dev only (`--features dev-cli`): the idle
//! performance check (`scripts/perf-idle.ps1`) puts it next to a release
//! build as `adb.exe`, so the whole app runs its normal loops against a
//! simulated phone without a real one or a real adb server.

use std::io::Write;
use std::process::ExitCode;

const SERIAL: &str = "SIMULATED01";

/// What the fake prints for `args`, and its exit code.
fn answer(args: &[String]) -> (String, u8) {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["version"] => (
            "Android Debug Bridge version 1.0.41\nVersion 37.0.3-simulated\n".into(),
            0,
        ),
        ["start-server"] | ["kill-server"] => (String::new(), 0),
        ["devices", "-l"] => (
            format!(
                "List of devices attached\n{SERIAL}             device usb:1-1 product:sim model:Simulated_Phone device:sim transport_id:1\n\n"
            ),
            0,
        ),
        ["mdns", "check"] => (
            "mdns daemon version [Openscreen discovery 0.0.0]\n".into(),
            0,
        ),
        ["mdns", "services"] => ("List of discovered mdns services\n".into(), 0),
        ["disconnect", ..] => ("disconnected everything\n".into(), 0),
        ["-s", _, "shell", script] => (shell(script), 0),
        _ => (
            "error: the simulated phone doesn't support that\n".into(),
            1,
        ),
    }
}

/// Answers the watcher's scripts: the listing shows one old screenshot, and
/// `stat` finds nothing new.
fn shell(script: &str) -> String {
    if script.contains("getprop ro.serialno") {
        "@SIMULATED0001\n>/sdcard/Pictures/Screenshots\nScreenshot_old.png\n__SHOTHOP_END__\n"
            .into()
    } else if script.contains("__SHOTHOP_END__") {
        "__SHOTHOP_END__\n".into()
    } else {
        String::new()
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, code) = answer(&args);
    let mut stdout = std::io::stdout();
    if stdout.write_all(out.as_bytes()).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shothop_lib::adb::{DeviceState, parse_devices};
    use shothop_lib::screenshot::listing::{list_script, parse_list, parse_stat, stat_script};

    fn run(args: &[&str]) -> (String, u8) {
        answer(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn looks_like_one_usb_phone() {
        let (out, code) = run(&["devices", "-l"]);
        assert_eq!(code, 0);
        let devices = parse_devices(&out).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].state, DeviceState::Device);
        assert_eq!(devices[0].model.as_deref(), Some("Simulated Phone"));
    }

    #[test]
    fn answers_the_watcher() {
        let folders = vec!["/sdcard/Pictures/Screenshots".to_owned()];
        let (out, _) = run(&["-s", SERIAL, "shell", &list_script(&folders)]);
        let listing = parse_list(&out).unwrap();
        assert_eq!(listing.paths.len(), 1);
        assert!(listing.phone_id.is_some());
        let paths = vec!["/sdcard/Pictures/Screenshots/x.png".to_owned()];
        let (out, _) = run(&["-s", SERIAL, "shell", &stat_script(&paths)]);
        assert!(parse_stat(&out).unwrap().is_empty());
    }

    #[test]
    fn refuses_what_it_cant_do() {
        assert_eq!(run(&["-s", SERIAL, "pull", "a", "b"]).1, 1);
    }
}
