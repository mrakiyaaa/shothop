//! Typed Tauri commands: the only way the UI reaches the Rust core.

use std::sync::Arc;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;

use crate::adb::{Adb, AdbError, AdbVersion, Device, DeviceManager, DeviceStatus};
use crate::iphone::{IphonePairing, IphoneReceiver, IphoneStatus, PipelineDelivery};
use crate::privacy::Redactor;
use crate::screenshot::save::default_save_dir;
use crate::screenshot::{AdbSource, Pipeline, PipelineStatus, ScreenshotCopied, SystemClipboard};
use crate::settings::{AppSettings, SettingsView};
use crate::shell::{self, AppSettingsManager, MAIN_WINDOW, TauriJsonStore, apply_settings};
use crate::support::{AboutInfo, export_to_file, windows_version};
use crate::updater::{InstallOutcome, TauriUpdates, UpdateManager, UpdateStatus, release_url};
use crate::wifi::app::TauriStore;
use crate::wifi::{CodePairOutcome, ConnectionMode, QrPairing, WifiError, WifiManager, WifiStatus};
use crate::window::{PendingRequests, WindowRequests};

/// The device manager the app runs, shared with the commands.
pub type AppDevices = Arc<DeviceManager<Adb>>;

/// The screenshot pipeline the app runs, shared with the commands.
pub type AppPipeline = Arc<Pipeline<AdbSource, SystemClipboard>>;

/// The Wi-Fi manager the app runs, shared with the commands.
pub type AppWifi = Arc<WifiManager<Adb, TauriStore<tauri::Wry>, AppDevices>>;

/// The iPhone receiver the app runs, shared with the commands.
pub type AppIphone =
    Arc<IphoneReceiver<PipelineDelivery<AdbSource, SystemClipboard>, TauriJsonStore<tauri::Wry>>>;

/// The update checker the app runs, shared with the commands.
pub type AppUpdates = Arc<UpdateManager<TauriUpdates<tauri::Wry>>>;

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

// ----- Logs -----

fn on_off(value: bool) -> String {
    if value { "on" } else { "off" }.to_owned()
}

/// Settings and Wi-Fi state for `about.txt`: no paths, serials or addresses.
fn about_details(settings: &AppSettings, wifi: Option<&WifiStatus>) -> Vec<(String, String)> {
    let mut details = vec![
        ("Keep copies".to_owned(), on_off(settings.keep_copies)),
        (
            "Save folder".to_owned(),
            if settings.save_folder.is_some() {
                "chosen by the user"
            } else {
                "default"
            }
            .to_owned(),
        ),
        ("Notifications".to_owned(), on_off(settings.notifications)),
        ("Sound".to_owned(), on_off(settings.sound)),
        (
            "Start with Windows".to_owned(),
            on_off(settings.start_with_windows),
        ),
        (
            "Image size".to_owned(),
            format!("{}%", settings.image_scale),
        ),
        (
            "Extra folders".to_owned(),
            settings.custom_folders.len().to_string(),
        ),
        (
            "Wireless debugging reminder".to_owned(),
            on_off(settings.wifi_reminder),
        ),
        (
            "Check for updates".to_owned(),
            on_off(settings.check_updates),
        ),
        (
            "Receive from iPhone".to_owned(),
            on_off(settings.iphone_receiver),
        ),
    ];
    if let Some(wifi) = wifi {
        details.push((
            "Connection mode".to_owned(),
            match wifi.mode {
                ConnectionMode::Usb => "USB",
                ConnectionMode::Wifi => "Wi-Fi",
            }
            .to_owned(),
        ));
        details.push((
            "Saved Wi-Fi phones".to_owned(),
            wifi.saved_phones.len().to_string(),
        ));
    }
    details
}

/// Asks where to save, then writes a zip with ShotHop's logs and an
/// `about.txt` (app, Windows and adb versions), and shows it in Explorer.
/// Resolves to the zip's path, or null if the user cancelled.
#[tauri::command]
pub async fn export_logs(
    app: AppHandle,
    adb: State<'_, Adb>,
    manager: State<'_, AppSettingsManager>,
    wifi: State<'_, AppWifi>,
) -> Result<Option<String>, String> {
    let now = tauri_plugin_log::TimezoneStrategy::UseLocal.get_now();
    let (date, time) = (
        format!(
            "{:04}-{:02}-{:02}",
            now.year(),
            u8::from(now.month()),
            now.day()
        ),
        format!("{:02}-{:02}-{:02}", now.hour(), now.minute(), now.second()),
    );

    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Export ShotHop logs")
        .set_file_name(format!("shothop-logs-{date}-{time}.zip"))
        .add_filter("Zip file", &["zip"]);
    if let Some(dir) = dirs::desktop_dir() {
        dialog = dialog.set_directory(dir);
    }
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        dialog = dialog.set_parent(&window);
    }
    dialog.save_file(move |path| {
        let _ = tx.send(path);
    });
    let chosen = rx
        .await
        .map_err(|_| "The save dialog closed unexpectedly.".to_owned())?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let path = chosen
        .into_path()
        .map_err(|_| "That place can't be used. Pick a folder on this PC.".to_owned())?;

    let adb_version = match adb.version().await {
        Ok(v) => match v.platform_tools {
            Some(pt) => format!("{} (Platform-Tools {pt})", v.adb),
            None => v.adb,
        },
        Err(_) => "couldn't run adb".to_owned(),
    };
    let about = AboutInfo {
        app_version: app.package_info().version.to_string(),
        windows: windows_version(),
        adb: adb_version,
        exported: format!("{date} {}", time.replace('-', ":")),
        details: about_details(&manager.get(), Some(&wifi.status())),
    };
    let log_dir = app.path().app_log_dir().ok();
    log::info!("exporting the logs");
    log::logger().flush();
    let target = path.clone();
    let names = tauri::async_runtime::spawn_blocking(move || {
        export_to_file(&target, log_dir.as_deref(), &about, &Redactor::from_env())
    })
    .await
    .map_err(|_| "Couldn't export the logs.".to_owned())?
    .map_err(|e| {
        log::warn!("couldn't export the logs");
        e.to_string()
    })?;
    log::info!("exported {} files", names.len());
    let shown = path.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        tauri_plugin_opener::reveal_item_in_dir(shown)
    })
    .await;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Returns the update status (also sent as the `update-status` event).
#[tauri::command]
pub fn get_update_status(updates: State<'_, AppUpdates>) -> UpdateStatus {
    updates.status()
}

/// Checks GitHub for a newer ShotHop now (the user pressed the button).
#[tauri::command]
pub async fn check_for_updates(updates: State<'_, AppUpdates>) -> Result<UpdateStatus, String> {
    Ok(updates.check(true).await)
}

/// "Update now" or "Try again": downloads the update on offer and checks
/// its signature. Installs nothing; progress and the result arrive as
/// `update-status` events (`ready` waits for "Restart now").
#[tauri::command]
pub async fn download_update(updates: State<'_, AppUpdates>) -> Result<UpdateStatus, String> {
    let updates = updates.inner().clone();
    Ok(updates.download().await)
}

/// "Restart now": installs the downloaded update. ShotHop stops its adb
/// server first (the installer replaces adb.exe), then the installer closes
/// ShotHop and opens the new version.
#[tauri::command]
pub async fn restart_to_update(
    app: AppHandle,
    updates: State<'_, AppUpdates>,
) -> Result<UpdateStatus, String> {
    let updates = updates.inner().clone();
    let handle = app.clone();
    let outcome = updates
        .restart(async move {
            shell::hide_tray(&handle).await;
            crate::stop_core(handle).await;
        })
        .await;
    if outcome == InstallOutcome::FailedAfterShutdown {
        // adb and Wi-Fi are stopped: start again cleanly.
        log::warn!("restarting after a failed update");
        app.restart();
    }
    Ok(updates.status())
}

/// "Later": hides the update banner for 24 hours (not for a critical update).
#[tauri::command]
pub fn dismiss_update(updates: State<'_, AppUpdates>) -> UpdateStatus {
    updates.later()
}

/// "Skip this version": no banner for this version; the next one shows.
#[tauri::command]
pub fn skip_update(updates: State<'_, AppUpdates>) -> UpdateStatus {
    updates.skip()
}

/// Opens the release notes of `version` on GitHub in the browser.
#[tauri::command]
pub fn open_release_notes(version: String) -> Result<(), String> {
    if version.is_empty()
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err("That isn't a ShotHop version.".into());
    }
    tauri_plugin_opener::open_url(release_url(&version), None::<&str>)
        .map_err(|_| "Couldn't open the browser.".to_owned())
}

// ----- iPhone -----

/// The interactive iPhone setup guide on the website (`iphoneSetupUrl` in
/// app/src/config/iphone.ts; a test keeps them equal).
pub const IPHONE_GUIDE_URL: &str = "https://shothop.lakshitha.me/iphone-setup";
/// Longest text [`qr_code_svg`] turns into a QR code.
const MAX_QR_TEXT: usize = 512;

/// The iPhone receiver's status (also sent as the `iphone-status` event).
#[tauri::command]
pub fn get_iphone_status(iphone: State<'_, AppIphone>) -> IphoneStatus {
    iphone.status()
}

/// QR 2: the pairing data for the shortcut (holds the token). Only while
/// receiving from iPhone is on.
#[tauri::command]
pub async fn get_iphone_pairing(iphone: State<'_, AppIphone>) -> Result<IphonePairing, String> {
    iphone.pairing().await
}

/// Makes a new pairing token: phones paired before must scan QR 2 again.
#[tauri::command]
pub async fn reset_iphone_pairing(iphone: State<'_, AppIphone>) -> Result<IphoneStatus, String> {
    iphone.reset_pairing().await
}

/// A QR code for a web link (QR 1, the shortcut's iCloud link), as SVG.
#[tauri::command]
pub fn qr_code_svg(text: String) -> Result<String, String> {
    let link = text.starts_with("https://") && text.len() <= MAX_QR_TEXT;
    if !link || text.chars().any(char::is_whitespace) {
        return Err("That isn't a web link.".into());
    }
    crate::wifi::qr::qr_svg(&text)
}

/// Opens the iPhone setup guide on the website in the browser.
#[tauri::command]
pub fn open_iphone_guide() -> Result<(), String> {
    tauri_plugin_opener::open_url(IPHONE_GUIDE_URL, None::<&str>)
        .map_err(|_| "Couldn't open the browser.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_details_hold_no_paths() {
        let settings = AppSettings {
            save_folder: Some(r"D:\Shots".into()),
            custom_folders: vec!["/sdcard/Shots".into()],
            ..AppSettings::default()
        };
        let details = about_details(&settings, None);
        let text: String = details.iter().map(|(n, v)| format!("{n}: {v}\n")).collect();
        assert!(text.contains("Save folder: chosen by the user"));
        assert!(text.contains("Extra folders: 1"));
        assert!(text.contains("Image size: 100%"));
        assert!(text.contains("Check for updates: on"));
        assert!(text.contains("Receive from iPhone: off"));
        assert!(!text.contains("Shots"), "{text}");
    }

    #[test]
    fn iphone_guide_url_matches_the_ui_config() {
        let config = include_str!("../../src/config/iphone.ts");
        let line = format!("export const iphoneSetupUrl = \"{IPHONE_GUIDE_URL}\";");
        assert!(
            config.contains(&line),
            "{line} missing from app/src/config/iphone.ts"
        );
        assert!(qr_code_svg(IPHONE_GUIDE_URL.into()).is_ok());
    }

    #[test]
    fn qr_codes_only_for_web_links() {
        assert!(qr_code_svg("https://www.icloud.com/shortcuts/abc123".into()).is_ok());
        assert!(qr_code_svg("http://example.com".into()).is_err());
        assert!(qr_code_svg("https://x y".into()).is_err());
        assert!(qr_code_svg(format!("https://{}", "a".repeat(600))).is_err());
    }
}

// ----- Window -----

/// Called by the page once it listens for events: returns what was asked of
/// the window before then (a screen to open, a tray error, the Wireless
/// debugging reminder). Later requests arrive as events.
#[tauri::command]
pub fn take_shell_requests(requests: State<'_, Arc<WindowRequests>>) -> PendingRequests {
    requests.take()
}
