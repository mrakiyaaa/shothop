//! The Wi-Fi connection flows: QR pairing, pairing code, cable once, and
//! reconnecting to a known phone. Each is a plain async function over
//! [`WifiAdb`] so it can be tested against a fake phone network.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::time::Instant;

use super::parse::{
    CONNECT_SERVICE, MdnsService, PAIRING_SERVICE, PairOutput, parse_ip_addr, parse_ip_route,
    split_host_port,
};
use super::qr::QrCredentials;
use super::{WifiAdb, WifiError};
use crate::adb::devices::serial_in_mdns_name;
use crate::adb::{Device, DeviceState, Transport};
use crate::screenshot::listing::valid_phone_id;

/// The port the cable-once setup puts the phone on.
pub const TCPIP_PORT: u16 = 5555;

/// Timings of the flows. Tests shorten them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    /// Time between mDNS checks.
    pub poll: Duration,
    /// How long the QR code waits to be scanned.
    pub qr_timeout: Duration,
    /// How long to look for the phone's connection port after pairing.
    pub connect_wait: Duration,
    /// Wait after `adb tcpip` while the phone restarts its adb service.
    pub tcpip_settle: Duration,
    /// `adb connect` tries after `adb tcpip`.
    pub connect_tries: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            poll: Duration::from_secs(1),
            qr_timeout: Duration::from_secs(120),
            connect_wait: Duration::from_secs(15),
            tcpip_settle: Duration::from_secs(2),
            connect_tries: 5,
        }
    }
}

/// Steps the pairing flows report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    WaitingForScan,
    Pairing,
    Connecting,
}

/// A phone the flows connected to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connected {
    /// The adb serial it's connected under (`ip:port` or an mDNS name).
    pub serial: String,
    /// `ip:port`, when known.
    pub address: Option<String>,
    /// The phone's mDNS instance name (`adb-<serial>-<random>`), when known.
    pub guid: Option<String>,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), WifiError> {
    if cancel.load(Ordering::SeqCst) {
        Err(WifiError::Cancelled)
    } else {
        Ok(())
    }
}

/// QR pairing: waits (up to `qr_timeout`) for the phone to advertise the
/// pairing service named in `creds`, pairs with the password, then connects.
pub async fn qr_pair<A: WifiAdb>(
    adb: &A,
    creds: &QrCredentials,
    timing: &Timing,
    cancel: &AtomicBool,
    progress: &(dyn Fn(Step) + Send + Sync),
) -> Result<Connected, WifiError> {
    progress(Step::WaitingForScan);
    let deadline = Instant::now() + timing.qr_timeout;
    let service = loop {
        check_cancel(cancel)?;
        // A failed mDNS check is retried until the deadline.
        if let Ok(services) = adb.mdns_services().await
            && let Some(s) = services
                .into_iter()
                .find(|s| s.service == PAIRING_SERVICE && s.instance == creds.name)
        {
            break s;
        }
        if Instant::now() >= deadline {
            return Err(WifiError::QrTimeout);
        }
        tokio::time::sleep(timing.poll).await;
    };
    check_cancel(cancel)?;
    progress(Step::Pairing);
    let guid = pair(adb, &service.address, &creds.password).await?;
    progress(Step::Connecting);
    let host = host_of(&service.address);
    connect_after_pair(adb, &host, guid, timing, cancel).await
}

/// Pairing-code flow: pairs with the address and code from the phone's
/// "Pair device with pairing code" screen, then connects. Fails with
/// [`WifiError::NoConnectService`] when the connection port can't be found,
/// so the UI can ask for it.
pub async fn code_pair<A: WifiAdb>(
    adb: &A,
    address: &str,
    code: &str,
    timing: &Timing,
    cancel: &AtomicBool,
    progress: &(dyn Fn(Step) + Send + Sync),
) -> Result<Connected, WifiError> {
    progress(Step::Pairing);
    let guid = pair(adb, address, code).await?;
    check_cancel(cancel)?;
    progress(Step::Connecting);
    connect_after_pair(adb, &host_of(address), guid, timing, cancel).await
}

async fn pair<A: WifiAdb>(adb: &A, address: &str, code: &str) -> Result<Option<String>, WifiError> {
    match adb.pair(address, code).await? {
        PairOutput::Paired { guid } => Ok(guid),
        PairOutput::WrongCode => Err(WifiError::WrongCode),
        PairOutput::Failed(message) => Err(WifiError::Message(format!(
            "Pairing failed ({message}). Keep the pairing screen open on your phone and try again."
        ))),
    }
}

fn host_of(address: &str) -> String {
    split_host_port(address).map_or_else(|| address.to_owned(), |(h, _)| h.to_owned())
}

/// Whether `device` is the phone with mDNS name `guid` or on `host`.
fn is_phone(device: &Device, host: &str, guid: Option<&str>) -> bool {
    if device.transport != Transport::Wifi {
        return false;
    }
    if let Some(guid) = guid
        && device.serial.starts_with(guid)
    {
        return true;
    }
    split_host_port(&device.serial).is_some_and(|(h, _)| h == host)
}

/// Whether `service` is the connect service of the phone with `guid` or on `host`.
fn is_connect_service(service: &MdnsService, host: &str, guid: Option<&str>) -> bool {
    if service.service != CONNECT_SERVICE {
        return false;
    }
    match guid {
        Some(guid) => service.instance == guid,
        None => host_of(&service.address) == host,
    }
}

/// After pairing: the phone may already be connected (adb connects paired
/// phones it sees over mDNS by itself); otherwise find its connect service
/// and `adb connect` to it.
async fn connect_after_pair<A: WifiAdb>(
    adb: &A,
    host: &str,
    guid: Option<String>,
    timing: &Timing,
    cancel: &AtomicBool,
) -> Result<Connected, WifiError> {
    let deadline = Instant::now() + timing.connect_wait;
    let mut last_error = None;
    loop {
        check_cancel(cancel)?;
        if let Ok(devices) = adb.devices().await
            && let Some(d) = devices.iter().find(|d| is_phone(d, host, guid.as_deref()))
        {
            return Ok(Connected {
                serial: d.serial.clone(),
                address: split_host_port(&d.serial).map(|_| d.serial.clone()),
                guid,
            });
        }
        if let Ok(services) = adb.mdns_services().await
            && let Some(s) = services
                .iter()
                .find(|s| is_connect_service(s, host, guid.as_deref()))
        {
            match adb.connect(&s.address).await {
                Ok(()) => {
                    return Ok(Connected {
                        serial: s.address.clone(),
                        address: Some(s.address.clone()),
                        guid: guid.or_else(|| Some(s.instance.clone())),
                    });
                }
                Err(e) => last_error = Some(e),
            }
        }
        if Instant::now() >= deadline {
            return Err(last_error.unwrap_or(WifiError::NoConnectService));
        }
        tokio::time::sleep(timing.poll).await;
    }
}

/// Connects to an address the user typed or one ShotHop remembered.
pub async fn connect_address<A: WifiAdb>(adb: &A, address: &str) -> Result<Connected, WifiError> {
    adb.connect(address).await.map_err(|e| {
        WifiError::Message(format!(
            "Couldn't connect to {address} ({e}). Check that Wireless debugging is on and the phone is on the same Wi-Fi as this PC."
        ))
    })?;
    Ok(Connected {
        serial: address.to_owned(),
        address: Some(address.to_owned()),
        guid: None,
    })
}

/// The phone's Wi-Fi IP address: `ip -f inet addr show wlan0`, falling back to `ip route`.
pub async fn wifi_ip<A: WifiAdb>(adb: &A, serial: &str) -> Result<String, WifiError> {
    if let Some(ip) = adb
        .shell(serial, "ip -f inet addr show wlan0")
        .await
        .ok()
        .as_deref()
        .and_then(parse_ip_addr)
    {
        return Ok(ip);
    }
    let route = adb.shell(serial, "ip route").await?;
    parse_ip_route(&route).ok_or_else(|| {
        WifiError::Message(
            "Your phone doesn't seem to be on Wi-Fi. Connect it to the same Wi-Fi as this PC and try again."
                .into(),
        )
    })
}

/// Cable-once setup (Android 10 and older): with the phone on USB, read its
/// Wi-Fi IP, switch adb on the phone to port 5555 and connect to it.
pub async fn cable_setup<A: WifiAdb>(
    adb: &A,
    usb_serial: &str,
    timing: &Timing,
) -> Result<Connected, WifiError> {
    let ip = wifi_ip(adb, usb_serial).await?;
    adb.tcpip(usb_serial, TCPIP_PORT).await?;
    tokio::time::sleep(timing.tcpip_settle).await;
    let address = format!("{ip}:{TCPIP_PORT}");
    let mut last = WifiError::Message("no try was made".into());
    for attempt in 0..timing.connect_tries.max(1) {
        if attempt > 0 {
            tokio::time::sleep(timing.poll).await;
        }
        match adb.connect(&address).await {
            Ok(()) => {
                return Ok(Connected {
                    serial: address.clone(),
                    address: Some(address),
                    guid: None,
                });
            }
            Err(e) => last = e,
        }
    }
    Err(WifiError::Message(format!(
        "Your phone switched to Wi-Fi mode, but ShotHop couldn't connect to {address} ({last}). Check that the phone and this PC are on the same Wi-Fi."
    )))
}

/// Reconnects to a known phone: its current address from mDNS first (the
/// port changes when Wireless debugging restarts), then `last_address`.
/// Stops between adb calls once `cancel` is set.
pub async fn reconnect<A: WifiAdb>(
    adb: &A,
    phone_id: &str,
    last_address: &str,
    cancel: &AtomicBool,
) -> Result<Connected, WifiError> {
    check_cancel(cancel)?;
    let mut candidates: Vec<(String, Option<String>)> = Vec::new();
    if let Ok(services) = adb.mdns_services().await {
        for s in services {
            if s.service == CONNECT_SERVICE && serial_in_mdns_name(&s.instance) == Some(phone_id) {
                candidates.push((s.address, Some(s.instance)));
            }
        }
    }
    if !candidates.iter().any(|(a, _)| a == last_address) {
        candidates.push((last_address.to_owned(), None));
    }
    let mut last = WifiError::Message("no address to try".into());
    for (address, guid) in candidates {
        check_cancel(cancel)?;
        match adb.connect(&address).await {
            Ok(()) => {
                return Ok(Connected {
                    serial: address.clone(),
                    address: Some(address),
                    guid,
                });
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The phone's identity: its hardware serial, else the serial in its mDNS
/// name, else the adb serial.
pub async fn phone_id<A: WifiAdb>(adb: &A, connected: &Connected) -> String {
    if let Ok(out) = adb.shell(&connected.serial, "getprop ro.serialno").await
        && let Some(id) = valid_phone_id(&out)
    {
        return id;
    }
    [Some(connected.serial.as_str()), connected.guid.as_deref()]
        .into_iter()
        .flatten()
        .find_map(|s| serial_in_mdns_name(s).and_then(valid_phone_id))
        .unwrap_or_else(|| connected.serial.clone())
}

/// Whether `device` is the known phone `id`, connected under `serial` or at `address`.
pub fn is_known_phone(device: &Device, id: &str, serial: &str, address: &str) -> bool {
    if device.transport != Transport::Wifi {
        return false;
    }
    if device.serial == serial || device.serial == address {
        return true;
    }
    if serial_in_mdns_name(&device.serial) == Some(id) {
        return true;
    }
    // Same IP, new port: the same phone after Wireless debugging restarted.
    matches!(
        (split_host_port(&device.serial), split_host_port(address)),
        (Some((a, _)), Some((b, _))) if a == b
    )
}

/// Whether `device` is ready to use.
pub fn is_ready(device: &Device) -> bool {
    device.state == DeviceState::Device
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::wifi::fake::FakeNet;

    fn fast() -> Timing {
        Timing {
            poll: Duration::from_millis(1000),
            qr_timeout: Duration::from_secs(120),
            connect_wait: Duration::from_secs(10),
            tcpip_settle: Duration::from_secs(2),
            connect_tries: 3,
        }
    }

    fn creds() -> QrCredentials {
        QrCredentials {
            name: "shothop-abc".into(),
            password: "pw123".into(),
        }
    }

    fn steps() -> (
        std::sync::Arc<Mutex<Vec<Step>>>,
        impl Fn(Step) + Send + Sync,
    ) {
        let log = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = log.clone();
        (log, move |s| sink.lock().unwrap().push(s))
    }

    #[tokio::test(start_paused = true)]
    async fn qr_pairing_happy_path() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        let (log, progress) = steps();
        let cancel = AtomicBool::new(false);
        let flow = {
            let net = net.clone();
            tokio::spawn(async move { qr_pair(&net, &creds(), &fast(), &cancel, &progress).await })
        };
        // The user scans the code after 5 s.
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(!flow.is_finished());
        net.open_qr_pairing("192.168.1.20", "shothop-abc", "pw123");
        let connected = flow.await.unwrap().unwrap();
        assert_eq!(connected.serial, "192.168.1.20:41235");
        assert_eq!(connected.guid.as_deref(), Some("adb-R5CT1-AbCdEf"));
        assert_eq!(
            *log.lock().unwrap(),
            [Step::WaitingForScan, Step::Pairing, Step::Connecting]
        );
        assert!(
            net.calls()
                .contains(&"pair 192.168.1.20:37099 pw123".to_owned())
        );
        assert!(
            net.calls()
                .contains(&"connect 192.168.1.20:41235".to_owned())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn qr_pairing_ignores_other_pairing_services() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_qr_pairing("192.168.1.20", "studio-someone-else", "x");
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let mut timing = fast();
        timing.qr_timeout = Duration::from_secs(3);
        let err = qr_pair(&net, &creds(), &timing, &cancel, &progress)
            .await
            .unwrap_err();
        assert_eq!(err, WifiError::QrTimeout);
        assert!(!net.calls().iter().any(|c| c.starts_with("pair")));
    }

    #[tokio::test(start_paused = true)]
    async fn qr_pairing_times_out_after_two_minutes() {
        let net = FakeNet::new();
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let err = qr_pair(&net, &creds(), &Timing::default(), &cancel, &progress)
            .await
            .unwrap_err();
        assert_eq!(err, WifiError::QrTimeout);
        let waited = started.elapsed();
        assert!(
            waited >= Duration::from_secs(120) && waited <= Duration::from_secs(122),
            "{waited:?}"
        );
        assert!(err.to_string().contains("2 minutes"));
    }

    #[tokio::test(start_paused = true)]
    async fn qr_pairing_keeps_waiting_through_mdns_errors() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.fail_mdns(true);
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let flow = {
            let net = net.clone();
            tokio::spawn(async move { qr_pair(&net, &creds(), &fast(), &cancel, &progress).await })
        };
        tokio::time::sleep(Duration::from_secs(3)).await;
        net.fail_mdns(false);
        net.open_qr_pairing("192.168.1.20", "shothop-abc", "pw123");
        assert!(flow.await.unwrap().is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn qr_pairing_can_be_cancelled() {
        let net = FakeNet::new();
        let (_, progress) = steps();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flow = {
            let net = net.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move { qr_pair(&net, &creds(), &fast(), &cancel, &progress).await })
        };
        tokio::time::sleep(Duration::from_secs(2)).await;
        cancel.store(true, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(flow.await.unwrap().unwrap_err(), WifiError::Cancelled);
    }

    #[tokio::test(start_paused = true)]
    async fn wrong_password_is_reported() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_qr_pairing("192.168.1.20", "shothop-abc", "other");
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let err = qr_pair(&net, &creds(), &fast(), &cancel, &progress)
            .await
            .unwrap_err();
        assert_eq!(err, WifiError::WrongCode);
    }

    #[tokio::test(start_paused = true)]
    async fn code_pairing_then_connect_by_mdns() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_code_pairing("192.168.1.20", "123456");
        let (log, progress) = steps();
        let cancel = AtomicBool::new(false);
        let connected = code_pair(
            &net,
            "192.168.1.20:37099",
            "123456",
            &fast(),
            &cancel,
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(connected.serial, "192.168.1.20:41235");
        assert_eq!(*log.lock().unwrap(), [Step::Pairing, Step::Connecting]);
    }

    #[tokio::test(start_paused = true)]
    async fn code_pairing_with_a_wrong_code() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_code_pairing("192.168.1.20", "123456");
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let err = code_pair(
            &net,
            "192.168.1.20:37099",
            "654321",
            &fast(),
            &cancel,
            &progress,
        )
        .await
        .unwrap_err();
        assert_eq!(err, WifiError::WrongCode);
    }

    #[tokio::test(start_paused = true)]
    async fn code_pairing_without_mdns_asks_for_the_port() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_code_pairing("192.168.1.20", "123456");
        net.hide_connect_service(true);
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let err = code_pair(
            &net,
            "192.168.1.20:37099",
            "123456",
            &fast(),
            &cancel,
            &progress,
        )
        .await
        .unwrap_err();
        assert_eq!(err, WifiError::NoConnectService);
        // The user types the port; connecting by address works.
        let c = connect_address(&net, "192.168.1.20:41235").await.unwrap();
        assert_eq!(c.serial, "192.168.1.20:41235");
    }

    #[tokio::test(start_paused = true)]
    async fn already_connected_phone_is_found_after_pairing() {
        // adb connects paired phones it sees over mDNS on its own.
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_code_pairing("192.168.1.20", "123456");
        net.auto_connect_on_pair(true);
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let c = code_pair(
            &net,
            "192.168.1.20:37099",
            "123456",
            &fast(),
            &cancel,
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(c.serial, "adb-R5CT1-AbCdEf._adb-tls-connect._tcp");
        assert!(!net.calls().iter().any(|c| c.starts_with("connect")));
    }

    #[tokio::test(start_paused = true)]
    async fn pairing_connects_even_when_the_device_list_fails() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.open_code_pairing("192.168.1.20", "123456");
        net.fail_devices(true);
        let (_, progress) = steps();
        let cancel = AtomicBool::new(false);
        let c = code_pair(
            &net,
            "192.168.1.20:37099",
            "123456",
            &fast(),
            &cancel,
            &progress,
        )
        .await
        .unwrap();
        assert_eq!(c.serial, "192.168.1.20:41235");
    }

    #[tokio::test(start_paused = true)]
    async fn cable_once_setup() {
        let net = FakeNet::new();
        net.add_usb_phone("R5CT1", "SM S918B", Some("192.168.1.20"));
        let c = cable_setup(&net, "R5CT1", &fast()).await.unwrap();
        assert_eq!(c.serial, "192.168.1.20:5555");
        let calls = net.calls();
        assert!(calls.contains(&"tcpip R5CT1 5555".to_owned()));
        assert!(calls.contains(&"connect 192.168.1.20:5555".to_owned()));
    }

    #[tokio::test(start_paused = true)]
    async fn cable_once_needs_wifi_on_the_phone() {
        let net = FakeNet::new();
        net.add_usb_phone("R5CT1", "SM S918B", None);
        let err = cable_setup(&net, "R5CT1", &fast()).await.unwrap_err();
        assert!(
            err.to_string().contains("doesn't seem to be on Wi-Fi"),
            "{err}"
        );
        assert!(!net.calls().iter().any(|c| c.starts_with("tcpip")));
    }

    #[tokio::test(start_paused = true)]
    async fn reconnect_prefers_the_mdns_address() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        // Wireless debugging restarted on a new port; the remembered one is stale.
        let c = reconnect(&net, "R5CT1", "192.168.1.20:39999", &AtomicBool::new(false))
            .await
            .unwrap();
        assert_eq!(c.serial, "192.168.1.20:41235");
        assert!(
            !net.calls()
                .contains(&"connect 192.168.1.20:39999".to_owned())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn reconnect_falls_back_to_the_last_address() {
        let net = FakeNet::new();
        net.add_usb_phone("R5CT1", "SM S918B", Some("192.168.1.20"));
        net.make_connectable("192.168.1.20:5555", "SM S918B");
        net.fail_mdns(true);
        let c = reconnect(&net, "R5CT1", "192.168.1.20:5555", &AtomicBool::new(false))
            .await
            .unwrap();
        assert_eq!(c.serial, "192.168.1.20:5555");
        let err = reconnect(&net, "R5CT1", "192.168.1.99:5555", &AtomicBool::new(false))
            .await
            .unwrap_err();
        assert!(matches!(err, WifiError::Message(_)));
    }

    #[tokio::test(start_paused = true)]
    async fn cancelled_reconnect_runs_no_connect() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        let err = reconnect(&net, "R5CT1", "192.168.1.20:5555", &AtomicBool::new(true))
            .await
            .unwrap_err();
        assert_eq!(err, WifiError::Cancelled);
        assert!(!net.calls().iter().any(|c| c.starts_with("connect")));
    }

    #[tokio::test]
    async fn identity_of_a_connected_phone() {
        let net = FakeNet::new();
        net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
        net.make_connectable("192.168.1.20:41235", "SM S918B");
        net.connect("192.168.1.20:41235").await.unwrap();
        net.set_serialno("192.168.1.20:41235", "R5CT1");
        let c = Connected {
            serial: "192.168.1.20:41235".into(),
            address: None,
            guid: None,
        };
        assert_eq!(phone_id(&net, &c).await, "R5CT1");
        net.set_serialno("192.168.1.20:41235", "unknown");
        let c = Connected {
            guid: Some("adb-R5CT1-AbCdEf".into()),
            ..c
        };
        assert_eq!(phone_id(&net, &c).await, "R5CT1");
    }

    #[test]
    fn known_phone_matching() {
        let wifi = |serial: &str| Device {
            serial: serial.into(),
            state: DeviceState::Device,
            transport: Transport::Wifi,
            model: None,
            product: None,
        };
        let addr = "192.168.1.20:41235";
        assert!(is_known_phone(&wifi(addr), "R5CT1", addr, addr));
        assert!(is_known_phone(
            &wifi("192.168.1.20:37000"),
            "R5CT1",
            addr,
            addr
        ));
        assert!(is_known_phone(
            &wifi("adb-R5CT1-AbCdEf._adb-tls-connect._tcp"),
            "R5CT1",
            addr,
            addr
        ));
        assert!(!is_known_phone(
            &wifi("192.168.1.21:41235"),
            "R5CT1",
            addr,
            addr
        ));
        let usb = Device {
            transport: Transport::Usb,
            ..wifi("R5CT1")
        };
        assert!(!is_known_phone(&usb, "R5CT1", addr, addr));
    }
}
