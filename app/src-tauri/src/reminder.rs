//! The Wireless debugging reminder (FR-23). A phone with Wireless debugging
//! left on accepts pairing requests on any network it joins, so when
//! ShotHop ends a Wi-Fi session (the user switches to USB, disconnects or
//! forgets the phone) or quits after using Wi-Fi, it reminds the user to turn
//! it off: once per session, and never after "Don't remind me again".

use std::sync::Mutex;

use crate::adb::{DeviceState, DeviceStatus, Transport};
use crate::wifi::{ConnectionMode, WifiStatus};

/// Event the window gets when it should show the reminder.
pub const WIFI_REMINDER_EVENT: &str = "wifi-reminder";

/// Title and text of the reminder notification.
pub const REMINDER_TITLE: &str = "Turn off Wireless debugging";
pub const REMINDER_TEXT: &str = "ShotHop has ended its Wi-Fi connection. If you're done, \
     turn off Wireless debugging on your phone. Used the cable once? Restart the phone.";

#[derive(Debug, Default)]
struct State {
    enabled: bool,
    /// A phone was connected over Wi-Fi this session.
    wifi_used: bool,
    /// The reminder was shown this session.
    reminded: bool,
    /// The last Wi-Fi status seen: mode and whether a session was on.
    last: Option<(ConnectionMode, bool)>,
}

/// Decides when to remind. Pure logic: the app shows the reminder.
#[derive(Debug, Default)]
pub struct WifiReminder {
    state: Mutex<State>,
}

impl WifiReminder {
    pub fn new(enabled: bool) -> Self {
        Self {
            state: Mutex::new(State {
                enabled,
                ..State::default()
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Turns reminders on or off ("Don't remind me again").
    pub fn set_enabled(&self, enabled: bool) {
        self.lock().enabled = enabled;
    }

    /// Notes whether a phone is connected over Wi-Fi.
    pub fn observe_devices(&self, status: &DeviceStatus) {
        if status
            .devices
            .iter()
            .any(|d| d.transport == Transport::Wifi && d.state == DeviceState::Device)
        {
            self.lock().wifi_used = true;
        }
    }

    /// Follows the Wi-Fi status. Returns true when a Wi-Fi session just
    /// ended and the reminder should be shown now.
    pub fn observe_wifi(&self, status: &WifiStatus) -> bool {
        let mut state = self.lock();
        let now = (status.mode, status.current_phone.is_some());
        let ended = match state.last {
            Some((before_mode, before_session)) => {
                (before_mode == ConnectionMode::Wifi && now.0 == ConnectionMode::Usb)
                    || (before_session && !now.1)
            }
            None => false,
        };
        state.last = Some(now);
        ended && Self::take(&mut state)
    }

    /// The app is quitting. Returns true when the reminder should be shown.
    pub fn on_quit(&self) -> bool {
        Self::take(&mut self.lock())
    }

    fn take(state: &mut State) -> bool {
        if state.enabled && state.wifi_used && !state.reminded {
            state.reminded = true;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::{ConnectionState, Device};
    use crate::wifi::{PairingState, PairingStatus};

    fn wifi_phone(state: DeviceState) -> DeviceStatus {
        let device = Device {
            serial: "192.168.1.20:41235".into(),
            state,
            transport: Transport::Wifi,
            model: Some("SM S918B".into()),
            product: None,
        };
        DeviceStatus {
            state: ConnectionState::Connected,
            devices: vec![device.clone()],
            active: Some(device),
            message: String::new(),
        }
    }

    fn usb_phone() -> DeviceStatus {
        let device = Device {
            serial: "R5CT".into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: None,
            product: None,
        };
        DeviceStatus {
            state: ConnectionState::Connected,
            devices: vec![device.clone()],
            active: Some(device),
            message: String::new(),
        }
    }

    fn wifi(mode: ConnectionMode, session: bool) -> WifiStatus {
        WifiStatus {
            mode,
            saved_phones: Vec::new(),
            current_phone: session.then(|| "R5CT".to_owned()),
            reconnecting: None,
            pairing: PairingStatus {
                state: PairingState::Idle,
                message: String::new(),
            },
        }
    }

    #[test]
    fn the_notification_also_covers_phones_set_up_with_the_cable() {
        // `adb tcpip` keeps the phone listening whatever Wireless debugging says.
        assert!(REMINDER_TEXT.contains("turn off Wireless debugging"));
        assert!(REMINDER_TEXT.contains("Restart the phone"));
        // Windows cuts long toast bodies short.
        assert!(REMINDER_TEXT.len() <= 160, "{}", REMINDER_TEXT.len());
    }

    #[test]
    fn switching_to_usb_after_wifi_reminds_once() {
        let r = WifiReminder::new(true);
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
        r.observe_devices(&wifi_phone(DeviceState::Device));
        assert!(r.observe_wifi(&wifi(ConnectionMode::Usb, false)));
        // Once per session: not again, not at quit.
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Usb, false)));
        assert!(!r.on_quit());
    }

    #[test]
    fn forgetting_the_wifi_phone_reminds() {
        let r = WifiReminder::new(true);
        r.observe_devices(&wifi_phone(DeviceState::Device));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
        assert!(r.observe_wifi(&wifi(ConnectionMode::Wifi, false)));
    }

    #[test]
    fn quitting_after_wifi_reminds() {
        let r = WifiReminder::new(true);
        r.observe_wifi(&wifi(ConnectionMode::Wifi, true));
        r.observe_devices(&wifi_phone(DeviceState::Device));
        assert!(r.on_quit());
        assert!(!r.on_quit());
    }

    #[test]
    fn no_reminder_without_a_wifi_connection() {
        let r = WifiReminder::new(true);
        r.observe_devices(&usb_phone());
        // An unauthorized Wi-Fi phone never worked over Wi-Fi.
        r.observe_devices(&wifi_phone(DeviceState::Offline));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Usb, false)));
        assert!(!r.on_quit());
    }

    #[test]
    fn the_first_status_is_not_a_change() {
        let r = WifiReminder::new(true);
        r.observe_devices(&wifi_phone(DeviceState::Device));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Usb, false)));
        // A drop keeps the session (reconnecting): no reminder.
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Wifi, true)));
    }

    #[test]
    fn dont_remind_me_again() {
        let r = WifiReminder::new(true);
        r.observe_devices(&wifi_phone(DeviceState::Device));
        r.observe_wifi(&wifi(ConnectionMode::Wifi, true));
        r.set_enabled(false);
        assert!(!r.observe_wifi(&wifi(ConnectionMode::Usb, false)));
        assert!(!r.on_quit());
        // Off from the start (saved setting).
        let r = WifiReminder::new(false);
        r.observe_devices(&wifi_phone(DeviceState::Device));
        assert!(!r.on_quit());
    }
}
