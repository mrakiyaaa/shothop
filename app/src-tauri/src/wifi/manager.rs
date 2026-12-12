//! `WifiManager`: runs the pairing flows, remembers phones, keeps the Wi-Fi
//! phone connected (reconnecting after a drop) and switches between USB
//! and Wi-Fi.

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tokio::time::Instant;

use super::flows::{self, Connected, Step, Timing, is_known_phone};
use super::parse::{check_address, check_pairing_code, split_host_port};
use super::qr::{QrCredentials, qr_svg};
use super::saved::{ConnectionMode, PairMethod, SavedPhone, SettingsStore, WifiSettings};
use super::{WifiAdb, WifiError};
use crate::adb::{Device, DeviceState, Transport};

/// Name of the Tauri event that carries a [`WifiStatus`].
pub const WIFI_STATUS_EVENT: &str = "wifi-status";

/// Time between reconnect tries after a drop.
pub const RECONNECT_INTERVAL: Duration = Duration::from_secs(4);
/// Time between tries once [`FAST_RECONNECT_TRIES`] have failed.
pub const SLOW_RECONNECT_INTERVAL: Duration = Duration::from_secs(15);
/// Tries 4 s apart (2 minutes) before slowing down.
pub const FAST_RECONNECT_TRIES: u32 = 30;

/// Wait before reconnect try `attempt + 1`, after `attempt` failed tries.
pub fn reconnect_delay(attempt: u32) -> Duration {
    if attempt < FAST_RECONNECT_TRIES {
        RECONNECT_INTERVAL
    } else {
        SLOW_RECONNECT_INTERVAL
    }
}

/// What the Wi-Fi manager needs from the device manager.
pub trait DeviceView: Send + Sync + 'static {
    /// The latest device list.
    fn devices(&self) -> Vec<Device>;
    /// The active phone.
    fn active(&self) -> Option<Device>;
    /// Shows or clears "Reconnecting to <name>...".
    fn set_reconnecting(&self, name: Option<String>);
    /// Makes phones on `transport` the default choice.
    fn set_preferred_transport(&self, transport: Transport);
    /// Asks adb for the device list now.
    fn refresh(&self) -> impl Future<Output = ()> + Send;
}

/// Where a pairing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairingState {
    Idle,
    WaitingForScan,
    Pairing,
    Connecting,
    /// Paired, but the connection port must be typed in.
    NeedsPort,
    Connected,
    Failed,
}

/// The pairing progress shown in the Pair over Wi-Fi dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingStatus {
    pub state: PairingState,
    pub message: String,
}

impl PairingStatus {
    fn idle() -> Self {
        Self {
            state: PairingState::Idle,
            message: String::new(),
        }
    }
}

/// A reconnect in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reconnecting {
    /// The phone's name.
    pub name: String,
    /// Tries so far.
    pub attempt: u32,
}

/// Payload of the `wifi-status` event and the `get_wifi_status` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiStatus {
    pub mode: ConnectionMode,
    /// Most recently used first.
    pub saved_phones: Vec<SavedPhone>,
    /// Id of the saved phone ShotHop keeps connected over Wi-Fi.
    pub current_phone: Option<String>,
    pub reconnecting: Option<Reconnecting>,
    pub pairing: PairingStatus,
}

/// Returned by `start_qr_pairing`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPairing {
    /// The text in the QR code.
    pub payload: String,
    /// The QR code as an SVG document.
    pub svg: String,
}

/// Result of pairing with a code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CodePairOutcome {
    Connected {
        name: String,
    },
    /// Paired; the user must type the port from the Wireless debugging screen.
    NeedsConnectPort {
        host: String,
    },
}

/// The Wi-Fi phone ShotHop keeps connected.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    id: String,
    name: String,
    /// adb serial it was last seen under.
    serial: String,
    /// `ip:port` it was last connected at.
    address: String,
}

impl Session {
    fn from_saved(phone: &SavedPhone) -> Self {
        Self {
            id: phone.id.clone(),
            name: phone.model.clone().unwrap_or_else(|| "your phone".into()),
            serial: phone.last_address.clone(),
            address: phone.last_address.clone(),
        }
    }
}

struct State {
    settings: WifiSettings,
    session: Option<Session>,
    attempt: u32,
    next_try: Option<Instant>,
    reconnecting: Option<Reconnecting>,
    pairing: PairingStatus,
    /// Increases with every pairing started or cancelled; results of older ones are ignored.
    generation: u64,
    cancel: Arc<AtomicBool>,
    /// USB phones switched to Wi-Fi mode (`adb tcpip`) by the cable-once setup.
    tcpip_phones: HashSet<String>,
}

type Listener = Box<dyn Fn(&WifiStatus) + Send + Sync>;

/// Runs the Wi-Fi flows and keeps the Wi-Fi phone connected.
pub struct WifiManager<A, S, V> {
    adb: A,
    store: S,
    view: V,
    timing: Timing,
    state: Mutex<State>,
    stopped: AtomicBool,
    /// Serialises reconnect checks; [`WifiManager::shutdown`] waits on it.
    check_lock: tokio::sync::Mutex<()>,
    listener: Listener,
}

fn step_status(step: Step) -> (PairingState, &'static str) {
    match step {
        Step::WaitingForScan => (
            PairingState::WaitingForScan,
            "On your phone, open Developer options > Wireless debugging > Pair device with QR code, and scan this code.",
        ),
        Step::Pairing => (PairingState::Pairing, "Pairing with your phone..."),
        Step::Connecting => (PairingState::Connecting, "Paired. Connecting over Wi-Fi..."),
    }
}

impl<A: WifiAdb, S: SettingsStore, V: DeviceView> WifiManager<A, S, V> {
    /// Loads the saved phones. In Wi-Fi mode the last phone becomes the one
    /// to keep connected, so the first [`WifiManager::check`] reconnects to it.
    pub fn new(
        adb: A,
        store: S,
        view: V,
        timing: Timing,
        listener: impl Fn(&WifiStatus) + Send + Sync + 'static,
    ) -> Self {
        // Store errors can name the settings file, whose path holds the
        // Windows user name, so the details stay out of the log.
        let settings = store.load().unwrap_or_else(|_| {
            log::warn!("couldn't read the saved Wi-Fi phones, starting without them");
            WifiSettings::default()
        });
        let session = match settings.mode {
            ConnectionMode::Wifi => settings.phones.first().map(Session::from_saved),
            ConnectionMode::Usb => None,
        };
        if settings.mode == ConnectionMode::Wifi {
            view.set_preferred_transport(Transport::Wifi);
        }
        Self {
            adb,
            store,
            view,
            timing,
            state: Mutex::new(State {
                settings,
                session,
                attempt: 0,
                next_try: None,
                reconnecting: None,
                pairing: PairingStatus::idle(),
                generation: 0,
                cancel: Arc::new(AtomicBool::new(false)),
                tcpip_phones: HashSet::new(),
            }),
            stopped: AtomicBool::new(false),
            check_lock: tokio::sync::Mutex::new(()),
            listener: Box::new(listener),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Every update leaves the state consistent.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn status_of(state: &State) -> WifiStatus {
        WifiStatus {
            mode: state.settings.mode,
            saved_phones: state.settings.phones.clone(),
            current_phone: state.session.as_ref().map(|s| s.id.clone()),
            reconnecting: state.reconnecting.clone(),
            pairing: state.pairing.clone(),
        }
    }

    pub fn status(&self) -> WifiStatus {
        Self::status_of(&self.lock())
    }

    fn emit(&self) {
        let status = self.status();
        (self.listener)(&status);
    }

    fn persist(&self, settings: &WifiSettings) {
        if self.store.save(settings).is_err() {
            log::warn!("couldn't save the Wi-Fi phones");
        }
    }

    // ----- Keeping the phone connected -----

    /// Ticks every `interval` until [`WifiManager::shutdown`].
    pub async fn run(&self, interval: Duration) {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if self.stopped.load(Ordering::SeqCst) {
                return;
            }
            self.check().await;
        }
    }

    fn clear_reconnecting(&self, state: &mut State) -> bool {
        state.attempt = 0;
        state.next_try = None;
        state.reconnecting.take().is_some()
    }

    /// One look: if the Wi-Fi phone is connected, note where; if it has
    /// dropped, try to reconnect when the next try is due.
    pub async fn check(&self) {
        let _check = self.check_lock.lock().await;
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        let session = {
            let mut state = self.lock();
            match (state.settings.mode, state.session.clone()) {
                (ConnectionMode::Wifi, Some(session)) => session,
                _ => {
                    let was = self.clear_reconnecting(&mut state);
                    drop(state);
                    if was {
                        self.view.set_reconnecting(None);
                        self.emit();
                    }
                    return;
                }
            }
        };

        let devices = self.view.devices();
        let mine = |d: &&Device| is_known_phone(d, &session.id, &session.serial, &session.address);
        if let Some(d) = devices
            .iter()
            .filter(mine)
            .find(|d| d.state != DeviceState::Offline)
        {
            self.connected_as(&session, &d.serial, None);
            return;
        }

        if self.lock().next_try.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let attempt = {
            let mut state = self.lock();
            state.attempt += 1;
            state.reconnecting = Some(Reconnecting {
                name: session.name.clone(),
                attempt: state.attempt,
            });
            state.attempt
        };
        if attempt == 1 {
            log::info!("the Wi-Fi phone isn't connected; reconnecting");
        }
        self.view.set_reconnecting(Some(session.name.clone()));
        self.emit();

        // A dead connection stays listed as offline; drop it before connecting again.
        for d in devices.iter().filter(mine) {
            let _ = self.adb.disconnect(Some(&d.serial)).await;
        }
        match flows::reconnect(&self.adb, &session.id, &session.address, &self.stopped).await {
            Ok(connected) => {
                log::info!("reconnected to the Wi-Fi phone after {attempt} tries");
                self.view.refresh().await;
                self.connected_as(&session, &connected.serial, connected.address.as_deref());
            }
            Err(_) => {
                self.lock().next_try = Some(Instant::now() + reconnect_delay(attempt));
            }
        }
    }

    /// Records that the session's phone is connected under `serial` (and at `address`).
    fn connected_as(&self, session: &Session, serial: &str, address: Option<&str>) {
        let address = address
            .map(str::to_owned)
            .or_else(|| split_host_port(serial).map(|_| serial.to_owned()));
        let mut state = self.lock();
        if state.session.as_ref().map(|s| &s.id) != Some(&session.id) {
            return;
        }
        let mut changed = self.clear_reconnecting(&mut state);
        let mut save = None;
        if let Some(current) = state.session.as_mut() {
            current.serial = serial.to_owned();
            if let Some(address) = address
                && current.address != address
            {
                current.address = address.clone();
                if let Some(phone) = state
                    .settings
                    .phones
                    .iter_mut()
                    .find(|p| p.id == session.id)
                {
                    phone.last_address = address;
                    save = Some(state.settings.clone());
                    changed = true;
                }
            }
        }
        drop(state);
        if let Some(settings) = save {
            self.persist(&settings);
        }
        if changed {
            self.view.set_reconnecting(None);
            self.emit();
        }
    }

    // ----- Pairing -----

    /// Starts a new pairing, cancelling any running one. Returns its generation and cancel flag.
    fn new_pairing(&self) -> (u64, Arc<AtomicBool>) {
        let mut state = self.lock();
        state.cancel.store(true, Ordering::SeqCst);
        state.generation += 1;
        state.cancel = Arc::new(AtomicBool::new(false));
        (state.generation, state.cancel.clone())
    }

    fn set_pairing(&self, generation: u64, state: PairingState, message: String) {
        {
            let mut s = self.lock();
            if s.generation != generation {
                return;
            }
            s.pairing = PairingStatus { state, message };
        }
        self.emit();
    }

    fn progress(&self, generation: u64) -> impl Fn(Step) + Send + Sync + '_ {
        move |step| {
            let (state, message) = step_status(step);
            self.set_pairing(generation, state, message.to_owned());
        }
    }

    /// Saves the phone a flow connected to and makes it the Wi-Fi phone.
    async fn adopt(&self, connected: Connected, method: PairMethod) -> String {
        self.view.refresh().await;
        let id = flows::phone_id(&self.adb, &connected).await;
        let model = self
            .view
            .devices()
            .into_iter()
            .find(|d| d.serial == connected.serial)
            .and_then(|d| d.model);
        let mut address = connected.address.clone();
        if address.is_none()
            && let Some(guid) = connected.guid.as_deref()
            && let Ok(services) = self.adb.mdns_services().await
        {
            address = services
                .into_iter()
                .find(|s| s.instance == guid && s.service == super::parse::CONNECT_SERVICE)
                .map(|s| s.address);
        }
        let address = address.unwrap_or_else(|| connected.serial.clone());
        let phone = SavedPhone {
            id: id.clone(),
            model: model.clone(),
            last_address: address.clone(),
            method,
        };
        let name = model.unwrap_or_else(|| "your phone".into());
        let settings = {
            let mut state = self.lock();
            state.settings.remember(phone);
            state.settings.mode = ConnectionMode::Wifi;
            state.session = Some(Session {
                id,
                name: name.clone(),
                serial: connected.serial,
                address,
            });
            self.clear_reconnecting(&mut state);
            state.settings.clone()
        };
        self.persist(&settings);
        self.view.set_preferred_transport(Transport::Wifi);
        self.view.set_reconnecting(None);
        log::info!("connected to a phone over Wi-Fi ({method:?})");
        self.emit();
        name
    }

    /// Ends a flow: saves the phone on success, shows the problem otherwise.
    async fn finish(
        &self,
        generation: u64,
        result: Result<Connected, WifiError>,
        method: PairMethod,
    ) -> Result<String, WifiError> {
        if self.lock().generation != generation {
            return Err(WifiError::Cancelled);
        }
        match result {
            Ok(connected) => {
                let name = self.adopt(connected, method).await;
                self.set_pairing(
                    generation,
                    PairingState::Connected,
                    format!("Connected to {name} over Wi-Fi."),
                );
                Ok(name)
            }
            Err(WifiError::Cancelled) => Err(WifiError::Cancelled),
            Err(e) => {
                log::warn!("Wi-Fi setup failed: {}", e.kind());
                self.set_pairing(generation, PairingState::Failed, e.to_string());
                Err(e)
            }
        }
    }

    /// Makes a QR code and waits in the background (2 minutes at most) for
    /// the phone to scan it, then pairs and connects. Progress arrives in
    /// `wifi-status` events.
    pub fn start_qr_pairing(self: &Arc<Self>) -> Result<QrPairing, WifiError> {
        let creds = QrCredentials::generate().map_err(WifiError::Message)?;
        let payload = creds.payload();
        let svg = qr_svg(&payload).map_err(WifiError::Message)?;
        let (generation, cancel) = self.new_pairing();
        // Shown before the command returns, so the dialog never shows the last pairing's result.
        let (state, message) = step_status(Step::WaitingForScan);
        self.set_pairing(generation, state, message.to_owned());
        let me = self.clone();
        tokio::spawn(async move {
            let result = {
                let progress = me.progress(generation);
                flows::qr_pair(&me.adb, &creds, &me.timing, &cancel, &progress).await
            };
            let _ = me.finish(generation, result, PairMethod::QrCode).await;
        });
        Ok(QrPairing { payload, svg })
    }

    /// Pairs with the address and 6-digit code from the phone's "Pair
    /// device with pairing code" screen, then connects.
    pub async fn pair_with_code(
        &self,
        address: &str,
        code: &str,
    ) -> Result<CodePairOutcome, WifiError> {
        let address = check_address(address).map_err(WifiError::Message)?;
        let code = check_pairing_code(code).map_err(WifiError::Message)?;
        let (generation, cancel) = self.new_pairing();
        let result = {
            let progress = self.progress(generation);
            flows::code_pair(&self.adb, &address, &code, &self.timing, &cancel, &progress).await
        };
        if result == Err(WifiError::NoConnectService) {
            let host = split_host_port(&address).map_or(address.clone(), |(h, _)| h.to_owned());
            self.set_pairing(
                generation,
                PairingState::NeedsPort,
                WifiError::NoConnectService.to_string(),
            );
            return Ok(CodePairOutcome::NeedsConnectPort { host });
        }
        let name = self
            .finish(generation, result, PairMethod::PairingCode)
            .await?;
        Ok(CodePairOutcome::Connected { name })
    }

    /// Connects to an address the user typed (`ip:port`).
    pub async fn connect_address(&self, address: &str) -> Result<String, WifiError> {
        let address = check_address(address).map_err(WifiError::Message)?;
        let method = if self.lock().pairing.state == PairingState::NeedsPort {
            PairMethod::PairingCode
        } else {
            PairMethod::Address
        };
        let (generation, _) = self.new_pairing();
        self.set_pairing(
            generation,
            PairingState::Connecting,
            format!("Connecting to {address}..."),
        );
        let result = flows::connect_address(&self.adb, &address).await;
        self.finish(generation, result, method).await
    }

    /// The ready USB phone: `serial` if given, else the active phone.
    fn usb_phone(&self, serial: Option<&str>) -> Result<String, WifiError> {
        let usable = |d: &Device| d.transport == Transport::Usb && d.state == DeviceState::Device;
        let found = match serial {
            Some(serial) => self
                .view
                .devices()
                .into_iter()
                .find(|d| d.serial == serial && usable(d)),
            None => self
                .view
                .active()
                .filter(|d| usable(d))
                .or_else(|| self.view.devices().into_iter().find(|d| usable(d))),
        };
        found.map(|d| d.serial).ok_or_else(|| {
            WifiError::Message(
                "Plug your phone in with a USB cable first, with USB debugging on and allowed."
                    .into(),
            )
        })
    }

    /// Cable-once setup: switches the USB phone to Wi-Fi and connects to it.
    pub async fn setup_with_cable(&self, serial: Option<&str>) -> Result<String, WifiError> {
        let serial = self.usb_phone(serial)?;
        let (generation, _) = self.new_pairing();
        self.set_pairing(
            generation,
            PairingState::Connecting,
            "Setting up Wi-Fi through the cable...".into(),
        );
        let result = flows::cable_setup(&self.adb, &serial, &self.timing).await;
        if result.is_ok() {
            self.lock().tcpip_phones.insert(serial);
        }
        self.finish(generation, result, PairMethod::Cable).await
    }

    /// Stops a pairing in progress.
    pub fn cancel_pairing(&self) -> WifiStatus {
        {
            let mut state = self.lock();
            state.cancel.store(true, Ordering::SeqCst);
            state.generation += 1;
            state.pairing = PairingStatus::idle();
        }
        self.emit();
        self.status()
    }

    // ----- Saved phones and mode -----

    /// Connects to a saved phone now.
    pub async fn connect_saved(&self, id: &str) -> Result<String, WifiError> {
        let phone = self
            .lock()
            .settings
            .find(id)
            .cloned()
            .ok_or_else(|| WifiError::Message("That phone is no longer saved.".into()))?;
        let (generation, _) = self.new_pairing();
        let name = phone.model.clone().unwrap_or_else(|| "your phone".into());
        self.set_pairing(
            generation,
            PairingState::Connecting,
            format!("Connecting to {name}..."),
        );
        let result = flows::reconnect(&self.adb, &phone.id, &phone.last_address, &self.stopped)
            .await
            .map_err(|e| {
                WifiError::Message(format!(
                    "Couldn't reach {name} ({e}). Check that Wireless debugging is on and the phone is on the same Wi-Fi as this PC."
                ))
            });
        self.finish(generation, result, phone.method).await
    }

    /// Forgets a saved phone, disconnecting it if it's the Wi-Fi phone.
    pub async fn forget(&self, id: &str) -> WifiStatus {
        let (settings, dropped) = {
            let mut state = self.lock();
            state.settings.forget(id);
            let dropped = if state.session.as_ref().is_some_and(|s| s.id == id) {
                self.clear_reconnecting(&mut state);
                state.session.take()
            } else {
                None
            };
            (state.settings.clone(), dropped)
        };
        self.persist(&settings);
        if let Some(session) = dropped {
            self.view.set_reconnecting(None);
            let _ = self.adb.disconnect(Some(&session.serial)).await;
            self.view.refresh().await;
        }
        self.emit();
        self.status()
    }

    /// Switches between USB and Wi-Fi. USB ends the Wi-Fi sessions; Wi-Fi
    /// connects the phone that's on the cable (or the last saved phone).
    pub async fn set_mode(&self, mode: ConnectionMode) -> Result<WifiStatus, WifiError> {
        match mode {
            ConnectionMode::Usb => {
                self.end_wifi().await;
                Ok(self.status())
            }
            ConnectionMode::Wifi => self.switch_to_wifi().await,
        }
    }

    /// Ends every Wi-Fi session and remembers that the user chose USB.
    async fn end_wifi(&self) {
        let (settings, tcpip) = {
            let mut state = self.lock();
            state.settings.mode = ConnectionMode::Usb;
            state.session = None;
            self.clear_reconnecting(&mut state);
            let tcpip: Vec<String> = state.tcpip_phones.drain().collect();
            (state.settings.clone(), tcpip)
        };
        self.persist(&settings);
        self.view.set_reconnecting(None);
        self.view.set_preferred_transport(Transport::Usb);
        if let Err(e) = self.adb.disconnect(None).await {
            log::warn!("couldn't end the Wi-Fi connections: {}", e.kind());
        }
        // Phones the cable-once setup switched to Wi-Fi mode stop listening on the network.
        let devices = self.view.devices();
        for serial in tcpip {
            if devices.iter().any(|d| d.serial == serial) {
                let _ = self.adb.usb(&serial).await;
            }
        }
        self.view.refresh().await;
        log::info!("switched to USB");
        self.emit();
    }

    async fn switch_to_wifi(&self) -> Result<WifiStatus, WifiError> {
        let devices = self.view.devices();
        // A phone on the cable: reconnect it if it's saved, otherwise set it up.
        if let Ok(usb) = self.usb_phone(None) {
            let probe = Connected {
                serial: usb.clone(),
                address: None,
                guid: None,
            };
            let id = flows::phone_id(&self.adb, &probe).await;
            let saved = self.lock().settings.find(&id).is_some();
            if saved && self.connect_saved(&id).await.is_ok() {
                return Ok(self.status());
            }
            self.setup_with_cable(Some(&usb)).await?;
            return Ok(self.status());
        }
        let first = self.lock().settings.phones.first().cloned();
        let Some(phone) = first else {
            if devices
                .iter()
                .any(|d| d.transport == Transport::Wifi && d.state == DeviceState::Device)
            {
                self.view.set_preferred_transport(Transport::Wifi);
                return Ok(self.status());
            }
            return Err(WifiError::Message(
                "Pair your phone first: choose Pair over Wi-Fi, or plug it in with a USB cable."
                    .into(),
            ));
        };
        let settings = {
            let mut state = self.lock();
            state.settings.mode = ConnectionMode::Wifi;
            state.session = Some(Session::from_saved(&phone));
            self.clear_reconnecting(&mut state);
            state.settings.clone()
        };
        self.persist(&settings);
        self.view.set_preferred_transport(Transport::Wifi);
        self.emit();
        // Connect now rather than at the next tick.
        self.check().await;
        Ok(self.status())
    }

    /// Stops reconnecting and pairing for good and ends the Wi-Fi sessions
    /// (the saved mode is kept, so the next start reconnects).
    pub async fn shutdown(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        {
            let mut state = self.lock();
            state.cancel.store(true, Ordering::SeqCst);
            state.generation += 1;
        }
        let _check = self.check_lock.lock().await;
        if let Err(e) = self.adb.disconnect(None).await {
            log::warn!("couldn't end the Wi-Fi connections: {}", e.kind());
        }
    }
}

#[cfg(test)]
mod tests;
