//! Typed Tauri commands: the only way the UI reaches the Rust core.

use tauri::AppHandle;

use crate::adb::{self, AdbError, AdbVersion, sidecar};

/// Returns the version of the bundled adb.
#[tauri::command]
pub async fn adb_version(app: AppHandle) -> Result<AdbVersion, AdbError> {
    let stdout = sidecar::run_ok(&app, &["version"], sidecar::DEFAULT_TIMEOUT).await?;
    adb::parse_adb_version(&stdout)
}
