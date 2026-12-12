//! Everything that talks to the bundled `adb.exe` lives here.
//!
//! The Rust core owns all ADB work; the UI only sees typed results through
//! Tauri commands.

pub mod client;
pub mod devices;
pub mod manager;
pub mod sidecar;
pub mod version;

use std::future::Future;
use std::time::Duration;

pub use client::{Adb, AdbRunner, ProcessRunner, SidecarRunner};
pub use devices::{Device, DeviceState, Transport, parse_devices};
pub use manager::{ConnectionState, DeviceManager, DeviceStatus};
pub use version::{AdbVersion, parse_adb_version};

/// The adb calls the [`DeviceManager`] needs. [`Adb`] implements it; tests use a fake.
pub trait AdbApi: Send + Sync + 'static {
    /// Starts the adb server if it isn't running.
    fn start_server(&self) -> impl Future<Output = Result<(), AdbError>> + Send;
    /// Lists connected phones (`adb devices -l`).
    fn devices(&self) -> impl Future<Output = Result<Vec<Device>, AdbError>> + Send;
}

/// Errors from running or parsing adb.
#[derive(Debug, thiserror::Error)]
pub enum AdbError {
    #[error("could not start the bundled adb: {0}")]
    Spawn(String),
    #[error("adb did not finish within {} s", .0.as_secs())]
    Timeout(Duration),
    #[error("adb exited with code {code:?}: {stderr}")]
    Failed { code: Option<i32>, stderr: String },
    #[error("unexpected adb output: {0}")]
    Parse(String),
    #[error("that phone ({0}) is no longer connected")]
    DeviceNotFound(String),
    #[error("ShotHop is shutting down")]
    Stopped,
}

/// Commands return errors to the UI as plain strings.
impl serde::Serialize for AdbError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_serialize_as_messages() {
        let json = serde_json::to_string(&AdbError::Timeout(Duration::from_secs(15))).unwrap();
        assert_eq!(json, "\"adb did not finish within 15 s\"");
    }
}
