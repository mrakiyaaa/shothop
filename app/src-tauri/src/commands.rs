//! Typed Tauri commands: the only way the UI reaches the Rust core.

use std::sync::Arc;

use tauri::State;

use crate::adb::{Adb, AdbError, AdbVersion, Device, DeviceManager, DeviceStatus};

/// The device manager the app runs, shared with the commands.
pub type AppDevices = Arc<DeviceManager<Adb>>;

/// Returns the version of the bundled adb.
#[tauri::command]
pub async fn adb_version(adb: State<'_, Adb>) -> Result<AdbVersion, AdbError> {
    adb.version().await
}

/// Lists connected phones, asking adb right now.
#[tauri::command]
pub async fn list_devices(devices: State<'_, AppDevices>) -> Result<Vec<Device>, AdbError> {
    devices.refresh().await
}

/// Makes the phone with `serial` the active one and returns the new status.
#[tauri::command]
pub fn select_device(
    devices: State<'_, AppDevices>,
    serial: String,
) -> Result<DeviceStatus, AdbError> {
    devices.select(&serial)
}

/// Returns the latest connection status (also sent as the `device-status` event).
#[tauri::command]
pub fn get_status(devices: State<'_, AppDevices>) -> DeviceStatus {
    devices.status()
}
