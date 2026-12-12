//! Saved phones and the USB/Wi-Fi choice, kept between runs.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Most phones remembered; the oldest is dropped beyond this.
pub const MAX_SAVED_PHONES: usize = 10;

/// How a phone was set up for Wi-Fi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairMethod {
    QrCode,
    PairingCode,
    Cable,
    /// Connected by typing its address.
    Address,
}

/// A phone ShotHop has connected to over Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPhone {
    /// The phone's hardware serial (or, failing that, its adb serial).
    pub id: String,
    pub model: Option<String>,
    /// `ip:port` it was last connected at.
    pub last_address: String,
    pub method: PairMethod,
}

/// USB or Wi-Fi, as the user last chose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    #[default]
    Usb,
    Wifi,
}

/// What's stored on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WifiSettings {
    pub mode: ConnectionMode,
    /// Most recently used first.
    pub phones: Vec<SavedPhone>,
}

impl WifiSettings {
    /// Adds or updates `phone` and moves it to the front.
    pub fn remember(&mut self, phone: SavedPhone) {
        self.phones.retain(|p| p.id != phone.id);
        self.phones.insert(0, phone);
        self.phones.truncate(MAX_SAVED_PHONES);
    }

    /// Removes the phone with `id`; returns whether it was there.
    pub fn forget(&mut self, id: &str) -> bool {
        let before = self.phones.len();
        self.phones.retain(|p| p.id != id);
        self.phones.len() != before
    }

    pub fn find(&self, id: &str) -> Option<&SavedPhone> {
        self.phones.iter().find(|p| p.id == id)
    }
}

/// Where [`WifiSettings`] are kept. The app uses `tauri-plugin-store`;
/// tests use [`MemoryStore`].
pub trait SettingsStore: Send + Sync + 'static {
    fn load(&self) -> Result<WifiSettings, String>;
    fn save(&self, settings: &WifiSettings) -> Result<(), String>;
}

impl<T: SettingsStore> SettingsStore for std::sync::Arc<T> {
    fn load(&self) -> Result<WifiSettings, String> {
        self.as_ref().load()
    }
    fn save(&self, settings: &WifiSettings) -> Result<(), String> {
        self.as_ref().save(settings)
    }
}

/// Settings kept in memory.
#[derive(Debug, Default)]
pub struct MemoryStore {
    settings: Mutex<WifiSettings>,
    /// When set, saving fails with this message.
    pub fail_save: Mutex<Option<String>>,
}

impl MemoryStore {
    pub fn new(settings: WifiSettings) -> Self {
        Self {
            settings: Mutex::new(settings),
            fail_save: Mutex::new(None),
        }
    }

    pub fn get(&self) -> WifiSettings {
        self.settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl SettingsStore for MemoryStore {
    fn load(&self) -> Result<WifiSettings, String> {
        Ok(self.get())
    }

    fn save(&self, settings: &WifiSettings) -> Result<(), String> {
        if let Some(e) = self
            .fail_save
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Err(e);
        }
        *self.settings.lock().unwrap_or_else(|e| e.into_inner()) = settings.clone();
        Ok(())
    }
}

/// Reads settings from stored JSON. Unknown or broken values give the
/// defaults instead of an error, so a damaged file never stops the app.
pub fn settings_from_json(value: Option<serde_json::Value>) -> WifiSettings {
    value
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone(id: &str, address: &str) -> SavedPhone {
        SavedPhone {
            id: id.into(),
            model: Some("SM S918B".into()),
            last_address: address.into(),
            method: PairMethod::QrCode,
        }
    }

    #[test]
    fn remember_moves_to_front_and_updates() {
        let mut s = WifiSettings::default();
        s.remember(phone("A", "10.0.0.1:1"));
        s.remember(phone("B", "10.0.0.2:1"));
        s.remember(phone("A", "10.0.0.1:2"));
        assert_eq!(s.phones.len(), 2);
        assert_eq!(s.phones[0], phone("A", "10.0.0.1:2"));
        assert_eq!(s.phones[1].id, "B");
    }

    #[test]
    fn remembers_at_most_ten() {
        let mut s = WifiSettings::default();
        for i in 0..12 {
            s.remember(phone(&format!("P{i}"), "10.0.0.1:1"));
        }
        assert_eq!(s.phones.len(), MAX_SAVED_PHONES);
        assert_eq!(s.phones[0].id, "P11");
        assert!(s.find("P0").is_none());
    }

    #[test]
    fn forget() {
        let mut s = WifiSettings::default();
        s.remember(phone("A", "10.0.0.1:1"));
        assert!(s.forget("A"));
        assert!(!s.forget("A"));
        assert!(s.phones.is_empty());
    }

    #[test]
    fn json_round_trip_and_shape() {
        let mut s = WifiSettings {
            mode: ConnectionMode::Wifi,
            ..WifiSettings::default()
        };
        s.remember(phone("A", "10.0.0.1:5555"));
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["mode"], "wifi");
        assert_eq!(json["phones"][0]["lastAddress"], "10.0.0.1:5555");
        assert_eq!(json["phones"][0]["method"], "qr_code");
        assert_eq!(settings_from_json(Some(json)), s);
    }

    #[test]
    fn broken_json_gives_defaults() {
        assert_eq!(settings_from_json(None), WifiSettings::default());
        assert_eq!(
            settings_from_json(Some(serde_json::json!({"mode": "laser"}))),
            WifiSettings::default()
        );
        // Missing fields take their defaults.
        assert_eq!(
            settings_from_json(Some(serde_json::json!({"mode": "wifi"}))).mode,
            ConnectionMode::Wifi
        );
    }

    #[test]
    fn memory_store_saves_and_can_fail() {
        let store = MemoryStore::default();
        let mut s = WifiSettings::default();
        s.remember(phone("A", "10.0.0.1:1"));
        store.save(&s).unwrap();
        assert_eq!(store.load().unwrap(), s);
        *store.fail_save.lock().unwrap() = Some("disk full".into());
        assert_eq!(store.save(&s).unwrap_err(), "disk full");
    }
}
