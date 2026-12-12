//! ShotHop core: copies new Android screenshots to the Windows clipboard.

pub mod adb;
mod commands;
pub mod logging;
pub mod screenshot;
pub mod wifi;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager, RunEvent};

use adb::manager::{POLL_INTERVAL, STATUS_EVENT};
use adb::{Adb, DeviceManager, DeviceState, SidecarRunner};
use screenshot::save::default_save_dir;
use screenshot::{
    AdbSource, COPIED_EVENT, ERROR_EVENT, Pipeline, PipelineConfig, PipelineEvent,
    STATUS_EVENT as PIPELINE_STATUS_EVENT, SystemClipboard, WATCH_INTERVAL,
};

/// Time allowed for `adb kill-server` when the app quits.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init();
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
            let emitter = handle.clone();
            let pipeline: commands::AppPipeline = Arc::new(Pipeline::new(
                AdbSource::new(adb.clone()),
                SystemClipboard,
                PipelineConfig::new(default_save_dir()),
                move |event| send_pipeline_event(&emitter, event),
            ));
            app.manage(adb);
            app.manage(devices.clone());
            app.manage(pipeline.clone());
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
            let pipeline = handle
                .try_state::<commands::AppPipeline>()
                .map(|p| p.inner().clone());
            let result = tauri::async_runtime::block_on(async move {
                // Let a copy in progress finish, and start no new adb calls.
                if let Some(pipeline) = pipeline
                    && tokio::time::timeout(SHUTDOWN_TIMEOUT, pipeline.stop())
                        .await
                        .is_err()
                {
                    eprintln!("ShotHop stopped waiting for a screenshot copy before quitting");
                }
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

/// Forwards a pipeline event to the window.
fn send_pipeline_event(app: &tauri::AppHandle, event: &PipelineEvent) {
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
