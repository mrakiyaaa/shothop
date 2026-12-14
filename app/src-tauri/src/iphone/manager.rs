//! [`IphoneReceiver`]: turns the receiver on and off, keeps the pairing
//! token, and reports what the iPhone side is doing.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::net::{mdns_host, private_ipv4_addresses};
use super::request::ImageKind;
use super::server::{Activity, Deliver, Handler, PORT_TRIES, PingInfo, bind, serve};
use super::source::{IPHONE_DEVICE, IphoneSource};
use super::token;
use crate::screenshot::{ClipboardSink, DeliverError, Pipeline, ScreenshotSource};
use crate::settings::JsonStore;
use crate::wifi::qr::qr_svg;

/// Port the receiver listens on unless the user picks another.
pub const DEFAULT_PORT: u16 = 47800;
/// Lowest port the user can pick (below are system ports).
pub const MIN_PORT: u16 = 1024;
/// Tauri event sent whenever the [`IphoneStatus`] changes.
pub const IPHONE_STATUS_EVENT: &str = "iphone-status";
/// Store file (in the app's data folder) holding the pairing token.
pub const IPHONE_STORE_FILE: &str = "iphone.json";
/// Key of the pairing inside [`IPHONE_STORE_FILE`].
pub const IPHONE_STORE_KEY: &str = "pairing";
/// Version of the pairing payload in QR 2.
pub const PAIRING_VERSION: u8 = 1;
/// Time allowed for the server to stop.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// Whether the receiver is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IphoneState {
    /// Turned off in Settings (the default): nothing listens.
    Off,
    /// Listening for the shortcut.
    Listening,
    /// Couldn't start (no free port, or Windows refused).
    Error,
}

/// The last screenshot an iPhone sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastReceived {
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    /// The phone's name, as the shortcut sent it ("iPhone" if it didn't).
    pub phone: String,
}

/// Payload of the `iphone-status` event and `get_iphone_status`. Never
/// holds the token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IphoneStatus {
    pub state: IphoneState,
    /// The port in use while listening: the chosen one, or the next free one.
    pub port: Option<u16>,
    /// The port chosen in Settings.
    pub requested_port: u16,
    /// What's going on, in plain English.
    pub message: String,
    pub last_received: Option<LastReceived>,
    /// When a phone last used the current pairing (a ping or an upload), in
    /// milliseconds since the Unix epoch. Cleared by a reset.
    pub last_contact: Option<u64>,
}

impl IphoneStatus {
    fn off(requested_port: u16) -> Self {
        Self {
            state: IphoneState::Off,
            port: None,
            requested_port,
            message: "Receiving from iPhone is off.".into(),
            last_received: None,
            last_contact: None,
        }
    }
}

/// What the pairing screen shows: QR 2 and what it holds. Its `Debug` leaves
/// out the payload and the QR, which hold the token.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IphonePairing {
    /// The compact JSON in QR 2 (holds the token).
    pub payload: String,
    /// QR 2 as an SVG document.
    pub qr_svg: String,
    pub pc_name: String,
    /// `<hostname>.local`, when the PC has a usable host name.
    pub host: Option<String>,
    /// The PC's private IPv4 addresses, best first.
    pub addresses: Vec<String>,
    pub port: u16,
}

impl std::fmt::Debug for IphonePairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IphonePairing")
            .field("payload", &"<hidden>")
            .field("qr_svg", &"<hidden>")
            .field("pc_name", &self.pc_name)
            .field("host", &self.host)
            .field("addresses", &self.addresses)
            .field("port", &self.port)
            .finish()
    }
}

/// The pairing payload, in the order the recipe documents it.
#[derive(Serialize)]
struct Payload<'a> {
    v: u8,
    name: &'a str,
    h: &'a str,
    ip: &'a [String],
    p: u16,
    t: &'a str,
}

/// The compact JSON for QR 2. `host` falls back to the first address so
/// the shortcut always has something to try first.
pub fn pairing_payload(
    pc_name: &str,
    host: Option<&str>,
    addresses: &[String],
    port: u16,
    token: &str,
) -> String {
    let h = host.or(addresses.first().map(String::as_str)).unwrap_or("");
    let payload = Payload {
        v: PAIRING_VERSION,
        name: pc_name,
        h,
        ip: addresses,
        p: port,
        t: token,
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// Whether `port` can be chosen in Settings.
pub fn valid_port(port: u16) -> bool {
    port >= MIN_PORT
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Takes iPhone screenshots into the pipeline through an [`IphoneSource`].
pub struct PipelineDelivery<S, C> {
    pipeline: Arc<Pipeline<S, C>>,
    source: IphoneSource,
}

impl<S, C> Clone for PipelineDelivery<S, C> {
    fn clone(&self) -> Self {
        Self {
            pipeline: self.pipeline.clone(),
            source: self.source.clone(),
        }
    }
}

impl<S, C> PipelineDelivery<S, C> {
    pub fn new(pipeline: Arc<Pipeline<S, C>>) -> Self {
        Self {
            pipeline,
            source: IphoneSource::new(),
        }
    }

    /// The inbox, for tests.
    pub fn source(&self) -> &IphoneSource {
        &self.source
    }
}

impl<S: ScreenshotSource, C: ClipboardSink> Deliver for PipelineDelivery<S, C> {
    async fn deliver(
        &self,
        image: Vec<u8>,
        kind: ImageKind,
        device_name: String,
        received_at: Instant,
    ) -> Result<u64, DeliverError> {
        let path = self.source.receive(image, kind);
        let result = self
            .pipeline
            .deliver(
                &self.source,
                IPHONE_DEVICE,
                &device_name,
                &path,
                received_at,
            )
            .await;
        // Taken by the pipeline when it worked; dropped otherwise.
        self.source.discard(&path);
        let copied = result?;
        log::info!(
            "an iPhone screenshot ({}x{}) is on the clipboard {} ms after it arrived",
            copied.width,
            copied.height,
            copied.latency_ms
        );
        Ok(copied.latency_ms)
    }
}

struct Running<D> {
    handler: Arc<Handler<D>>,
    shutdown: watch::Sender<bool>,
    task: JoinHandle<()>,
    requested: u16,
}

type StatusListener = Arc<dyn Fn(&IphoneStatus) + Send + Sync>;

/// The iPhone receiver: off by default, on while Settings says so.
pub struct IphoneReceiver<D, J> {
    deliver: D,
    store: J,
    info: PingInfo,
    running: tokio::sync::Mutex<Option<Running<D>>>,
    /// What Settings asks for: on or off, and the port. Set at once by
    /// [`IphoneReceiver::want`]; [`IphoneReceiver::sync`] catches up, so
    /// quick toggles end in the last state asked for, whatever order the
    /// background tasks run in.
    wanted: Mutex<(bool, u16)>,
    status: Arc<Mutex<IphoneStatus>>,
    listener: StatusListener,
}

/// Applies `change` to the shared status and sends it if it changed.
fn update(
    status: &Mutex<IphoneStatus>,
    listener: &StatusListener,
    change: impl FnOnce(&mut IphoneStatus),
) -> IphoneStatus {
    let mut s = status.lock().unwrap_or_else(|e| e.into_inner());
    let before = s.clone();
    change(&mut s);
    let after = s.clone();
    drop(s);
    if after != before {
        listener(&after);
    }
    after
}

impl<D: Deliver + Clone, J: JsonStore> IphoneReceiver<D, J> {
    pub fn new(
        deliver: D,
        store: J,
        info: PingInfo,
        listener: impl Fn(&IphoneStatus) + Send + Sync + 'static,
    ) -> Self {
        Self {
            deliver,
            store,
            info,
            running: tokio::sync::Mutex::new(None),
            wanted: Mutex::new((false, DEFAULT_PORT)),
            status: Arc::new(Mutex::new(IphoneStatus::off(DEFAULT_PORT))),
            listener: Arc::new(listener),
        }
    }

    pub fn status(&self) -> IphoneStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn update(&self, change: impl FnOnce(&mut IphoneStatus)) -> IphoneStatus {
        update(&self.status, &self.listener, change)
    }

    /// The stored token, or a new one (saved) if there's none yet.
    fn token(&self) -> Result<String, String> {
        let stored = self
            .store
            .load()
            .ok()
            .flatten()
            .and_then(|v| v.get("token").and_then(Value::as_str).map(str::to_owned))
            .filter(|t| token::is_valid(t));
        match stored {
            Some(t) => Ok(t),
            None => self.new_token(),
        }
    }

    fn new_token(&self) -> Result<String, String> {
        let t = token::generate()?;
        self.store.save(json!({ "token": t })).map_err(|_| {
            log::warn!("couldn't save the iPhone pairing");
            "Couldn't save the iPhone pairing. Check there's free space on the disk.".to_owned()
        })?;
        Ok(t)
    }

    /// Records what Settings asks for; [`IphoneReceiver::sync`] does it.
    pub fn want(&self, enabled: bool, port: u16) {
        *self.wanted.lock().unwrap_or_else(|e| e.into_inner()) = (enabled, port);
    }

    /// Turns the receiver on (listening on `port`, or the next free one) or
    /// off. Restarts it when the port changes.
    pub async fn apply(&self, enabled: bool, port: u16) -> IphoneStatus {
        self.want(enabled, port);
        self.sync().await
    }

    /// Brings the server in line with the last [`IphoneReceiver::want`].
    pub async fn sync(&self) -> IphoneStatus {
        let mut running = self.running.lock().await;
        let (enabled, port) = *self.wanted.lock().unwrap_or_else(|e| e.into_inner());
        if enabled
            && let Some(r) = running.as_ref()
            && r.requested == port
            && !r.task.is_finished()
        {
            return self.status();
        }
        if let Some(r) = running.take() {
            stop(r).await;
        }
        if !enabled {
            log::info!("iPhone receiver off");
            return self.update(|s| {
                *s = IphoneStatus {
                    last_received: s.last_received.clone(),
                    ..IphoneStatus::off(port)
                }
            });
        }
        match self.start(port) {
            Ok(r) => {
                let actual = r.1;
                *running = Some(r.0);
                log::info!("iPhone receiver listening on port {actual}");
                self.update(|s| {
                    s.state = IphoneState::Listening;
                    s.port = Some(actual);
                    s.requested_port = port;
                    s.message = if actual == port {
                        format!("Waiting for your iPhone on port {actual}.")
                    } else {
                        format!(
                            "Port {port} is in use, so ShotHop uses port {actual}. Pair your iPhone again if it used the old port."
                        )
                    };
                })
            }
            Err(message) => self.update(|s| {
                s.state = IphoneState::Error;
                s.port = None;
                s.requested_port = port;
                s.message = message;
            }),
        }
    }

    fn start(&self, port: u16) -> Result<(Running<D>, u16), String> {
        let token = self.token()?;
        let (listener, actual) = bind(port).map_err(|e| {
            log::warn!("the iPhone receiver couldn't listen: {}", e.kind());
            if e.kind() == std::io::ErrorKind::AddrInUse
                || e.kind() == std::io::ErrorKind::PermissionDenied
            {
                format!(
                    "Ports {port} to {} are all in use. Pick another port in Settings.",
                    port.saturating_add(PORT_TRIES - 1)
                )
            } else {
                "Couldn't start receiving from iPhone. Quit ShotHop and start it again.".to_owned()
            }
        })?;
        let status = self.status.clone();
        let listener_fn = self.listener.clone();
        let handler = Arc::new(Handler::new(
            self.deliver.clone(),
            token,
            self.info.clone(),
            move |activity| {
                let now = now_ms();
                update(&status, &listener_fn, |s| {
                    s.last_contact = Some(now);
                    if let Activity::Received { device_name } = activity {
                        s.last_received = Some(LastReceived {
                            time: now,
                            phone: device_name,
                        });
                    }
                });
            },
        ));
        let (shutdown, watch_rx) = watch::channel(false);
        let task = tokio::spawn(serve(listener, handler.clone(), watch_rx));
        Ok((
            Running {
                handler,
                shutdown,
                task,
                requested: port,
            },
            actual,
        ))
    }

    /// QR 2's payload. Only while the receiver is on.
    pub async fn pairing(&self) -> Result<IphonePairing, String> {
        let port = {
            let running = self.running.lock().await;
            if running.is_none() {
                return Err("Turn on Receive from iPhone first.".into());
            }
            self.status()
                .port
                .ok_or_else(|| "Receiving from iPhone isn't working.".to_owned())?
        };
        let token = self.token()?;
        let addresses: Vec<String> = private_ipv4_addresses()
            .iter()
            .map(ToString::to_string)
            .collect();
        let host = mdns_host();
        let payload = pairing_payload(
            &self.info.pc_name,
            host.as_deref(),
            &addresses,
            port,
            &token,
        );
        let qr_svg = qr_svg(&payload)?;
        Ok(IphonePairing {
            payload,
            qr_svg,
            pc_name: self.info.pc_name.clone(),
            host,
            addresses,
            port,
        })
    }

    /// Makes a new token. Phones paired with the old one get `pair_again`.
    pub async fn reset_pairing(&self) -> Result<IphoneStatus, String> {
        let running = self.running.lock().await;
        let token = self.new_token()?;
        if let Some(r) = running.as_ref() {
            r.handler.set_token(token);
        }
        drop(running);
        log::info!("iPhone pairing reset");
        Ok(self.update(|s| s.last_contact = None))
    }

    /// Stops the server for good (when quitting).
    pub async fn shutdown(&self) {
        self.want(false, DEFAULT_PORT);
        if let Some(r) = self.running.lock().await.take() {
            stop(r).await;
        }
    }
}

/// Stops a running server and waits until its port is closed.
async fn stop<D: Deliver>(r: Running<D>) {
    let _ = r.shutdown.send(true);
    let mut task = r.task;
    if tokio::time::timeout(STOP_TIMEOUT, &mut task).await.is_err() {
        task.abort();
        let _ = task.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_is_compact_json_in_order() {
        let p = pairing_payload(
            "DESKTOP-1",
            Some("desktop-1.local"),
            &["192.168.1.20".into(), "10.0.0.5".into()],
            47800,
            "TOKEN",
        );
        assert_eq!(
            p,
            r#"{"v":1,"name":"DESKTOP-1","h":"desktop-1.local","ip":["192.168.1.20","10.0.0.5"],"p":47800,"t":"TOKEN"}"#
        );
        let no_host = pairing_payload("PC", None, &["192.168.1.20".into()], 47801, "T");
        assert!(no_host.contains(r#""h":"192.168.1.20""#));
        let v: Value = serde_json::from_str(&no_host).unwrap();
        assert_eq!(v["p"], 47801);
    }

    #[test]
    fn ports() {
        assert!(valid_port(DEFAULT_PORT));
        assert!(valid_port(65535));
        assert!(!valid_port(80));
        assert!(!valid_port(0));
    }

    #[test]
    fn pairing_debug_hides_the_token() {
        let token = "SECRET-TOKEN-abcdefghijklmnopqrstuvwxyz0123";
        let pairing = IphonePairing {
            payload: pairing_payload("PC", None, &["192.168.1.20".into()], 47800, token),
            qr_svg: format!("<svg>{token}</svg>"),
            pc_name: "PC".into(),
            host: None,
            addresses: vec!["192.168.1.20".into()],
            port: 47800,
        };
        let shown = format!("{pairing:?} {pairing:#?}");
        assert!(!shown.contains(token), "{shown}");
        assert!(shown.contains("192.168.1.20") && shown.contains("47800"));
    }

    #[test]
    fn status_never_carries_the_token() {
        let json = serde_json::to_value(IphoneStatus::off(DEFAULT_PORT)).unwrap();
        assert_eq!(
            json,
            json!({
                "state": "off", "port": null, "requestedPort": 47800,
                "message": "Receiving from iPhone is off.",
                "lastReceived": null, "lastContact": null
            })
        );
    }
}
