//! Wi-Fi: pair by QR code or pairing code (Android 11+), set up with the
//! cable once (Android 10 and older), remember phones, reconnect after a
//! drop, and switch between USB and Wi-Fi.
//!
//! Every adb call goes through [`WifiAdb`], which [`Adb`] implements; tests
//! use a fake phone network.

pub mod app;
pub mod flows;
pub mod manager;
pub mod parse;
pub mod qr;
pub mod saved;

use std::future::Future;
use std::time::Duration;

use crate::adb::{Adb, AdbError, Device};
pub use flows::{Connected, Timing};
pub use manager::{
    CodePairOutcome, DeviceView, PairingState, PairingStatus, QrPairing, Reconnecting,
    WIFI_STATUS_EVENT, WifiManager, WifiStatus,
};
pub use parse::{MdnsService, PairOutput};
pub use saved::{ConnectionMode, MemoryStore, PairMethod, SavedPhone, SettingsStore, WifiSettings};

/// Time allowed for `adb connect`. Shorter than the default, so a phone
/// that's gone doesn't hold up the 4 s reconnect rhythm for long.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Errors from the Wi-Fi flows, worded for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WifiError {
    /// adb itself failed.
    #[error("{0}")]
    Adb(String),
    /// Nobody scanned the QR code in time.
    #[error(
        "No phone scanned the QR code within 2 minutes. Check that your phone is on the same Wi-Fi as this PC, then try again."
    )]
    QrTimeout,
    /// The phone rejected the code or password.
    #[error("Your phone didn't accept the pairing code. Check the 6 digits and try again.")]
    WrongCode,
    /// Paired, but the phone's connection port couldn't be found.
    #[error(
        "Paired, but ShotHop couldn't find your phone's connection port. Type the IP address and port shown at the top of Wireless debugging."
    )]
    NoConnectService,
    /// The user cancelled.
    #[error("Pairing was cancelled.")]
    Cancelled,
    /// Anything else, already in plain English.
    #[error("{0}")]
    Message(String),
}

impl WifiError {
    /// A short name for logs. Logs never get the message itself, which can
    /// hold a phone's serial or address.
    pub fn kind(&self) -> &'static str {
        match self {
            WifiError::Adb(_) => "adb failed",
            WifiError::QrTimeout => "QR code not scanned in time",
            WifiError::WrongCode => "wrong pairing code",
            WifiError::NoConnectService => "connection port not found",
            WifiError::Cancelled => "cancelled",
            WifiError::Message(_) => "connection failed",
        }
    }
}

impl From<AdbError> for WifiError {
    fn from(e: AdbError) -> Self {
        WifiError::Adb(e.to_string())
    }
}

impl serde::Serialize for WifiError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// The adb calls the Wi-Fi flows need.
pub trait WifiAdb: Send + Sync + 'static {
    /// `adb mdns services`.
    fn mdns_services(&self) -> impl Future<Output = Result<Vec<MdnsService>, WifiError>> + Send;
    /// `adb pair <address> <code>`.
    fn pair(
        &self,
        address: &str,
        code: &str,
    ) -> impl Future<Output = Result<PairOutput, WifiError>> + Send;
    /// `adb connect <address>`; fails with adb's message.
    fn connect(&self, address: &str) -> impl Future<Output = Result<(), WifiError>> + Send;
    /// `adb disconnect <serial>`, or every Wi-Fi phone when `None`.
    fn disconnect(
        &self,
        serial: Option<&str>,
    ) -> impl Future<Output = Result<(), WifiError>> + Send;
    /// `adb -s <serial> tcpip <port>`.
    fn tcpip(&self, serial: &str, port: u16) -> impl Future<Output = Result<(), WifiError>> + Send;
    /// `adb -s <serial> usb`: back to USB-only mode.
    fn usb(&self, serial: &str) -> impl Future<Output = Result<(), WifiError>> + Send;
    /// `adb -s <serial> shell <script>`, returning stdout.
    fn shell(
        &self,
        serial: &str,
        script: &str,
    ) -> impl Future<Output = Result<String, WifiError>> + Send;
    /// `adb devices -l`.
    fn devices(&self) -> impl Future<Output = Result<Vec<Device>, WifiError>> + Send;
}

/// adb's text output, stdout then stderr.
fn combined(out: &crate::adb::sidecar::AdbOutput) -> String {
    format!("{}\n{}", out.stdout, out.stderr)
}

impl WifiAdb for Adb {
    async fn mdns_services(&self) -> Result<Vec<MdnsService>, WifiError> {
        let out = self.run_ok(&["mdns", "services"]).await?;
        parse::parse_mdns_services(&out).map_err(WifiError::Adb)
    }

    async fn pair(&self, address: &str, code: &str) -> Result<PairOutput, WifiError> {
        let out = self.run(&["pair", address, code]).await?;
        Ok(parse::parse_pair(&combined(&out)))
    }

    async fn connect(&self, address: &str) -> Result<(), WifiError> {
        let out = self
            .clone()
            .with_timeout(CONNECT_TIMEOUT)
            .run(&["connect", address])
            .await?;
        parse::parse_connect(&combined(&out)).map_err(WifiError::Message)
    }

    async fn disconnect(&self, serial: Option<&str>) -> Result<(), WifiError> {
        match serial {
            Some(serial) => self.run_ok(&["disconnect", serial]).await?,
            None => self.run_ok(&["disconnect"]).await?,
        };
        Ok(())
    }

    async fn tcpip(&self, serial: &str, port: u16) -> Result<(), WifiError> {
        let port = port.to_string();
        let out = self.run(&["-s", serial, "tcpip", &port]).await?;
        let text = combined(&out);
        if out.code == Some(0) && !text.contains("error") {
            Ok(())
        } else {
            Err(WifiError::Message(format!(
                "Your phone wouldn't switch to Wi-Fi mode ({}).",
                text.trim()
            )))
        }
    }

    async fn usb(&self, serial: &str) -> Result<(), WifiError> {
        self.run_ok(&["-s", serial, "usb"]).await?;
        Ok(())
    }

    async fn shell(&self, serial: &str, script: &str) -> Result<String, WifiError> {
        Ok(self.run_ok(&["-s", serial, "shell", script]).await?)
    }

    async fn devices(&self) -> Result<Vec<Device>, WifiError> {
        Ok(Adb::devices(self).await?)
    }
}

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_serialize_as_messages_and_log_without_details() {
        let e = WifiError::Message("Couldn't connect to 192.168.1.20:5555 (R5CT1)".into());
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            "Couldn't connect to 192.168.1.20:5555 (R5CT1)"
        );
        for e in [
            e,
            WifiError::Adb("error: device 'R5CT1' not found".into()),
            WifiError::WrongCode,
            WifiError::QrTimeout,
            WifiError::NoConnectService,
            WifiError::Cancelled,
        ] {
            assert!(!e.kind().contains("R5CT1") && !e.kind().contains("192.168"));
        }
    }
}
