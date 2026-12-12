//! Typed Tauri commands: the only way the UI reaches the Rust core.

use std::sync::Arc;

use tauri::State;

use crate::adb::{Adb, AdbError, AdbVersion, Device, DeviceManager, DeviceStatus};
use crate::screenshot::{AdbSource, Pipeline, PipelineStatus, SystemClipboard};

/// The device manager the app runs, shared with the commands.
pub type AppDevices = Arc<DeviceManager<Adb>>;

/// The screenshot pipeline the app runs, shared with the commands.
pub type AppPipeline = Arc<Pipeline<AdbSource, SystemClipboard>>;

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
