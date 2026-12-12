//! Typed Tauri commands: the only way the UI reaches the Rust core.

use std::sync::Arc;

use tauri::State;

use crate::adb::{Adb, AdbError, AdbVersion, Device, DeviceManager, DeviceStatus};
use crate::screenshot::{AdbSource, Pipeline, PipelineStatus, SystemClipboard};
use crate::wifi::app::TauriStore;
use crate::wifi::{CodePairOutcome, ConnectionMode, QrPairing, WifiError, WifiManager, WifiStatus};

/// The device manager the app runs, shared with the commands.
pub type AppDevices = Arc<DeviceManager<Adb>>;

/// The screenshot pipeline the app runs, shared with the commands.
pub type AppPipeline = Arc<Pipeline<AdbSource, SystemClipboard>>;

/// The Wi-Fi manager the app runs, shared with the commands.
pub type AppWifi = Arc<WifiManager<Adb, TauriStore<tauri::Wry>, AppDevices>>;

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

/// Returns the screenshot pipeline's status (also sent as the `pipeline-status` event).
#[tauri::command]
pub fn get_pipeline_status(pipeline: State<'_, AppPipeline>) -> PipelineStatus {
    pipeline.status()
}

/// Pauses or resumes copying screenshots and returns the new status.
#[tauri::command]
pub fn set_paused(pipeline: State<'_, AppPipeline>, paused: bool) -> PipelineStatus {
    pipeline.set_paused(paused)
}

/// Returns the Wi-Fi status: mode, saved phones, reconnecting and pairing
/// progress (also sent as the `wifi-status` event).
#[tauri::command]
pub fn get_wifi_status(wifi: State<'_, AppWifi>) -> WifiStatus {
    wifi.status()
}

/// Makes a QR code for Wi-Fi pairing and waits in the background for the
/// phone to scan it. Progress arrives in `wifi-status` events.
#[tauri::command]
pub async fn start_qr_pairing(wifi: State<'_, AppWifi>) -> Result<QrPairing, WifiError> {
    wifi.start_qr_pairing()
}

/// Stops a pairing in progress.
#[tauri::command]
pub fn cancel_pairing(wifi: State<'_, AppWifi>) -> WifiStatus {
    wifi.cancel_pairing()
}

/// Pairs with the address and 6-digit code shown on the phone, then connects.
#[tauri::command]
pub async fn pair_with_code(
    wifi: State<'_, AppWifi>,
    address: String,
    code: String,
) -> Result<CodePairOutcome, WifiError> {
    wifi.pair_with_code(&address, &code).await
}

/// Connects to a phone at `address` (`ip:port`). Returns the phone's name.
#[tauri::command]
pub async fn connect_wifi(wifi: State<'_, AppWifi>, address: String) -> Result<String, WifiError> {
    wifi.connect_address(&address).await
}

/// Sets up Wi-Fi through the USB cable (Android 10 and older). Uses the
/// phone with `serial`, or the active USB phone. Returns the phone's name.
#[tauri::command]
pub async fn setup_wifi_with_cable(
    wifi: State<'_, AppWifi>,
    serial: Option<String>,
) -> Result<String, WifiError> {
    wifi.setup_with_cable(serial.as_deref()).await
}

/// Connects to a saved phone now. Returns the phone's name.
#[tauri::command]
pub async fn connect_saved_phone(
    wifi: State<'_, AppWifi>,
    id: String,
) -> Result<String, WifiError> {
    wifi.connect_saved(&id).await
}

/// Forgets a saved phone.
#[tauri::command]
pub async fn forget_phone(wifi: State<'_, AppWifi>, id: String) -> Result<WifiStatus, WifiError> {
    Ok(wifi.forget(&id).await)
}

/// Switches between USB and Wi-Fi.
#[tauri::command]
pub async fn set_connection_mode(
    wifi: State<'_, AppWifi>,
    mode: ConnectionMode,
) -> Result<WifiStatus, WifiError> {
    wifi.set_mode(mode).await
}
