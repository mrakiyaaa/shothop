//! A simulated phone and clipboard, for tests, the soak test and
//! `shothop-dev simulate`. Not used by the app.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use image::{Rgba, RgbaImage};

use super::clipboard::ClipboardSink;
use super::{FileInfo, Listing, ScreenshotSource, SourceError, parent};

#[derive(Debug, Clone)]
struct SimFile {
    bytes: Arc<Vec<u8>>,
    mtime: i64,
    /// Size checks left during which the file still looks like it's being written.
    growing: u32,
    /// Size checks so far, for the growing size.
    checks: u32,
}

#[derive(Debug, Default)]
struct SimState {
    files: BTreeMap<String, SimFile>,
    disconnected: bool,
    clock: i64,
    fail_lists: u32,
    fail_pulls: u32,
    list_calls: u32,
    stat_calls: u32,
    pull_calls: u32,
    call_delay: Duration,
    /// Simulated transfer speed in bytes per second (0 = instant).
    pull_speed: u64,
    /// The hardware serial the phone reports, if any.
    phone_id: Option<String>,
}

/// A fake phone whose files the test controls. Cheap to clone; clones share
/// the same phone.
#[derive(Debug, Clone, Default)]
pub struct SimulatedSource {
    state: Arc<Mutex<SimState>>,
}

impl SimulatedSource {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, SimState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sets the hardware serial the phone reports in listings.
    pub fn set_phone_id(&self, id: Option<&str>) {
        self.lock().phone_id = id.map(str::to_owned);
    }

    /// Makes every call take `delay` (like an adb round trip) and pulls move
    /// `bytes_per_sec` (0 = instant).
    pub fn set_timing(&self, delay: Duration, bytes_per_sec: u64) {
        let mut s = self.lock();
        s.call_delay = delay;
        s.pull_speed = bytes_per_sec;
    }

    /// Adds a finished file. Each new file is one second newer than the last.
    pub fn add(&self, path: &str, bytes: Vec<u8>) {
        self.add_growing(path, bytes, 0);
    }

    /// Adds a file that looks like it's still being written for the next
    /// `checks` size checks.
    pub fn add_growing(&self, path: &str, bytes: Vec<u8>, checks: u32) {
        let mut s = self.lock();
        s.clock += 1;
        let mtime = 1_765_000_000 + s.clock;
        s.files.insert(
            path.to_owned(),
            SimFile {
                bytes: Arc::new(bytes),
                mtime,
                growing: checks,
                checks: 0,
            },
        );
    }

    /// Adds a file with an explicit modification time.
    pub fn add_with_mtime(&self, path: &str, bytes: Vec<u8>, mtime: i64) {
        self.lock().files.insert(
            path.to_owned(),
            SimFile {
                bytes: Arc::new(bytes),
                mtime,
                growing: 0,
                checks: 0,
            },
        );
    }

    pub fn remove(&self, path: &str) {
        self.lock().files.remove(path);
    }

    /// While disconnected every call fails, like `adb` with an unplugged phone.
    pub fn set_connected(&self, connected: bool) {
        self.lock().disconnected = !connected;
    }

    /// Makes the next `n` list calls fail.
    pub fn fail_next_lists(&self, n: u32) {
        self.lock().fail_lists = n;
    }

    /// Makes the next `n` pulls fail.
    pub fn fail_next_pulls(&self, n: u32) {
        self.lock().fail_pulls = n;
    }

    /// (list, stat, pull) calls so far.
    pub fn calls(&self) -> (u32, u32, u32) {
        let s = self.lock();
        (s.list_calls, s.stat_calls, s.pull_calls)
    }

    async fn delay(&self, extra: Duration) {
        let delay = self.lock().call_delay + extra;
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
    }
}

fn disconnected() -> SourceError {
    SourceError::Failed("error: device not found".into())
}

impl ScreenshotSource for SimulatedSource {
    async fn list(&self, _device: &str, folders: &[String]) -> Result<Listing, SourceError> {
        self.delay(Duration::ZERO).await;
        let mut s = self.lock();
        s.list_calls += 1;
        if s.disconnected {
            return Err(disconnected());
        }
        if s.fail_lists > 0 {
            s.fail_lists -= 1;
            return Err(SourceError::Failed("the phone's answer was cut off".into()));
        }
        let paths: Vec<String> = s
            .files
            .keys()
            .filter(|path| folders.iter().any(|f| f == parent(path)))
            .cloned()
            .collect();
        // A folder exists while it holds a file.
        let present = folders
            .iter()
            .filter(|f| paths.iter().any(|p| parent(p) == f.as_str()))
            .cloned()
            .collect();
        Ok(Listing {
            phone_id: s.phone_id.clone(),
            paths,
            folders: present,
        })
    }

    async fn stat(&self, _device: &str, paths: &[String]) -> Result<Vec<FileInfo>, SourceError> {
        self.delay(Duration::ZERO).await;
        let mut s = self.lock();
        s.stat_calls += 1;
        if s.disconnected {
            return Err(disconnected());
        }
        let mut out = Vec::new();
        for path in paths {
            if let Some(file) = s.files.get_mut(path) {
                let full = file.bytes.len() as u64;
                let size = if file.growing > 0 {
                    file.growing -= 1;
                    file.checks += 1;
                    // Grows with every check, never reaching the full size.
                    full * u64::from(file.checks) / u64::from(file.checks + file.growing + 1)
                } else {
                    full
                };
                out.push(FileInfo {
                    path: path.clone(),
                    size,
                    mtime: file.mtime,
                });
            }
        }
        Ok(out)
    }

    async fn pull(&self, _device: &str, path: &str, dest: &Path) -> Result<(), SourceError> {
        let (bytes, transfer) = {
            let mut s = self.lock();
            s.pull_calls += 1;
            if s.disconnected {
                return Err(disconnected());
            }
            if s.fail_pulls > 0 {
                s.fail_pulls -= 1;
                return Err(SourceError::Failed("adb: error: protocol fault".into()));
            }
            let file = s.files.get(path).ok_or_else(|| {
                SourceError::Failed(format!("adb: error: failed to stat remote object '{path}'"))
            })?;
            let transfer = if s.pull_speed == 0 {
                Duration::ZERO
            } else {
                Duration::from_secs_f64(file.bytes.len() as f64 / s.pull_speed as f64)
            };
            (file.bytes.clone(), transfer)
        };
        self.delay(transfer).await;
        std::fs::write(dest, bytes.as_slice()).map_err(|e| SourceError::Failed(e.to_string()))
    }
}

/// One image the [`MemoryClipboard`] received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardImage {
    pub width: u32,
    pub height: u32,
    /// The top-left pixel, which [`tagged_png`] uses to tell images apart.
    pub first_pixel: [u8; 4],
}

/// A clipboard that remembers every image instead of touching Windows.
#[derive(Debug, Clone, Default)]
pub struct MemoryClipboard {
    images: Arc<Mutex<Vec<ClipboardImage>>>,
    failures: Arc<Mutex<u32>>,
}

impl MemoryClipboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every image set so far, in order.
    pub fn images(&self) -> Vec<ClipboardImage> {
        self.images
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Makes the next `n` calls fail, like a clipboard another app holds open.
    pub fn fail_next(&self, n: u32) {
        *self.failures.lock().unwrap_or_else(|e| e.into_inner()) = n;
    }
}

impl ClipboardSink for MemoryClipboard {
    fn set_image(&self, image: &RgbaImage) -> Result<(), String> {
        {
            let mut failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
            if *failures > 0 {
                *failures -= 1;
                return Err("the clipboard is in use by another app".into());
            }
        }
        let first_pixel = image.get_pixel_checked(0, 0).map_or([0; 4], |p| p.0);
        self.images
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(ClipboardImage {
                width: image.width(),
                height: image.height(),
                first_pixel,
            });
        Ok(())
    }
}

/// The top-left pixel [`tagged_png`] writes for `tag`.
pub fn tag_pixel(tag: u32) -> [u8; 4] {
    let [_, a, b, c] = tag.to_be_bytes();
    [a, b, c, 255]
}

/// A PNG whose top-left pixel encodes `tag`, so the clipboard can tell which
/// screenshot it got. The rest looks roughly like a screen (bands of colour),
/// so encoding and decoding cost about what a real screenshot does.
pub fn tagged_png(width: u32, height: u32, tag: u32) -> Vec<u8> {
    let mut image = RgbaImage::from_fn(width, height, |x, y| {
        let band = (y / 64) as u8;
        Rgba([
            band.wrapping_mul(37),
            (x / 8) as u8,
            band.wrapping_add(tag as u8),
            255,
        ])
    });
    if width > 0 && height > 0 {
        image.put_pixel(0, 0, Rgba(tag_pixel(tag)));
    }
    let mut bytes = Vec::new();
    // Encoding an in-memory RGBA image as PNG can't fail.
    let _ = image.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lists_only_the_requested_folders() {
        let src = SimulatedSource::new();
        src.add("/a/1.png", vec![1]);
        src.add("/b/2.png", vec![2]);
        src.add("/a/sub/3.png", vec![3]);
        let listed = src.list("S", &["/a".to_owned()]).await.unwrap();
        assert_eq!(listed.paths, ["/a/1.png"]);
        assert_eq!(listed.phone_id, None);
        src.set_phone_id(Some("SIM123"));
        let listed = src.list("S", &["/a".to_owned()]).await.unwrap();
        assert_eq!(listed.phone_id.as_deref(), Some("SIM123"));
    }

    #[tokio::test]
    async fn growing_file_reaches_full_size_after_its_checks() {
        let src = SimulatedSource::new();
        src.add_growing("/a/1.png", vec![0; 100], 2);
        let p = ["/a/1.png".to_owned()];
        let sizes: Vec<u64> = stat_sizes(&src, &p, 4).await;
        assert!(sizes[0] < sizes[1] && sizes[1] < 100, "{sizes:?}");
        assert_eq!(sizes[2..], [100, 100]);
    }

    async fn stat_sizes(src: &SimulatedSource, p: &[String], n: usize) -> Vec<u64> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.push(src.stat("S", p).await.unwrap()[0].size);
        }
        out
    }

    #[tokio::test]
    async fn disconnected_phone_fails_every_call() {
        let src = SimulatedSource::new();
        src.add("/a/1.png", vec![1]);
        src.set_connected(false);
        assert!(src.list("S", &["/a".to_owned()]).await.is_err());
        assert!(src.stat("S", &["/a/1.png".to_owned()]).await.is_err());
        let dir = tempfile::tempdir().unwrap();
        assert!(
            src.pull("S", "/a/1.png", &dir.path().join("x"))
                .await
                .is_err()
        );
    }

    #[test]
    fn tagged_png_round_trips_its_tag() {
        let png = tagged_png(4, 3, 70_000);
        let image = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (4, 3));
        assert_eq!(image.get_pixel(0, 0).0, tag_pixel(70_000));
    }
}
