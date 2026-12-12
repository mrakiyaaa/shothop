//! Typed Tauri commands: the only way the UI reaches the Rust core.

use std::sync::Arc;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;

use crate::adb::{Adb, AdbError, AdbVersion, Device, DeviceManager, DeviceStatus};
use crate::screenshot::save::default_save_dir;
use crate::screenshot::{AdbSource, Pipeline, PipelineStatus, ScreenshotCopied, SystemClipboard};
use crate::settings::{AppSettings, SettingsView};
use crate::shell::{AppSettingsManager, MAIN_WINDOW, apply_settings};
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

// ----- History -----

/// This session's recent screenshots, newest first (at most 20).
#[tauri::command]
pub fn get_history(pipeline: State<'_, AppPipeline>) -> Vec<ScreenshotCopied> {
    pipeline.history()
}

/// Puts a recent screenshot on the clipboard again.
#[tauri::command]
pub async fn copy_again(
    pipeline: State<'_, AppPipeline>,
    id: u64,
) -> Result<ScreenshotCopied, String> {
    pipeline.copy_again(id).await
}

/// Opens the folder of a recent screenshot in Explorer, with the file selected.
#[tauri::command]
pub async fn show_in_folder(pipeline: State<'_, AppPipeline>, id: u64) -> Result<(), String> {
    let path = pipeline.file_to_show(id)?;
    tauri::async_runtime::spawn_blocking(move || tauri_plugin_opener::reveal_item_in_dir(path))
        .await
        .map_err(|_| "Couldn't open the folder.".to_owned())?
        .map_err(|_| "Couldn't open the folder.".to_owned())
}

// ----- Settings -----

fn settings_view(app: &AppHandle, settings: &AppSettingsManager) -> SettingsView {
    let mut current = settings.get();
    // Windows is the source of truth for starting with Windows (the user
    // can turn it off in Task Manager).
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        current.start_with_windows = enabled;
    }
    SettingsView {
        settings: current,
        default_save_folder: default_save_dir().map(|p| p.to_string_lossy().into_owned()),
    }
}

/// The settings, plus the default save folder.
#[tauri::command]
pub fn get_settings(app: AppHandle, settings: State<'_, AppSettingsManager>) -> SettingsView {
    settings_view(&app, &settings)
}

/// Checks, saves and applies new settings. Returns what's now in effect.
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    manager: State<'_, AppSettingsManager>,
    settings: AppSettings,
) -> Result<SettingsView, String> {
    let settings = settings.validated()?;
    let autostart = app.autolaunch();
    let enabled = autostart.is_enabled().ok();
    if enabled != Some(settings.start_with_windows) {
        let changed = if settings.start_with_windows {
            autostart.enable()
        } else {
            autostart.disable()
        };
        if changed.is_err() {
            log::warn!("couldn't change starting with Windows");
            return Err("Couldn't change starting with Windows. Try again.".into());
        }
    }
    let saved = manager.update(settings)?;
    apply_settings(&app, &saved);
    Ok(settings_view(&app, &manager))
}

/// Asks the user for a folder to save copies in. Resolves to the folder, or
/// null if they cancelled. Doesn't change the settings.
#[tauri::command]
pub async fn choose_save_folder(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save copies of screenshots in");
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        dialog = dialog.set_parent(&window);
    }
    dialog.pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    let folder = rx
        .await
        .map_err(|_| "The folder picker closed unexpectedly.".to_owned())?;
    match folder.map(|f| f.into_path()) {
        None => Ok(None),
        Some(Ok(path)) => Ok(Some(path.to_string_lossy().into_owned())),
        Some(Err(_)) => Err("That folder can't be used. Pick a folder on this PC.".into()),
    }
}
