//! ShotHop core: copies new Android and iPhone screenshots to the Windows clipboard.

pub mod adb;
mod commands;
pub mod iphone;
pub mod logging;
pub mod notify;
pub mod privacy;
pub mod reminder;
pub mod screenshot;
pub mod settings;
mod shell;
pub mod support;
pub mod tray;
pub mod updater;
pub mod wifi;
pub mod window;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

use adb::manager::{POLL_INTERVAL, STATUS_EVENT};
use adb::{Adb, DeviceManager, DeviceState, SidecarRunner};
use iphone::{IPHONE_STATUS_EVENT, IphoneReceiver, PingInfo, PipelineDelivery};
use notify::Notifier;
use reminder::WifiReminder;
use screenshot::save::default_save_dir;
use screenshot::{
    AdbSource, COPIED_EVENT, ERROR_EVENT, Pipeline, PipelineConfig, PipelineEvent,
    STATUS_EVENT as PIPELINE_STATUS_EVENT, SystemClipboard, WATCH_INTERVAL,
};
use settings::SettingsManager;
use shell::{AppTray, MAIN_WINDOW, MINIMIZED_FLAG, TauriJsonStore};
use updater::{CLOCK_TICK, FIRST_CHECK_DELAY, TauriUpdates, UPDATE_STATUS_EVENT, UpdateManager};
use wifi::app::TauriStore;
use wifi::{Timing, WIFI_STATUS_EVENT, WifiManager};
use window::WindowRequests;

/// How often the Wi-Fi manager checks that the Wi-Fi phone is still connected.
const WIFI_CHECK_INTERVAL: Duration = Duration::from_secs(1);
/// Wait before the first Wi-Fi check, so the adb server is up and the
/// device list has been read once.
const WIFI_START_DELAY: Duration = Duration::from_secs(2);

/// Time allowed for `adb kill-server` when the app quits.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // First, so a second launch hands over before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second start from the Windows sign-in entry stays in the tray.
            if !args.iter().any(|a| a == MINIMIZED_FLAG) {
                shell::show_main_window(app);
            }
        }))
        // Next, so everything after it can log.
        .plugin(logging::plugin())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        // Driven from Rust only (src/updater.rs); the window has no updater permission.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .on_window_event(|window, event| {
            if window.label() != MAIN_WINDOW {
                return;
            }
            match event {
                // Closing the window keeps ShotHop running in the tray. The
                // window is destroyed, not hidden, so WebView2's processes
                // and their memory go too (see window.rs); it's created again
                // when opened.
                WindowEvent::CloseRequested { .. } => {
                    if let Some(requests) = window.try_state::<Arc<WindowRequests>>() {
                        requests.window_closed(shell::window_place(window));
                    }
                }
                WindowEvent::Destroyed => shell::main_window_destroyed(window.app_handle()),
                _ => {}
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let adb = Adb::new(SidecarRunner::new(handle.clone()));

            let settings: shell::AppSettingsManager = Arc::new(SettingsManager::load(
                TauriJsonStore::settings(handle.clone()),
            ));
            let current = settings.get();
            log::info!("ShotHop {} started", handle.package_info().version);
            app.manage(Arc::new(WifiReminder::new(current.wifi_reminder)));
            let notifier = Arc::new(Notifier::new(handle.config().identifier.clone()));
            notifier.set_enabled(current.notifications, current.sound);
            let default_save = default_save_dir();
            let mut config = current.apply_to(
                PipelineConfig::new(default_save.clone()),
                default_save.as_deref(),
            );
            config.history_dir = handle.path().app_cache_dir().ok().map(|d| d.join("recent"));

            let emitter = handle.clone();
            let devices: commands::AppDevices =
                Arc::new(DeviceManager::new(adb.clone(), move |status| {
                    if let Err(e) = emitter.emit(STATUS_EVENT, status) {
                        eprintln!("ShotHop could not send the device status to the window: {e}");
                    }
                    if let Some(tray) = emitter.try_state::<AppTray>() {
                        tray.update(&emitter, |i| i.device = status.clone());
                    }
                    if let Some(reminder) = emitter.try_state::<Arc<WifiReminder>>() {
                        reminder.observe_devices(status);
                    }
                }));
            let emitter = handle.clone();
            let pipeline: commands::AppPipeline = Arc::new(Pipeline::new(
                AdbSource::new(adb.clone()),
                SystemClipboard,
                config,
                move |event| send_pipeline_event(&emitter, event),
            ));
            let emitter = handle.clone();
            let wifi: commands::AppWifi = Arc::new(WifiManager::new(
                adb.clone(),
                TauriStore::new(handle.clone()),
                devices.clone(),
                Timing::default(),
                move |status| {
                    if let Err(e) = emitter.emit(WIFI_STATUS_EVENT, status) {
                        eprintln!("ShotHop could not send the Wi-Fi status to the window: {e}");
                    }
                    if let Some(tray) = emitter.try_state::<AppTray>() {
                        tray.update(&emitter, |i| i.mode = status.mode);
                    }
                    if emitter
                        .try_state::<Arc<WifiReminder>>()
                        .is_some_and(|r| r.observe_wifi(status))
                    {
                        shell::show_wifi_reminder(&emitter);
                    }
                },
            ));
            let emitter = handle.clone();
            let iphone: commands::AppIphone = Arc::new(IphoneReceiver::new(
                PipelineDelivery::new(pipeline.clone()),
                TauriJsonStore::iphone(handle.clone()),
                PingInfo {
                    app: "ShotHop".into(),
                    version: handle.package_info().version.to_string(),
                    pc_name: iphone::net::pc_name(),
                },
                move |status| {
                    if let Err(e) = emitter.emit(IPHONE_STATUS_EVENT, status) {
                        eprintln!("ShotHop could not send the iPhone status to the window: {e}");
                    }
                },
            ));
            // Off by default; on only if the user turned it on.
            iphone.want(current.iphone_receiver, current.iphone_port);
            let emitter = handle.clone();
            let announcer = notifier.clone();
            let updates: commands::AppUpdates = Arc::new(
                UpdateManager::new(
                    TauriUpdates::new(handle.clone()),
                    handle.package_info().version.to_string(),
                    current.check_updates,
                    TauriJsonStore::updates(handle.clone()),
                    move |status| {
                        if let Err(e) = emitter.emit(UPDATE_STATUS_EVENT, status) {
                            eprintln!(
                                "ShotHop could not send the update status to the window: {e}"
                            );
                        }
                        if let Some(tray) = emitter.try_state::<AppTray>() {
                            let waiting = status.waiting_version().map(str::to_owned);
                            tray.update(&emitter, |i| i.update = waiting);
                        }
                    },
                )
                .on_announce(move |update| announcer.update_available(&update.version)),
            );
            app.manage(updates.clone());
            app.manage(Arc::new(WindowRequests::new()));
            app.manage(settings);
            app.manage(notifier);
            let version_check = adb.clone();
            app.manage(adb);
            app.manage(devices.clone());
            app.manage(pipeline.clone());
            app.manage(wifi.clone());
            app.manage(iphone.clone());
            let tray = AppTray::build(&handle)?;
            app.manage(tray);
            // Started by Windows at sign-in: stay in the tray.
            if !std::env::args().any(|a| a == MINIMIZED_FLAG) {
                shell::show_main_window(&handle);
            }
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(WIFI_START_DELAY).await;
                wifi.run(WIFI_CHECK_INTERVAL).await
            });
            tauri::async_runtime::spawn(
                async move { updates.run(FIRST_CHECK_DELAY, CLOCK_TICK).await },
            );
            tauri::async_runtime::spawn(async move { iphone.sync().await });
            // Shows in the log that the bundled adb runs from where ShotHop is installed.
            tauri::async_runtime::spawn(async move {
                match version_check.version().await {
                    Ok(v) => log::info!(
                        "bundled adb {} (Platform-Tools {}) works",
                        v.adb,
                        v.platform_tools.as_deref().unwrap_or("unknown")
                    ),
                    Err(_) => log::warn!("the bundled adb didn't run"),
                }
            });
            let watched = devices.clone();
            tauri::async_runtime::spawn(async move { devices.run(POLL_INTERVAL).await });
            tauri::async_runtime::spawn(async move {
                pipeline
                    .run(WATCH_INTERVAL, || {
                        watched
                            .status()
                            .active
                            .filter(|d| d.state == DeviceState::Device)
                    })
                    .await
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::adb_version,
            commands::list_devices,
            commands::select_device,
            commands::get_status,
            commands::get_pipeline_status,
            commands::set_paused,
            commands::get_wifi_status,
            commands::start_qr_pairing,
            commands::cancel_pairing,
            commands::pair_with_code,
            commands::connect_wifi,
            commands::setup_wifi_with_cable,
            commands::connect_saved_phone,
            commands::forget_phone,
            commands::set_connection_mode,
            commands::get_history,
            commands::copy_again,
            commands::show_in_folder,
            commands::get_settings,
            commands::update_settings,
            commands::choose_save_folder,
            commands::export_logs,
            commands::get_update_status,
            commands::check_for_updates,
            commands::download_update,
            commands::restart_to_update,
            commands::dismiss_update,
            commands::skip_update,
            commands::open_release_notes,
            commands::take_shell_requests,
            commands::get_iphone_status,
            commands::get_iphone_pairing,
            commands::reset_iphone_pairing,
            commands::qr_code_svg,
            commands::open_iphone_guide,
        ])
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(e) => {
            eprintln!("ShotHop could not start: {e}");
            std::process::exit(1);
        }
    };
    app.run(|handle, event| {
        // Closing the window (the last one) must not quit: ShotHop lives in
        // the tray. Quit and updates exit with a code and aren't stopped.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = &event
        {
            api.prevent_exit();
            return;
        }
        if let RunEvent::Exit = event
            && handle.try_state::<Adb>().is_some()
        {
            if let Some(tray) = handle.try_state::<AppTray>() {
                tray.close();
            }
            log::info!("ShotHop is quitting");
            // Remind before Wi-Fi ends below, so it's shown once, as a
            // notification that stays after ShotHop has gone (FR-23).
            if handle
                .try_state::<Arc<WifiReminder>>()
                .is_some_and(|r| r.on_quit())
                && let Some(notifier) = handle.try_state::<Arc<Notifier>>()
            {
                notifier.wifi_reminder(true);
            }
            tauri::async_runtime::block_on(stop_core(handle.clone()));
        }
    });
}

/// Stops the core's work: lets a copy in progress finish, empties this
/// session's recent screenshots, ends Wi-Fi sessions (FR-23), stops polling
/// and stops the adb server we started, so no adb.exe outlives the app (a
/// running adb.exe would also block updates and uninstalls). Used when
/// quitting and before an update's installer starts.
pub(crate) async fn stop_core(handle: tauri::AppHandle) {
    let Some(adb) = handle.try_state::<Adb>() else {
        return;
    };
    let adb = adb.inner().clone().with_timeout(SHUTDOWN_TIMEOUT);
    let devices = handle
        .try_state::<commands::AppDevices>()
        .map(|d| d.inner().clone());
    let pipeline = handle
        .try_state::<commands::AppPipeline>()
        .map(|p| p.inner().clone());
    let wifi = handle
        .try_state::<commands::AppWifi>()
        .map(|w| w.inner().clone());
    // Stop listening for iPhones first, so no upload starts while quitting.
    if let Some(iphone) = handle
        .try_state::<commands::AppIphone>()
        .map(|i| i.inner().clone())
        && tokio::time::timeout(SHUTDOWN_TIMEOUT, iphone.shutdown())
            .await
            .is_err()
    {
        eprintln!("ShotHop stopped waiting for the iPhone receiver before quitting");
    }
    // Let a copy in progress finish, and start no new adb calls.
    if let Some(pipeline) = pipeline {
        if tokio::time::timeout(SHUTDOWN_TIMEOUT, pipeline.stop())
            .await
            .is_err()
        {
            eprintln!("ShotHop stopped waiting for a screenshot copy before quitting");
        }
        // This session's recent screenshots aren't kept.
        pipeline.clear_history();
    }
    // End the Wi-Fi sessions (FR-23) and stop reconnecting.
    if let Some(wifi) = wifi
        && tokio::time::timeout(SHUTDOWN_TIMEOUT, wifi.shutdown())
            .await
            .is_err()
    {
        eprintln!("ShotHop stopped waiting for Wi-Fi to disconnect before quitting");
    }
    // Stop polling first: an `adb devices` after kill-server would restart the server.
    if let Some(devices) = devices
        && tokio::time::timeout(SHUTDOWN_TIMEOUT, devices.stop())
            .await
            .is_err()
    {
        eprintln!("ShotHop stopped waiting for a slow adb call before quitting");
    }
    match adb.kill_server().await {
        Ok(()) => log::info!("stopped the adb server"),
        Err(e) => eprintln!("ShotHop could not stop the adb server: {e}"),
    }
}

/// Forwards a pipeline event to the window, the tray and the notifier.
fn send_pipeline_event(app: &tauri::AppHandle, event: &PipelineEvent) {
    match event {
        PipelineEvent::Status(status) => {
            if let Some(tray) = app.try_state::<AppTray>() {
                tray.update(app, |i| {
                    i.paused = status.paused;
                    i.pipeline_error = status.last_error.is_some();
                });
            }
        }
        PipelineEvent::Copied(copied) => {
            if let Some(notifier) = app.try_state::<Arc<Notifier>>() {
                let preview = app
                    .try_state::<commands::AppPipeline>()
                    .and_then(|p| p.preview_file(copied.id));
                notifier.copied(copied, preview);
            }
        }
        _ => {}
    }
    let sent = match event {
        PipelineEvent::Copied(copied) => app.emit(COPIED_EVENT, copied),
        PipelineEvent::Error(error) => app.emit(ERROR_EVENT, error),
        PipelineEvent::Status(status) => app.emit(PIPELINE_STATUS_EVENT, status),
        PipelineEvent::Watching { .. } => Ok(()),
    };
    if let Err(e) = sent {
        eprintln!("ShotHop could not send a screenshot update to the window: {e}");
    }
}
