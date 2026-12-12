//! ShotHop core: copies new Android screenshots to the Windows clipboard.

pub mod adb;
mod commands;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent};

use adb::manager::{POLL_INTERVAL, STATUS_EVENT};
use adb::{Adb, DeviceManager, SidecarRunner};

/// Time allowed for `adb kill-server` when the app quits.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let adb = Adb::new(SidecarRunner::new(handle.clone()));
            let emitter = handle.clone();
            let devices: commands::AppDevices =
                Arc::new(DeviceManager::new(adb.clone(), move |status| {
                    if let Err(e) = emitter.emit(STATUS_EVENT, status) {
                        eprintln!("ShotHop could not send the device status to the window: {e}");
                    }
                }));
            app.manage(adb);
            app.manage(devices.clone());
            tauri::async_runtime::spawn(async move { devices.run(POLL_INTERVAL).await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::adb_version,
            commands::list_devices,
            commands::select_device,
            commands::get_status,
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
        if let RunEvent::Exit = event
            && let Some(adb) = handle.try_state::<Adb>()
        {
            // Stop the adb server we started, so no adb.exe outlives the app
            // (a running adb.exe would also block updates and uninstalls).
            let adb = adb.inner().clone().with_timeout(SHUTDOWN_TIMEOUT);
            let devices = handle
                .try_state::<commands::AppDevices>()
                .map(|d| d.inner().clone());
            let result = tauri::async_runtime::block_on(async move {
                // Stop polling first: an `adb devices` after kill-server would restart the server.
                if let Some(devices) = devices
                    && tokio::time::timeout(SHUTDOWN_TIMEOUT, devices.stop())
                        .await
                        .is_err()
                {
                    eprintln!("ShotHop stopped waiting for a slow adb call before quitting");
                }
                adb.kill_server().await
            });
            if let Err(e) = result {
                eprintln!("ShotHop could not stop the adb server: {e}");
            }
        }
    });
}
