//! [`IphoneSource`]: screenshots an iPhone pushed, waiting in memory for the
//! pipeline to pull them.
//!
//! Android screenshots are found by watching folders; an iPhone sends each
//! one. The receiver puts the image in this inbox under a made-up phone
//! path, then asks the pipeline to [`deliver`](crate::screenshot::Pipeline::deliver)
//! it: the pipeline reads it through the same [`ScreenshotSource`] calls it
//! uses for Android (`stat`, then `pull`), so clipboard, saved copy,
//! history and notification work the same way.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::screenshot::{FileInfo, Listing, ScreenshotSource, SourceError, parent};

use super::request::ImageKind;

/// The device id iPhone screenshots are delivered under.
pub const IPHONE_DEVICE: &str = "iphone";
/// The made-up folder inbox paths live in.
pub const INBOX_FOLDER: &str = "/iphone/inbox";

#[derive(Debug, Clone)]
struct Entry {
    bytes: Arc<Vec<u8>>,
    mtime: i64,
}

/// Received screenshots waiting to be copied. Clones share the inbox.
#[derive(Debug, Clone, Default)]
pub struct IphoneSource {
    inbox: Arc<Mutex<BTreeMap<String, Entry>>>,
    next: Arc<AtomicU64>,
}

impl IphoneSource {
    pub fn new() -> Self {
        Self::default()
    }

    fn inbox(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Entry>> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts a received image in the inbox and returns its path. The file
    /// name follows the phone's local time like Android's
    /// (`iPhone_20261214-101010.png`); the folder keeps paths unique.
    pub fn receive(&self, bytes: Vec<u8>, kind: ImageKind) -> String {
        let n = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let path = format!(
            "{INBOX_FOLDER}/{n}/iPhone_{}.{}",
            local_timestamp(),
            kind.extension()
        );
        let mtime = time::OffsetDateTime::now_utc().unix_timestamp();
        self.inbox().insert(
            path.clone(),
            Entry {
                bytes: Arc::new(bytes),
                mtime,
            },
        );
        path
    }

    /// Drops an image the pipeline didn't take (paused, failed).
    pub fn discard(&self, path: &str) {
        self.inbox().remove(path);
    }

    /// How many images are waiting.
    pub fn len(&self) -> usize {
        self.inbox().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Now, in this PC's local time, as `YYYYMMDD-HHMMSS`.
fn local_timestamp() -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

impl ScreenshotSource for IphoneSource {
    async fn list(&self, _device: &str, folders: &[String]) -> Result<Listing, SourceError> {
        let paths: Vec<String> = self
            .inbox()
            .keys()
            .filter(|p| folders.iter().any(|f| parent(p).starts_with(f.as_str())))
            .cloned()
            .collect();
        Ok(Listing {
            phone_id: None,
            paths,
            folders: folders.to_vec(),
        })
    }

    async fn stat(&self, _device: &str, paths: &[String]) -> Result<Vec<FileInfo>, SourceError> {
        let inbox = self.inbox();
        Ok(paths
            .iter()
            .filter_map(|p| {
                inbox.get(p).map(|e| FileInfo {
                    path: p.clone(),
                    size: e.bytes.len() as u64,
                    mtime: e.mtime,
                })
            })
            .collect())
    }

    /// Writes the image to `dest` and takes it out of the inbox: each
    /// received screenshot is copied once.
    async fn pull(&self, _device: &str, path: &str, dest: &Path) -> Result<(), SourceError> {
        let entry = self
            .inbox()
            .remove(path)
            .ok_or_else(|| SourceError::Failed("the screenshot is no longer waiting".into()))?;
        let dest = dest.to_path_buf();
        tokio::task::spawn_blocking(move || std::fs::write(dest, entry.bytes.as_slice()))
            .await
            .map_err(|_| SourceError::Failed("saving the screenshot stopped".into()))?
            .map_err(|e| SourceError::Failed(format!("couldn't save the screenshot: {}", e.kind())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn received_images_are_listed_statted_and_pulled_once() {
        let source = IphoneSource::new();
        let a = source.receive(b"\x89PNGaaaa".to_vec(), ImageKind::Png);
        let b = source.receive(b"\xff\xd8\xffbb".to_vec(), ImageKind::Jpeg);
        assert_ne!(a, b);
        assert!(a.starts_with("/iphone/inbox/1/iPhone_") && a.ends_with(".png"));
        assert!(b.ends_with(".jpg"));
        assert_eq!(source.len(), 2);

        let listing = source
            .list(IPHONE_DEVICE, &[INBOX_FOLDER.to_owned()])
            .await
            .unwrap();
        assert_eq!(listing.paths, [a.clone(), b.clone()]);
        let info = source
            .stat(IPHONE_DEVICE, std::slice::from_ref(&a))
            .await
            .unwrap();
        assert_eq!(info[0].size, 8);

        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("a.png");
        source.pull(IPHONE_DEVICE, &a, &dest).await.unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"\x89PNGaaaa");
        assert_eq!(source.len(), 1);
        // Pulled once only.
        assert!(source.pull(IPHONE_DEVICE, &a, &dest).await.is_err());
        assert!(source.stat(IPHONE_DEVICE, &[a]).await.unwrap().is_empty());

        source.discard(&b);
        assert!(source.is_empty());
    }

    #[test]
    fn timestamps_look_like_android_names() {
        let t = local_timestamp();
        assert_eq!(t.len(), 15);
        assert_eq!(&t[8..9], "-");
        assert!(t.chars().filter(|c| *c != '-').all(|c| c.is_ascii_digit()));
    }
}
