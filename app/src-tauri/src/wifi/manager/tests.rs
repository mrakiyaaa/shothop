//! `WifiManager` against the fake phone network: pairing, saved phones,
//! drops and reconnects, and the mode switch.

use std::sync::Arc;

use super::*;
use crate::wifi::fake::{CONNECT_PORT, FakeNet};
use crate::wifi::saved::MemoryStore;

/// A device view that reads the fake network's device list.
#[derive(Clone)]
struct View {
    net: FakeNet,
    reconnecting: Arc<Mutex<Option<String>>>,
    prefer: Arc<Mutex<Transport>>,
}

impl View {
    fn new(net: &FakeNet) -> Self {
        Self {
            net: net.clone(),
            reconnecting: Arc::default(),
            prefer: Arc::new(Mutex::new(Transport::Usb)),
        }
    }
    fn reconnecting(&self) -> Option<String> {
        self.reconnecting.lock().unwrap().clone()
    }
    fn prefer(&self) -> Transport {
        *self.prefer.lock().unwrap()
    }
}

impl DeviceView for View {
    fn devices(&self) -> Vec<Device> {
        let net = self.net.clone();
        // The fake's `devices` never awaits; run it to completion here.
        futures_lite_block(async move { net.devices().await.unwrap_or_default() })
    }
    fn active(&self) -> Option<Device> {
        let devices = self.devices();
        crate::adb::manager::pick_active(&devices, None, self.prefer()).cloned()
    }
    fn set_reconnecting(&self, name: Option<String>) {
        *self.reconnecting.lock().unwrap() = name;
    }
    fn set_preferred_transport(&self, transport: Transport) {
        *self.prefer.lock().unwrap() = transport;
    }
    async fn refresh(&self) {}
}

/// Polls a future that never waits (the fake network's calls) to completion.
fn futures_lite_block<T>(fut: impl Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};
    let mut fut = std::pin::pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

type Manager = WifiManager<FakeNet, Arc<MemoryStore>, View>;

struct Harness {
    net: FakeNet,
    view: View,
    store: Arc<MemoryStore>,
    wifi: Arc<Manager>,
    events: Arc<Mutex<Vec<WifiStatus>>>,
}

fn timing() -> Timing {
    Timing {
        poll: Duration::from_secs(1),
        qr_timeout: Duration::from_secs(120),
        connect_wait: Duration::from_secs(5),
        tcpip_settle: Duration::from_secs(2),
        connect_tries: 3,
    }
}

fn harness_with(settings: WifiSettings) -> Harness {
    let net = FakeNet::new();
    let view = View::new(&net);
    let store = Arc::new(MemoryStore::new(settings));
    let events: Arc<Mutex<Vec<WifiStatus>>> = Arc::default();
    let sink = events.clone();
    let wifi = Arc::new(WifiManager::new(
        net.clone(),
        store.clone(),
        view.clone(),
        timing(),
        move |s: &WifiStatus| sink.lock().unwrap().push(s.clone()),
    ));
    Harness {
        net,
        view,
        store,
        wifi,
        events,
    }
}

fn harness() -> Harness {
    harness_with(WifiSettings::default())
}

fn saved(id: &str, address: &str) -> SavedPhone {
    SavedPhone {
        id: id.into(),
        model: Some("SM S918B".into()),
        last_address: address.into(),
        method: PairMethod::QrCode,
    }
}

/// Pairs the phone R5CT1 at 192.168.1.20 with a code.
async fn paired(h: &Harness) {
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    h.net.open_code_pairing("192.168.1.20", "123456");
    let outcome = h
        .wifi
        .pair_with_code("192.168.1.20:37099", "123456")
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CodePairOutcome::Connected {
            name: "SM S918B".into()
        }
    );
}

#[test]
fn reconnect_backoff() {
    assert_eq!(reconnect_delay(0), Duration::from_secs(4));
    assert_eq!(reconnect_delay(1), Duration::from_secs(4));
    assert_eq!(
        reconnect_delay(FAST_RECONNECT_TRIES - 1),
        Duration::from_secs(4)
    );
    assert_eq!(
        reconnect_delay(FAST_RECONNECT_TRIES),
        Duration::from_secs(15)
    );
    assert_eq!(reconnect_delay(1000), Duration::from_secs(15));
}

#[tokio::test(start_paused = true)]
async fn code_pairing_saves_the_phone_and_switches_to_wifi() {
    let h = harness();
    paired(&h).await;
    let s = h.wifi.status();
    assert_eq!(s.mode, ConnectionMode::Wifi);
    assert_eq!(s.current_phone.as_deref(), Some("R5CT1"));
    assert_eq!(s.pairing.state, PairingState::Connected);
    assert_eq!(s.pairing.message, "Connected to SM S918B over Wi-Fi.");
    assert_eq!(
        s.saved_phones,
        [SavedPhone {
            method: PairMethod::PairingCode,
            ..saved("R5CT1", &format!("192.168.1.20:{CONNECT_PORT}"))
        }]
    );
    assert_eq!(h.store.get().phones, s.saved_phones);
    assert_eq!(h.store.get().mode, ConnectionMode::Wifi);
    assert_eq!(h.view.prefer(), Transport::Wifi);
}

#[tokio::test(start_paused = true)]
async fn wrong_code_shows_the_problem() {
    let h = harness();
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    h.net.open_code_pairing("192.168.1.20", "123456");
    let err = h
        .wifi
        .pair_with_code("192.168.1.20:37099", "111111")
        .await
        .unwrap_err();
    assert_eq!(err, WifiError::WrongCode);
    let s = h.wifi.status();
    assert_eq!(s.pairing.state, PairingState::Failed);
    assert_eq!(s.pairing.message, WifiError::WrongCode.to_string());
    assert!(s.saved_phones.is_empty());
    assert_eq!(s.mode, ConnectionMode::Usb);
}

#[tokio::test(start_paused = true)]
async fn typed_values_are_checked_before_running_adb() {
    let h = harness();
    assert!(
        h.wifi
            .pair_with_code("192.168.1.20", "123456")
            .await
            .is_err()
    );
    assert!(
        h.wifi
            .pair_with_code("192.168.1.20:37099", "12")
            .await
            .is_err()
    );
    assert!(h.wifi.connect_address("not an address").await.is_err());
    assert!(h.net.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn code_pairing_without_mdns_asks_for_the_port() {
    let h = harness();
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    h.net.open_code_pairing("192.168.1.20", "123456");
    h.net.hide_connect_service(true);
    let outcome = h
        .wifi
        .pair_with_code("192.168.1.20:37099", "123456")
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CodePairOutcome::NeedsConnectPort {
            host: "192.168.1.20".into()
        }
    );
    assert_eq!(h.wifi.status().pairing.state, PairingState::NeedsPort);
    let name = h
        .wifi
        .connect_address(&format!("192.168.1.20:{CONNECT_PORT}"))
        .await
        .unwrap();
    assert_eq!(name, "SM S918B");
    assert_eq!(
        h.wifi.status().saved_phones[0].method,
        PairMethod::PairingCode
    );
}

/// Reads the name and password back out of a QR payload.
fn creds_of(payload: &str) -> (String, String) {
    let field = |key: &str| {
        payload
            .split(';')
            .find_map(|f| f.strip_prefix(key))
            .unwrap()
            .to_owned()
    };
    (field("S:"), field("P:"))
}

#[tokio::test(start_paused = true)]
async fn qr_pairing_runs_in_the_background() {
    let h = harness();
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    let qr = h.wifi.start_qr_pairing().unwrap();
    // Already waiting when the command returns.
    assert_eq!(h.wifi.status().pairing.state, PairingState::WaitingForScan);
    assert!(qr.payload.starts_with("WIFI:T:ADB;S:shothop-"));
    assert!(qr.svg.contains("<svg"));
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(h.wifi.status().pairing.state, PairingState::WaitingForScan);

    let (name, password) = creds_of(&qr.payload);
    h.net.open_qr_pairing("192.168.1.20", &name, &password);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let s = h.wifi.status();
    assert_eq!(s.pairing.state, PairingState::Connected);
    assert_eq!(s.saved_phones[0].method, PairMethod::QrCode);
    let states: Vec<PairingState> = h
        .events
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.pairing.state)
        .collect();
    assert!(states.contains(&PairingState::Pairing), "{states:?}");
    assert!(states.contains(&PairingState::Connecting), "{states:?}");
}

#[tokio::test(start_paused = true)]
async fn qr_pairing_times_out_with_a_message() {
    let h = harness();
    h.wifi.start_qr_pairing().unwrap();
    tokio::time::sleep(Duration::from_secs(125)).await;
    let s = h.wifi.status();
    assert_eq!(s.pairing.state, PairingState::Failed);
    assert!(
        s.pairing.message.contains("2 minutes"),
        "{}",
        s.pairing.message
    );
}

#[tokio::test(start_paused = true)]
async fn cancelled_qr_pairing_never_connects() {
    let h = harness();
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    let qr = h.wifi.start_qr_pairing().unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.wifi.cancel_pairing().pairing.state, PairingState::Idle);
    let (name, password) = creds_of(&qr.payload);
    h.net.open_qr_pairing("192.168.1.20", &name, &password);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let s = h.wifi.status();
    assert_eq!(s.pairing.state, PairingState::Idle);
    assert!(s.saved_phones.is_empty());
    assert!(!h.net.calls().iter().any(|c| c.starts_with("pair")));
}

#[tokio::test(start_paused = true)]
async fn a_new_qr_code_replaces_the_old_one() {
    let h = harness();
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    let old = h.wifi.start_qr_pairing().unwrap();
    let new = h.wifi.start_qr_pairing().unwrap();
    assert_ne!(old.payload, new.payload);
    let (name, password) = creds_of(&old.payload);
    h.net.open_qr_pairing("192.168.1.20", &name, &password);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(h.wifi.status().saved_phones.is_empty());
}

#[tokio::test(start_paused = true)]
async fn drop_then_reconnect_on_a_new_port() {
    let h = harness();
    paired(&h).await;
    h.wifi.check().await;
    assert!(h.wifi.status().reconnecting.is_none());

    h.net.drop_phone("192.168.1.20");
    h.wifi.check().await;
    let s = h.wifi.status();
    assert_eq!(
        s.reconnecting,
        Some(Reconnecting {
            name: "SM S918B".into(),
            attempt: 1
        })
    );
    assert_eq!(h.view.reconnecting().as_deref(), Some("SM S918B"));

    // Not due yet: no new try within 4 s.
    h.net.clear_calls();
    tokio::time::advance(Duration::from_secs(2)).await;
    h.wifi.check().await;
    assert!(!h.net.calls().iter().any(|c| c.starts_with("connect")));
    tokio::time::advance(Duration::from_secs(2)).await;
    h.wifi.check().await;
    assert_eq!(h.wifi.status().reconnecting.unwrap().attempt, 2);

    // Back, with Wireless debugging on a new port.
    h.net.phone_back("192.168.1.20", 39001);
    tokio::time::advance(Duration::from_secs(4)).await;
    h.wifi.check().await;
    let s = h.wifi.status();
    assert_eq!(s.reconnecting, None);
    assert_eq!(h.view.reconnecting(), None);
    assert_eq!(s.saved_phones[0].last_address, "192.168.1.20:39001");
    assert_eq!(h.store.get().phones[0].last_address, "192.168.1.20:39001");
    assert!(
        h.net
            .device_serials()
            .contains(&"192.168.1.20:39001".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn reconnects_within_10_seconds_of_the_phone_returning() {
    let h = harness();
    paired(&h).await;
    let task = tokio::spawn({
        let wifi = h.wifi.clone();
        async move { wifi.run(Duration::from_secs(1)).await }
    });
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.net.drop_phone("192.168.1.20");
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(h.wifi.status().reconnecting.is_some());

    h.net.phone_back("192.168.1.20", CONNECT_PORT);
    let back = Instant::now();
    while h.wifi.status().reconnecting.is_some() {
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(back.elapsed() < Duration::from_secs(10), "took too long");
    }
    assert!(back.elapsed() <= Duration::from_secs(5));
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn adb_auto_reconnect_is_noticed_without_a_try() {
    let h = harness();
    paired(&h).await;
    h.net.drop_phone("192.168.1.20");
    h.wifi.check().await;
    assert!(h.wifi.status().reconnecting.is_some());
    // adb itself connected to the phone on a new port.
    h.net.phone_back("192.168.1.20", 40000);
    h.net.connect("192.168.1.20:40000").await.unwrap();
    h.net.clear_calls();
    h.wifi.check().await;
    assert!(h.wifi.status().reconnecting.is_none());
    // Only the device list was read: no disconnect, mDNS or connect.
    assert!(
        h.net.calls().iter().all(|c| c == "devices"),
        "{:?}",
        h.net.calls()
    );
    assert_eq!(
        h.wifi.status().saved_phones[0].last_address,
        "192.168.1.20:40000"
    );
}

#[tokio::test(start_paused = true)]
async fn launch_reconnects_to_the_last_phone_by_mdns() {
    let settings = WifiSettings {
        mode: ConnectionMode::Wifi,
        phones: vec![
            saved("R5CT1", "192.168.1.20:30000"),
            saved("OTHER", "10.0.0.9:5555"),
        ],
    };
    let h = harness_with(settings);
    assert_eq!(h.view.prefer(), Transport::Wifi);
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    h.wifi.check().await;
    let s = h.wifi.status();
    assert_eq!(s.current_phone.as_deref(), Some("R5CT1"));
    assert!(s.reconnecting.is_none());
    assert_eq!(
        s.saved_phones[0].last_address,
        format!("192.168.1.20:{CONNECT_PORT}")
    );
    assert!(
        !h.net
            .calls()
            .contains(&"connect 192.168.1.20:30000".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn launch_falls_back_to_the_last_address() {
    let settings = WifiSettings {
        mode: ConnectionMode::Wifi,
        phones: vec![SavedPhone {
            method: PairMethod::Cable,
            ..saved("R5CT1", "192.168.1.20:5555")
        }],
    };
    let h = harness_with(settings);
    h.net.make_connectable("192.168.1.20:5555", "SM S918B");
    h.wifi.check().await;
    assert!(h.wifi.status().reconnecting.is_none());
    assert!(
        h.net
            .device_serials()
            .contains(&"192.168.1.20:5555".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn launch_in_usb_mode_leaves_wifi_alone() {
    let settings = WifiSettings {
        mode: ConnectionMode::Usb,
        phones: vec![saved("R5CT1", "192.168.1.20:5555")],
    };
    let h = harness_with(settings);
    h.wifi.check().await;
    assert!(h.net.calls().is_empty());
    assert_eq!(h.wifi.status().current_phone, None);
    assert_eq!(h.view.prefer(), Transport::Usb);
}

#[tokio::test(start_paused = true)]
async fn cable_once_then_back_to_usb() {
    let h = harness();
    h.net
        .add_usb_phone("R5CT1", "SM S918B", Some("192.168.1.20"));
    let name = h.wifi.setup_with_cable(None).await.unwrap();
    assert_eq!(name, "SM S918B");
    let s = h.wifi.status();
    assert_eq!(
        s.saved_phones[0],
        SavedPhone {
            method: PairMethod::Cable,
            ..saved("R5CT1", "192.168.1.20:5555")
        }
    );
    assert_eq!(s.mode, ConnectionMode::Wifi);

    h.net.clear_calls();
    let s = h.wifi.set_mode(ConnectionMode::Usb).await.unwrap();
    assert_eq!(s.mode, ConnectionMode::Usb);
    assert_eq!(s.current_phone, None);
    let calls = h.net.calls();
    assert!(calls.contains(&"disconnect".to_owned()), "{calls:?}");
    assert!(calls.contains(&"usb R5CT1".to_owned()), "{calls:?}");
    assert_eq!(h.net.device_serials(), ["R5CT1"]);
    assert_eq!(h.view.prefer(), Transport::Usb);
    assert_eq!(h.store.get().mode, ConnectionMode::Usb);
    // No reconnecting in USB mode.
    h.net.clear_calls();
    h.wifi.check().await;
    assert!(h.net.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn back_to_usb_skips_a_cable_phone_that_was_unplugged() {
    let h = harness();
    h.net
        .add_usb_phone("R5CT1", "SM S918B", Some("192.168.1.20"));
    h.wifi.setup_with_cable(None).await.unwrap();
    h.net.unplug("R5CT1");
    h.net.clear_calls();
    h.wifi.set_mode(ConnectionMode::Usb).await.unwrap();
    assert!(!h.net.calls().iter().any(|c| c.starts_with("usb")));
}

#[tokio::test(start_paused = true)]
async fn cable_once_needs_a_usb_phone() {
    let h = harness();
    let err = h.wifi.setup_with_cable(None).await.unwrap_err();
    assert!(err.to_string().contains("USB cable"), "{err}");
}

#[tokio::test(start_paused = true)]
async fn switching_to_wifi_uses_the_phone_on_the_cable() {
    let h = harness();
    h.net
        .add_usb_phone("R5CT1", "SM S918B", Some("192.168.1.20"));
    let s = h.wifi.set_mode(ConnectionMode::Wifi).await.unwrap();
    assert_eq!(s.mode, ConnectionMode::Wifi);
    assert_eq!(s.current_phone.as_deref(), Some("R5CT1"));
    assert!(h.net.calls().contains(&"tcpip R5CT1 5555".to_owned()));
}

#[tokio::test(start_paused = true)]
async fn switching_to_wifi_reconnects_a_saved_phone() {
    let settings = WifiSettings {
        mode: ConnectionMode::Usb,
        phones: vec![saved("R5CT1", "192.168.1.20:30000")],
    };
    let h = harness_with(settings);
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    let s = h.wifi.set_mode(ConnectionMode::Wifi).await.unwrap();
    assert_eq!(s.mode, ConnectionMode::Wifi);
    assert!(s.reconnecting.is_none());
    assert_eq!(h.view.prefer(), Transport::Wifi);
    assert!(
        h.net
            .device_serials()
            .contains(&format!("192.168.1.20:{CONNECT_PORT}"))
    );
}

#[tokio::test(start_paused = true)]
async fn switching_to_wifi_without_any_phone_explains_what_to_do() {
    let h = harness();
    let err = h.wifi.set_mode(ConnectionMode::Wifi).await.unwrap_err();
    assert!(err.to_string().contains("Pair your phone first"), "{err}");
    assert_eq!(h.wifi.status().mode, ConnectionMode::Usb);
}

#[tokio::test(start_paused = true)]
async fn forgetting_the_wifi_phone_disconnects_it() {
    let h = harness();
    paired(&h).await;
    let s = h.wifi.forget("R5CT1").await;
    assert!(s.saved_phones.is_empty());
    assert_eq!(s.current_phone, None);
    assert!(h.net.device_serials().is_empty());
    assert!(h.store.get().phones.is_empty());
}

#[tokio::test(start_paused = true)]
async fn connect_saved_phone_and_unknown_id() {
    let settings = WifiSettings {
        mode: ConnectionMode::Usb,
        phones: vec![saved("R5CT1", "192.168.1.20:30000")],
    };
    let h = harness_with(settings);
    assert!(h.wifi.connect_saved("NOPE").await.is_err());
    let err = h.wifi.connect_saved("R5CT1").await.unwrap_err();
    assert!(err.to_string().contains("Couldn't reach SM S918B"), "{err}");
    assert_eq!(h.wifi.status().pairing.state, PairingState::Failed);
    h.net.add_phone("R5CT1", "SM S918B", "192.168.1.20");
    assert_eq!(h.wifi.connect_saved("R5CT1").await.unwrap(), "SM S918B");
    assert_eq!(h.wifi.status().mode, ConnectionMode::Wifi);
}

#[tokio::test(start_paused = true)]
async fn a_failing_store_never_blocks_connecting() {
    let h = harness();
    *h.store.fail_save.lock().unwrap() = Some("disk full".into());
    paired(&h).await;
    assert_eq!(h.wifi.status().saved_phones.len(), 1);
    assert!(h.store.get().phones.is_empty());
}

#[tokio::test(start_paused = true)]
async fn shutdown_ends_wifi_sessions_and_checks() {
    let h = harness();
    paired(&h).await;
    h.wifi.shutdown().await;
    assert!(h.net.calls().contains(&"disconnect".to_owned()));
    assert!(h.net.device_serials().is_empty());
    h.net.clear_calls();
    h.wifi.check().await;
    assert!(h.net.calls().is_empty());
    // The mode is kept, so the next start reconnects.
    assert_eq!(h.store.get().mode, ConnectionMode::Wifi);
}

#[test]
fn status_serializes_for_the_ui() {
    let h = harness_with(WifiSettings {
        mode: ConnectionMode::Wifi,
        phones: vec![saved("R5CT1", "192.168.1.20:5555")],
    });
    let json = serde_json::to_value(h.wifi.status()).unwrap();
    assert_eq!(json["mode"], "wifi");
    assert_eq!(json["currentPhone"], "R5CT1");
    assert_eq!(json["savedPhones"][0]["lastAddress"], "192.168.1.20:5555");
    assert_eq!(json["pairing"]["state"], "idle");
    assert!(json["reconnecting"].is_null());
    let outcome = serde_json::to_value(CodePairOutcome::NeedsConnectPort {
        host: "192.168.1.20".into(),
    })
    .unwrap();
    assert_eq!(outcome["kind"], "needs_connect_port");
    assert_eq!(outcome["host"], "192.168.1.20");
}
