//! Receiving screenshots from an iPhone (FR-24, FR-25).
//!
//! An Apple Shortcut on the iPhone sends each screenshot over the local
//! Wi-Fi to a small HTTP server here, off by default. The server checks the
//! pairing token, the sender's address, the size and the type, then hands
//! the image to the same pipeline Android screenshots go through
//! ([`IphoneSource`] implements [`ScreenshotSource`](crate::screenshot::ScreenshotSource)).
//! The phone learns where to send and the token from QR 2 on the pairing
//! screen (see `docs/iphone-shortcut.md`).

pub mod manager;
pub mod net;
pub mod request;
pub mod server;
pub mod source;
pub mod token;

pub use manager::{
    DEFAULT_PORT, IPHONE_STATUS_EVENT, IPHONE_STORE_FILE, IPHONE_STORE_KEY, IphonePairing,
    IphoneReceiver, IphoneState, IphoneStatus, LastReceived, PipelineDelivery, pairing_payload,
    valid_port,
};
pub use request::ImageKind;
pub use server::{Deliver, PingInfo};
pub use source::IphoneSource;
