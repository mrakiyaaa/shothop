//! `DeviceManager`: polls adb for phones, picks the active one and reports a
//! plain-English status to the UI.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

use super::devices::{Device, DeviceState, Transport};
use super::{AdbApi, AdbError};

/// How often the device list is polled.
pub const POLL_INTERVAL: Duration = Duration::from_millis(1500);

/// Name of the Tauri event that carries a [`DeviceStatus`].
pub const STATUS_EVENT: &str = "device-status";

/// The overall connection state shown on the status card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    /// No usable phone yet.
    Waiting,
    /// The active phone is waiting for the user to tap Allow.
    NeedsAuthorization,
    /// The active phone is ready.
    Connected,
    /// A Wi-Fi phone dropped and ShotHop is trying to reach it again.
    Reconnecting,
    /// adb itself failed.
    Error,
}

/// Payload of the `device-status` event and the `get_status` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
    pub state: ConnectionState,
    /// Every phone adb reports, in adb's order.
    pub devices: Vec<Device>,
    /// The phone ShotHop works with, if any.
    pub active: Option<Device>,
    /// What's going on, in plain English.
    pub message: String,
}

impl DeviceStatus {
    /// The status before the first poll finishes.
    pub fn starting() -> Self {
        Self {
            state: ConnectionState::Waiting,
            devices: Vec::new(),
            active: None,
            message: "Looking for your phone...".into(),
        }
    }

    /// The status for a device list, honouring the user's choice of phone.
    pub fn from_devices(devices: Vec<Device>, preferred: Option<&str>) -> Self {
        Self::build(devices, preferred, Transport::Usb, None)
    }

    /// The status for a device list. `prefer` is the transport chosen in the
    /// mode switch; `reconnecting` names a Wi-Fi phone ShotHop is trying to
    /// reach again, shown while no other phone is ready.
    pub fn build(
        devices: Vec<Device>,
        preferred: Option<&str>,
        prefer: Transport,
        reconnecting: Option<&str>,
    ) -> Self {
        let active = pick_active(&devices, preferred, prefer).cloned();
        let ready = active
            .as_ref()
            .is_some_and(|d| d.state == DeviceState::Device);
        let (state, message) = match (&active, reconnecting) {
            (_, Some(name)) if !ready => (
                ConnectionState::Reconnecting,
                format!("Reconnecting to {name} over Wi-Fi..."),
            ),
            (None, _) => (
                ConnectionState::Waiting,
                "Plug in your phone with a USB cable and turn on USB debugging.".to_owned(),
            ),
            (Some(d), _) => describe(d),
        };
        Self {
            state,
            devices,
            active,
            message,
        }
    }

    /// The status when adb itself fails.
    pub fn from_error(err: &AdbError) -> Self {
        let message = match err {
            // Trying again won't help; the message says what will.
            AdbError::Missing => err.to_string(),
            _ => format!("ShotHop can't reach adb ({err}). Trying again..."),
        };
        Self {
            state: ConnectionState::Error,
            devices: Vec::new(),
            active: None,
            message,
        }
    }
}

fn describe(d: &Device) -> (ConnectionState, String) {
    let name = d.display_name();
    match (d.state, d.transport) {
        (DeviceState::Device, Transport::Usb) => (
            ConnectionState::Connected,
            format!("Connected to {name} over USB."),
        ),
        (DeviceState::Device, Transport::Wifi) => (
            ConnectionState::Connected,
            format!("Connected to {name} over Wi-Fi."),
        ),
        (DeviceState::Unauthorized, _) => (
            ConnectionState::NeedsAuthorization,
            "Unlock your phone and tap Allow when it asks to allow USB debugging.".to_owned(),
        ),
        (DeviceState::Offline, Transport::Usb) => (
            ConnectionState::Waiting,
            format!(
                "{} isn't responding. Unlock it, or unplug the cable and plug it back in.",
                capitalize(name)
            ),
        ),
        (DeviceState::Offline, Transport::Wifi) => (
            ConnectionState::Waiting,
            format!(
                "{} isn't responding over Wi-Fi. Check that it's on the same network as this PC.",
                capitalize(name)
            ),
        ),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Picks the active phone: the user's choice while it's connected, otherwise
/// the first ready phone on the `prefer` transport (USB unless the user
/// switched to Wi-Fi), then the first ready phone, then the first USB phone
/// in any state (so "tap Allow" can be shown), then the first phone.
pub fn pick_active<'a>(
    devices: &'a [Device],
    preferred: Option<&str>,
    prefer: Transport,
) -> Option<&'a Device> {
    let ready = |d: &&Device| d.state == DeviceState::Device;
    let usb = |d: &&Device| d.transport == Transport::Usb;
    preferred
        .and_then(|serial| devices.iter().find(|d| d.serial == serial))
        .or_else(|| devices.iter().find(|d| ready(d) && d.transport == prefer))
        .or_else(|| devices.iter().find(ready))
        .or_else(|| devices.iter().find(usb))
        .or_else(|| devices.first())
}

type Listener = Box<dyn Fn(&DeviceStatus) + Send + Sync>;

struct Inner {
    status: DeviceStatus,
    /// Serial the user picked. Kept while that phone is away, so it becomes
    /// active again when it comes back.
    preferred: Option<String>,
    /// Transport chosen with the mode switch.
    prefer: Transport,
    /// Name of a Wi-Fi phone being reconnected.
    reconnecting: Option<String>,
}

impl Inner {
    fn build(&self, devices: Vec<Device>) -> DeviceStatus {
        DeviceStatus::build(
            devices,
            self.preferred.as_deref(),
            self.prefer,
            self.reconnecting.as_deref(),
        )
    }
}

/// Keeps the current [`DeviceStatus`] and tells the listener whenever it changes.
pub struct DeviceManager<A> {
    adb: A,
    inner: Mutex<Inner>,
    /// Serializes polls so results are applied in order.
    poll_lock: tokio::sync::Mutex<()>,
    /// Set by [`DeviceManager::stop`]; no adb call starts once it's set.
    stopped: AtomicBool,
    listener: Listener,
}

impl<A: AdbApi> DeviceManager<A> {
    pub fn new(adb: A, listener: impl Fn(&DeviceStatus) + Send + Sync + 'static) -> Self {
        Self {
            adb,
            inner: Mutex::new(Inner {
                status: DeviceStatus::starting(),
                preferred: None,
                prefer: Transport::Usb,
                reconnecting: None,
            }),
            poll_lock: tokio::sync::Mutex::new(()),
            stopped: AtomicBool::new(false),
            listener: Box::new(listener),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // The state is always left consistent, so a panic elsewhere can't poison it in a harmful way.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The latest status.
    pub fn status(&self) -> DeviceStatus {
        self.lock().status.clone()
    }

    /// Stores `next` and notifies the listener if it differs from the current status.
    fn set(&self, inner: MutexGuard<'_, Inner>, next: DeviceStatus) -> DeviceStatus {
        let mut inner = inner;
        if inner.status == next {
            return next;
        }
        inner.status = next.clone();
        drop(inner);
        (self.listener)(&next);
        next
    }

    /// Asks adb for the device list now and updates the status.
    pub async fn refresh(&self) -> Result<Vec<Device>, AdbError> {
        let _poll = self.poll_lock.lock().await;
        if self.is_stopped() {
            return Err(AdbError::Stopped);
        }
        let result = self.adb.devices().await;
        let inner = self.lock();
        let next = match &result {
            Ok(devices) => inner.build(devices.clone()),
            Err(e) => DeviceStatus::from_error(e),
        };
        self.set(inner, next);
        result
    }

    /// Makes the phone with `serial` the active one.
    pub fn select(&self, serial: &str) -> Result<DeviceStatus, AdbError> {
        let mut inner = self.lock();
        if !inner.status.devices.iter().any(|d| d.serial == serial) {
            return Err(AdbError::DeviceNotFound(serial.to_owned()));
        }
        inner.preferred = Some(serial.to_owned());
        let next = inner.build(inner.status.devices.clone());
        Ok(self.set(inner, next))
    }

    /// Recomputes the status from the last device list after a setting
    /// changed. An adb error stays shown until the next poll.
    fn rebuild(&self, change: impl FnOnce(&mut Inner)) -> DeviceStatus {
        let mut inner = self.lock();
        change(&mut inner);
        if inner.status.state == ConnectionState::Error {
            return inner.status.clone();
        }
        let next = inner.build(inner.status.devices.clone());
        self.set(inner, next)
    }

    /// Shows "Reconnecting to <name>..." while no phone is ready, or stops showing it.
    pub fn set_reconnecting(&self, name: Option<String>) -> DeviceStatus {
        self.rebuild(|inner| inner.reconnecting = name)
    }

    /// Makes phones on `transport` win when picking the active phone, and
    /// drops an earlier pick of a specific phone.
    pub fn set_preferred_transport(&self, transport: Transport) -> DeviceStatus {
        self.rebuild(|inner| {
            inner.prefer = transport;
            inner.preferred = None;
        })
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Starts the adb server, then polls every `interval` until [`DeviceManager::stop`].
    pub async fn run(&self, interval: Duration) {
        {
            let _poll = self.poll_lock.lock().await;
            if self.is_stopped() {
                return;
            }
            if let Err(e) = self.adb.start_server().await {
                // Shown to the user; the polls below keep retrying (`adb devices` starts the server too).
                let inner = self.lock();
                self.set(inner, DeviceStatus::from_error(&e));
            }
        }
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if self.is_stopped() {
                return;
            }
            // A failed poll is already reflected in the status (state `error`).
            let _ = self.refresh().await;
        }
    }

    /// Stops polling for good and waits for a poll in progress to finish, so
    /// no adb call starts after this returns. Call it before stopping the adb
    /// server: a later `adb devices` would start the server again.
    pub async fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _poll = self.poll_lock.lock().await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn usb(serial: &str, model: &str) -> Device {
        Device {
            serial: serial.into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some(model.into()),
            product: Some("p".into()),
        }
    }

    fn wifi(serial: &str, model: &str) -> Device {
        Device {
            transport: Transport::Wifi,
            ..usb(serial, model)
        }
    }

    fn unauthorized(serial: &str) -> Device {
        Device {
            state: DeviceState::Unauthorized,
            model: None,
            product: None,
            ..usb(serial, "")
        }
    }

    fn offline(serial: &str, transport: Transport) -> Device {
        Device {
            state: DeviceState::Offline,
            model: None,
            product: None,
            transport,
            ..usb(serial, "")
        }
    }

    /// A fake adb whose device list the test sets.
    #[derive(Clone)]
    struct FakeAdb {
        devices: Arc<Mutex<Result<Vec<Device>, String>>>,
        server_error: Arc<Mutex<Option<String>>>,
        start_calls: Arc<AtomicUsize>,
        device_calls: Arc<AtomicUsize>,
    }

    impl FakeAdb {
        fn new() -> Self {
            Self {
                devices: Arc::new(Mutex::new(Ok(Vec::new()))),
                server_error: Arc::default(),
                start_calls: Arc::default(),
                device_calls: Arc::default(),
            }
        }

        fn set(&self, devices: Vec<Device>) {
            *self.devices.lock().unwrap() = Ok(devices);
        }

        fn fail(&self, message: &str) {
            *self.devices.lock().unwrap() = Err(message.into());
        }
    }

    impl AdbApi for FakeAdb {
        async fn start_server(&self) -> Result<(), AdbError> {
            self.start_calls.fetch_add(1, Ordering::SeqCst);
            match self.server_error.lock().unwrap().clone() {
                Some(e) => Err(AdbError::Spawn(e)),
                None => Ok(()),
            }
        }

        async fn devices(&self) -> Result<Vec<Device>, AdbError> {
            self.device_calls.fetch_add(1, Ordering::SeqCst);
            self.devices
                .lock()
                .unwrap()
                .clone()
                .map_err(AdbError::Spawn)
        }
    }

    type Events = Arc<Mutex<Vec<DeviceStatus>>>;

    fn manager() -> (Arc<DeviceManager<FakeAdb>>, FakeAdb, Events) {
        let adb = FakeAdb::new();
        let events: Events = Arc::default();
        let sink = events.clone();
        let m = DeviceManager::new(adb.clone(), move |s: &DeviceStatus| {
            sink.lock().unwrap().push(s.clone());
        });
        (Arc::new(m), adb, events)
    }

    fn states(events: &Events) -> Vec<ConnectionState> {
        events.lock().unwrap().iter().map(|s| s.state).collect()
    }

    #[test]
    fn starts_waiting_without_events() {
        let (m, _, events) = manager();
        assert_eq!(m.status(), DeviceStatus::starting());
        assert!(events.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn connect_then_disconnect() {
        let (m, adb, events) = manager();

        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Waiting);
        assert_eq!(
            m.status().message,
            "Plug in your phone with a USB cable and turn on USB debugging."
        );

        adb.set(vec![usb("R5CT1", "SM S918B")]);
        let devices = m.refresh().await.unwrap();
        assert_eq!(devices.len(), 1);
        let s = m.status();
        assert_eq!(s.state, ConnectionState::Connected);
        assert_eq!(s.active.as_ref().map(|d| d.serial.as_str()), Some("R5CT1"));
        assert_eq!(s.message, "Connected to SM S918B over USB.");

        adb.set(vec![]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Waiting);
        assert_eq!(m.status().active, None);

        assert_eq!(
            states(&events),
            [
                ConnectionState::Waiting,
                ConnectionState::Connected,
                ConnectionState::Waiting
            ]
        );
    }

    #[tokio::test]
    async fn no_event_when_nothing_changed() {
        let (m, adb, events) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B")]);
        for _ in 0..5 {
            m.refresh().await.unwrap();
        }
        assert_eq!(events.lock().unwrap().len(), 1);
        assert_eq!(adb.device_calls.load(Ordering::SeqCst), 5);
    }

    #[tokio::test]
    async fn authorize_flow() {
        let (m, adb, events) = manager();
        adb.set(vec![unauthorized("R5CT1")]);
        m.refresh().await.unwrap();
        let s = m.status();
        assert_eq!(s.state, ConnectionState::NeedsAuthorization);
        assert_eq!(
            s.message,
            "Unlock your phone and tap Allow when it asks to allow USB debugging."
        );

        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Connected);
        assert_eq!(
            states(&events),
            [
                ConnectionState::NeedsAuthorization,
                ConnectionState::Connected
            ]
        );
    }

    #[tokio::test]
    async fn offline_phone_waits_with_advice() {
        let (m, adb, _) = manager();
        adb.set(vec![offline("R5CT1", Transport::Usb)]);
        m.refresh().await.unwrap();
        let s = m.status();
        assert_eq!(s.state, ConnectionState::Waiting);
        assert_eq!(
            s.message,
            "Your phone isn't responding. Unlock it, or unplug the cable and plug it back in."
        );

        adb.set(vec![offline("10.0.0.2:5555", Transport::Wifi)]);
        m.refresh().await.unwrap();
        assert!(
            m.status().message.contains("same network"),
            "{:?}",
            m.status()
        );
    }

    #[tokio::test]
    async fn wifi_phone_message() {
        let (m, adb, _) = manager();
        adb.set(vec![wifi("10.0.0.2:5555", "Pixel 8")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().message, "Connected to Pixel 8 over Wi-Fi.");
    }

    #[tokio::test]
    async fn two_phones_default_to_the_first_ready_usb_phone() {
        let (m, adb, _) = manager();
        adb.set(vec![
            wifi("10.0.0.2:5555", "Pixel 8"),
            unauthorized("HW1"),
            usb("R5CT1", "SM S918B"),
        ]);
        m.refresh().await.unwrap();
        let s = m.status();
        assert_eq!(s.devices.len(), 3);
        assert_eq!(s.active.unwrap().serial, "R5CT1");
    }

    #[tokio::test]
    async fn select_switches_the_active_phone_and_emits() {
        let (m, adb, events) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B"), usb("HW1", "ELS NX9")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().active.unwrap().serial, "R5CT1");

        let s = m.select("HW1").unwrap();
        assert_eq!(s.active.as_ref().unwrap().serial, "HW1");
        assert_eq!(s.message, "Connected to ELS NX9 over USB.");
        assert_eq!(m.status(), s);
        assert_eq!(events.lock().unwrap().len(), 2);

        // The choice survives later polls.
        m.refresh().await.unwrap();
        assert_eq!(m.status().active.unwrap().serial, "HW1");
    }

    #[tokio::test]
    async fn chosen_phone_comes_back_after_unplugging() {
        let (m, adb, _) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B"), usb("HW1", "ELS NX9")]);
        m.refresh().await.unwrap();
        m.select("HW1").unwrap();

        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().active.unwrap().serial, "R5CT1");

        adb.set(vec![usb("R5CT1", "SM S918B"), usb("HW1", "ELS NX9")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().active.unwrap().serial, "HW1");
    }

    #[tokio::test]
    async fn selecting_an_unknown_phone_fails_without_changes() {
        let (m, adb, events) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();
        let before = m.status();

        let err = m.select("NOPE").unwrap_err();
        assert_eq!(err.to_string(), "that phone (NOPE) is no longer connected");
        assert_eq!(m.status(), before);
        assert_eq!(events.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn adb_failure_shows_error_and_recovers() {
        let (m, adb, events) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();

        adb.fail("adb.exe vanished");
        assert!(m.refresh().await.is_err());
        let s = m.status();
        assert_eq!(s.state, ConnectionState::Error);
        assert_eq!(s.active, None);
        assert_eq!(
            s.message,
            "ShotHop can't reach adb (could not start the bundled adb: adb.exe vanished). Trying again..."
        );

        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();
        assert_eq!(
            states(&events),
            [
                ConnectionState::Connected,
                ConnectionState::Error,
                ConnectionState::Connected
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn run_starts_the_server_then_polls_every_interval() {
        let (m, adb, events) = manager();
        adb.set(vec![usb("R5CT1", "SM S918B")]);
        let task = tokio::spawn({
            let m = m.clone();
            async move { m.run(POLL_INTERVAL).await }
        });

        // The first poll happens right away, well within 2 s.
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(adb.start_calls.load(Ordering::SeqCst), 1);
        assert_eq!(m.status().state, ConnectionState::Connected);

        adb.set(vec![]);
        tokio::time::sleep(POLL_INTERVAL).await;
        assert_eq!(m.status().state, ConnectionState::Waiting);

        tokio::time::sleep(POLL_INTERVAL * 4).await;
        assert_eq!(adb.device_calls.load(Ordering::SeqCst), 6);
        assert_eq!(adb.start_calls.load(Ordering::SeqCst), 1);
        assert_eq!(events.lock().unwrap().len(), 2);
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn run_reports_a_server_start_failure_then_keeps_polling() {
        let (m, adb, events) = manager();
        *adb.server_error.lock().unwrap() = Some("blocked".into());
        adb.fail("blocked");
        let task = tokio::spawn({
            let m = m.clone();
            async move { m.run(POLL_INTERVAL).await }
        });
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(m.status().state, ConnectionState::Error);

        adb.set(vec![unauthorized("R5CT1")]);
        tokio::time::sleep(POLL_INTERVAL).await;
        assert_eq!(m.status().state, ConnectionState::NeedsAuthorization);
        assert_eq!(
            states(&events),
            [ConnectionState::Error, ConnectionState::NeedsAuthorization]
        );
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn stop_ends_polling_and_blocks_later_adb_calls() {
        let (m, adb, _) = manager();
        let task = tokio::spawn({
            let m = m.clone();
            async move { m.run(POLL_INTERVAL).await }
        });
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(adb.device_calls.load(Ordering::SeqCst), 1);

        m.stop().await;
        let err = m.refresh().await.unwrap_err();
        assert!(matches!(err, AdbError::Stopped), "{err:?}");

        tokio::time::sleep(POLL_INTERVAL * 3).await;
        assert!(task.is_finished(), "the poll loop should end after stop");
        assert_eq!(adb.device_calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn run_after_stop_never_starts_the_server() {
        let (m, adb, _) = manager();
        m.stop().await;
        m.run(POLL_INTERVAL).await;
        assert_eq!(adb.start_calls.load(Ordering::SeqCst), 0);
        assert_eq!(adb.device_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stop_waits_for_a_poll_in_progress() {
        let gate = Arc::new(tokio::sync::Notify::new());
        let calls = Arc::new(AtomicUsize::new(0));
        struct SlowAdb(Arc<tokio::sync::Notify>, Arc<AtomicUsize>);
        impl AdbApi for SlowAdb {
            async fn start_server(&self) -> Result<(), AdbError> {
                Ok(())
            }
            async fn devices(&self) -> Result<Vec<Device>, AdbError> {
                self.0.notified().await;
                self.1.fetch_add(1, Ordering::SeqCst);
                Ok(vec![])
            }
        }
        let m = Arc::new(DeviceManager::new(
            SlowAdb(gate.clone(), calls.clone()),
            |_| {},
        ));
        let poll = tokio::spawn({
            let m = m.clone();
            async move { m.refresh().await }
        });
        tokio::task::yield_now().await;
        let stop = tokio::spawn({
            let m = m.clone();
            async move { m.stop().await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!stop.is_finished(), "stop must wait for the running poll");

        gate.notify_one();
        stop.await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(poll.await.unwrap().is_ok());
    }

    #[test]
    fn pick_active_order() {
        let usb_first = Transport::Usb;
        let list = [unauthorized("U"), wifi("W:5555", "Pixel"), usb("A", "X")];
        assert_eq!(pick_active(&list, None, usb_first).unwrap().serial, "A");
        assert_eq!(
            pick_active(&list[..2], None, usb_first).unwrap().serial,
            "W:5555"
        );
        assert_eq!(
            pick_active(&list[..1], None, usb_first).unwrap().serial,
            "U"
        );
        let wifi_only = [offline("W:5555", Transport::Wifi), unauthorized("U")];
        assert_eq!(
            pick_active(&wifi_only, None, usb_first).unwrap().serial,
            "U"
        );
        assert_eq!(
            pick_active(&list, Some("U"), usb_first).unwrap().serial,
            "U"
        );
        assert_eq!(
            pick_active(&list, Some("gone"), usb_first).unwrap().serial,
            "A"
        );
        assert_eq!(pick_active(&[], Some("gone"), usb_first), None);
        // In Wi-Fi mode a ready Wi-Fi phone wins over USB.
        assert_eq!(
            pick_active(&list, None, Transport::Wifi).unwrap().serial,
            "W:5555"
        );
        let wifi_offline = [offline("W:5555", Transport::Wifi), usb("A", "X")];
        assert_eq!(
            pick_active(&wifi_offline, None, Transport::Wifi)
                .unwrap()
                .serial,
            "A"
        );
    }

    #[tokio::test]
    async fn reconnecting_shows_while_no_phone_is_ready() {
        let (m, adb, events) = manager();
        m.refresh().await.unwrap();
        let s = m.set_reconnecting(Some("Pixel 8".into()));
        assert_eq!(s.state, ConnectionState::Reconnecting);
        assert_eq!(s.message, "Reconnecting to Pixel 8 over Wi-Fi...");
        // Survives polls.
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Reconnecting);
        // A ready USB phone is used meanwhile.
        adb.set(vec![usb("R5CT1", "SM S918B")]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Connected);
        adb.set(vec![]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Reconnecting);
        assert_eq!(m.set_reconnecting(None).state, ConnectionState::Waiting);
        assert_eq!(
            states(&events),
            [
                ConnectionState::Waiting,
                ConnectionState::Reconnecting,
                ConnectionState::Connected,
                ConnectionState::Reconnecting,
                ConnectionState::Waiting
            ]
        );
    }

    #[tokio::test]
    async fn preferred_transport_switches_the_active_phone() {
        let (m, adb, _) = manager();
        adb.set(vec![
            usb("R5CT1", "SM S918B"),
            wifi("10.0.0.2:5555", "SM S918B"),
        ]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().active.unwrap().serial, "R5CT1");
        m.select("R5CT1").unwrap();
        let s = m.set_preferred_transport(Transport::Wifi);
        assert_eq!(s.active.unwrap().serial, "10.0.0.2:5555");
        assert_eq!(s.message, "Connected to SM S918B over Wi-Fi.");
        let s = m.set_preferred_transport(Transport::Usb);
        assert_eq!(s.active.unwrap().serial, "R5CT1");
    }

    #[tokio::test]
    async fn settings_changes_keep_an_adb_error_until_the_next_poll() {
        let (m, adb, _) = manager();
        adb.fail("gone");
        let _ = m.refresh().await;
        assert_eq!(
            m.set_reconnecting(Some("X".into())).state,
            ConnectionState::Error
        );
        adb.set(vec![]);
        m.refresh().await.unwrap();
        assert_eq!(m.status().state, ConnectionState::Reconnecting);
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let s = DeviceStatus::from_devices(vec![unauthorized("R5CT1")], None);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["state"], "needs_authorization");
        assert_eq!(json["active"]["serial"], "R5CT1");
        assert_eq!(json["active"]["state"], "unauthorized");
        assert_eq!(json["devices"].as_array().unwrap().len(), 1);
        assert!(json["message"].is_string());
    }
}
