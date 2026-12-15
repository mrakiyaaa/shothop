//! The screenshot pipeline: watch the phone's screenshot folders, pull each
//! new screenshot, put it on the Windows clipboard and keep a local copy.
//!
//! The phone side sits behind [`ScreenshotSource`]. Android phones are
//! watched through adb ([`AdbSource`]); an iPhone pushes each screenshot
//! ([`crate::iphone::IphoneSource`], through [`Pipeline::deliver`]).

pub mod adb_source;
pub mod clipboard;
pub mod decode;
pub mod listing;
pub mod pipeline;
pub mod resize;
pub mod save;
pub mod sim;

use std::future::Future;
use std::path::Path;

pub use adb_source::AdbSource;
pub use clipboard::{ClipboardSink, SystemClipboard};
pub use pipeline::{
    COPIED_EVENT, DeliverError, ERROR_EVENT, HISTORY_LIMIT, Pipeline, PipelineConfig,
    PipelineErrorEvent, PipelineEvent, PipelineStatus, STATUS_EVENT, ScreenshotCopied,
    WATCH_INTERVAL,
};

/// Folders Android phones save screenshots in: Pixel, Samsung and most
/// others use `Pictures/Screenshots`; Huawei, Xiaomi and some older phones
/// use `DCIM/Screenshots`; a few use `/sdcard/Screenshots`.
pub const DEFAULT_FOLDERS: [&str; 3] = [
    "/sdcard/Pictures/Screenshots",
    "/sdcard/DCIM/Screenshots",
    "/sdcard/Screenshots",
];

/// Size and modification time of a file on the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    /// Full path on the phone, for example `/sdcard/Pictures/Screenshots/Screenshot_1.png`.
    pub path: String,
    pub size: u64,
    /// Seconds since the Unix epoch.
    pub mtime: i64,
}

/// What one look at the phone's folders found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The phone's own identity (its hardware serial), when it reports a
    /// usable one. The same whether the phone is on USB or Wi-Fi.
    pub phone_id: Option<String>,
    /// Full paths of the files in the watched folders.
    pub paths: Vec<String>,
    /// The watched folders that exist (listed completely), so files that
    /// were deleted from them can be forgotten. A missing folder isn't here:
    /// its files may be back once it's there again (storage not ready yet).
    pub folders: Vec<String>,
}

/// Errors from the phone side.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    /// The phone couldn't be reached or the command failed.
    #[error("{0}")]
    Failed(String),
    /// The phone answered, but not in the expected form.
    #[error("unexpected answer from the phone: {0}")]
    Parse(String),
}

impl From<crate::adb::AdbError> for SourceError {
    fn from(e: crate::adb::AdbError) -> Self {
        SourceError::Failed(e.to_string())
    }
}

/// Where screenshots come from. All methods take the phone's id (the adb
/// serial for Android).
pub trait ScreenshotSource: Send + Sync + 'static {
    /// The phone's identity and the full paths of the files in `folders`, in
    /// one round trip. A missing folder counts as empty; a failed call is an
    /// error, never an empty list.
    fn list(
        &self,
        device: &str,
        folders: &[String],
    ) -> impl Future<Output = Result<Listing, SourceError>> + Send;

    /// Size and modification time of each path, in one round trip. Files that
    /// no longer exist are left out.
    fn stat(
        &self,
        device: &str,
        paths: &[String],
    ) -> impl Future<Output = Result<Vec<FileInfo>, SourceError>> + Send;

    /// Copies the file at `path` on the phone to `dest` on this PC.
    fn pull(
        &self,
        device: &str,
        path: &str,
        dest: &Path,
    ) -> impl Future<Output = Result<(), SourceError>> + Send;
}

/// Image file types the pipeline copies. Other files in the folders (videos
/// from screen recorders, `.nomedia`, folders) are ignored.
pub fn is_image_path(path: &str) -> bool {
    let name = file_name(path);
    if name.starts_with('.') {
        // Hidden files, including Android's `.pending-...` files still being written.
        return false;
    }
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

/// The part of a phone path after the last `/`.
pub fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// The folder part of a phone path (everything before the last `/`).
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_paths() {
        assert!(is_image_path(
            "/sdcard/Pictures/Screenshots/Screenshot_1.png"
        ));
        assert!(is_image_path("/sdcard/DCIM/Screenshots/Screenshot_2.JPG"));
        assert!(is_image_path("/sdcard/Screenshots/a b.jpeg"));
        assert!(is_image_path("/sdcard/Screenshots/x.webp"));
        assert!(!is_image_path(
            "/sdcard/Screenshots/.pending-1700000000-x.png"
        ));
        assert!(!is_image_path("/sdcard/Screenshots/.nomedia"));
        assert!(!is_image_path("/sdcard/Screenshots/record.mp4"));
        assert!(!is_image_path("/sdcard/Screenshots/folder"));
    }

    #[test]
    fn path_parts() {
        assert_eq!(file_name("/sdcard/Screenshots/a.png"), "a.png");
        assert_eq!(parent("/sdcard/Screenshots/a.png"), "/sdcard/Screenshots");
        assert_eq!(file_name("a.png"), "a.png");
        assert_eq!(parent("a.png"), "");
    }
}
