//! Glue between the Wi-Fi manager and the app: settings in
//! `tauri-plugin-store`, and the device manager as the [`DeviceView`].

use std::sync::Arc;

use tauri::{AppHandle, Runtime};
use tauri_plugin_store::StoreExt;

use super::manager::DeviceView;
use super::saved::{SettingsStore, WifiSettings, settings_from_json};
use crate::adb::{AdbApi, Device, DeviceManager, Transport};

/// File (in the app's data folder) that holds the saved phones.
pub const STORE_FILE: &str = "wifi.json";
const SETTINGS_KEY: &str = "settings";

/// Wi-Fi settings in `tauri-plugin-store`.
pub struct TauriStore<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> TauriStore<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

impl<R: Runtime> SettingsStore for TauriStore<R> {
    fn load(&self) -> Result<WifiSettings, String> {
        let store = self.app.store(STORE_FILE).map_err(|e| e.to_string())?;
        Ok(settings_from_json(store.get(SETTINGS_KEY)))
    }

    fn save(&self, settings: &WifiSettings) -> Result<(), String> {
        let store = self.app.store(STORE_FILE).map_err(|e| e.to_string())?;
        let value = serde_json::to_value(settings).map_err(|e| e.to_string())?;
        store.set(SETTINGS_KEY, value);
        store.save().map_err(|e| e.to_string())
    }
}

impl<A: AdbApi> DeviceView for Arc<DeviceManager<A>> {
    fn devices(&self) -> Vec<Device> {
        self.status().devices
    }

    fn active(&self) -> Option<Device> {
        self.status().active
    }

    fn set_reconnecting(&self, name: Option<String>) {
        DeviceManager::set_reconnecting(self, name);
    }

    fn set_preferred_transport(&self, transport: Transport) {
        DeviceManager::set_preferred_transport(self, transport);
    }

    async fn refresh(&self) {
        // A failed refresh shows in the device status.
        let _ = DeviceManager::refresh(self).await;
    }
}
