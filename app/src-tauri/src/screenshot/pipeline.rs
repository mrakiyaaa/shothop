//! The pipeline: watch the active phone, and copy each new screenshot to the
//! clipboard (and a local folder), oldest first.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use super::clipboard::ClipboardSink;
use super::decode::decode_file;
use super::listing::{normalize_folder, valid_phone_id};
use super::resize::{scale_image, thumbnail_data_url, valid_scale, write_thumbnail};
use super::save::{TEMP_PREFIX, remove_stale_temp_dirs, sanitize_file_name, save_copy};
use super::{
    DEFAULT_FOLDERS, FileInfo, ScreenshotSource, SourceError, file_name, is_image_path, parent,
};
use crate::adb::{Device, DeviceState};

/// How often the phone's folders are checked.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// Tauri event sent for every screenshot put on the clipboard.
pub const COPIED_EVENT: &str = "screenshot-copied";
/// Tauri event sent when something goes wrong.
pub const ERROR_EVENT: &str = "pipeline-error";
/// Tauri event sent when the [`PipelineStatus`] changes.
pub const STATUS_EVENT: &str = "pipeline-status";

/// Failed tries before ShotHop gives up on a screenshot it pulled but
/// couldn't decode, put on the clipboard or handle otherwise on this PC.
pub const MAX_ATTEMPTS: u32 = 3;
/// Failed pulls before ShotHop gives up on a screenshot. Higher than
/// [`MAX_ATTEMPTS`] because a pull also fails when the cable is loose; the
/// limit stops one unreadable file from blocking newer ones for ever.
pub const MAX_PULL_ATTEMPTS: u32 = 10;
/// Failed tries to put a screenshot on the clipboard before ShotHop gives
/// up on it. Another app (a clipboard manager, a remote desktop) can hold
/// the clipboard for seconds; with a try every second this waits about 10 s.
pub const MAX_CLIPBOARD_ATTEMPTS: u32 = 10;

/// Settings the pipeline reads on every tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineConfig {
    /// Folders the user added, watched as well as [`DEFAULT_FOLDERS`].
    pub custom_folders: Vec<String>,
    /// Where local copies go; `None` turns saving off.
    pub save_dir: Option<PathBuf>,
    /// Time between the two size checks that decide a file is fully written.
    pub stable_interval: Duration,
    /// Size checks before a still-growing file is left for the next tick.
    pub stable_rounds: u32,
    /// Where temporary folders go; `None` means the system temp folder.
    pub temp_root: Option<PathBuf>,
    /// Size of the image put on the clipboard, in percent of the original
    /// (100, 75 or 50). Saved copies always keep the original.
    pub scale_percent: u8,
    /// Where this session's recent screenshots are kept, so they can be
    /// copied again; `None` keeps no history. Emptied when the pipeline
    /// starts and stops.
    pub history_dir: Option<PathBuf>,
}

impl PipelineConfig {
    /// Defaults: the built-in folders, 300 ms between size checks.
    pub fn new(save_dir: Option<PathBuf>) -> Self {
        Self {
            custom_folders: Vec::new(),
            save_dir,
            stable_interval: Duration::from_millis(300),
            stable_rounds: 10,
            temp_root: None,
            scale_percent: 100,
            history_dir: None,
        }
    }

    /// Every folder to watch: the built-in ones, then the user's, without duplicates.
    pub fn folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = Vec::new();
        for folder in DEFAULT_FOLDERS
            .iter()
            .copied()
            .chain(self.custom_folders.iter().map(String::as_str))
        {
            if let Ok(folder) = normalize_folder(folder)
                && !folders.contains(&folder)
            {
                folders.push(folder);
            }
        }
        folders
    }
}

/// Payload of the `screenshot-copied` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotCopied {
    /// Identifies the screenshot in this session's history.
    pub id: u64,
    /// File name on the phone, for example `Screenshot_20261212-101010.png`.
    pub file: String,
    /// The saved copy on this PC, if saving is on and worked.
    pub local_path: Option<String>,
    /// When it reached the clipboard, in milliseconds since the Unix epoch.
    pub time: u64,
    /// The phone's name, for example `SM S918B`.
    pub device: String,
    /// The phone's adb serial.
    pub serial: String,
    /// Size of the image put on the clipboard (after shrinking, if on).
    pub width: u32,
    pub height: u32,
    /// Time from spotting the file to the clipboard being ready.
    pub latency_ms: u64,
    /// A small JPEG preview as a `data:` URL, when one could be made.
    pub thumbnail: Option<String>,
}

/// How many recent screenshots the window shows and can copy again.
pub const HISTORY_LIMIT: usize = 20;

/// A recent screenshot and its files in the history folder.
#[derive(Debug, Clone)]
struct HistoryItem {
    copied: ScreenshotCopied,
    /// The original image, kept for this session.
    file: Option<PathBuf>,
    /// A small preview for notifications.
    preview: Option<PathBuf>,
}

/// Payload of the `pipeline-error` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineErrorEvent {
    /// What went wrong, in plain English.
    pub message: String,
    /// The screenshot it concerns, if any.
    pub file: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub time: u64,
}

/// Payload of the `pipeline-status` event and the `get_pipeline_status` command.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineStatus {
    pub paused: bool,
    pub last_copied: Option<ScreenshotCopied>,
    /// The current problem, cleared once things work again.
    pub last_error: Option<String>,
}

/// Everything the pipeline reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineEvent {
    /// The first look at a phone's folders is done; only newer files will be copied.
    Watching {
        serial: String,
        existing: usize,
    },
    Copied(ScreenshotCopied),
    Error(PipelineErrorEvent),
    Status(PipelineStatus),
}

/// Why [`Pipeline::deliver`] didn't copy a pushed screenshot.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeliverError {
    /// Copying is paused; the screenshot was dropped.
    #[error("ShotHop is paused. Resume copying from the tray or the window.")]
    Paused,
    /// ShotHop is quitting.
    #[error("ShotHop is closing.")]
    Stopped,
    /// Decoding, the clipboard or reading the file failed.
    #[error("{0}")]
    Failed(String),
}

/// What the pipeline knows about one phone. Kept while the phone is away, so
/// screenshots taken while it was disconnected are copied when it's back.
#[derive(Debug, Default)]
struct Baseline {
    /// Folders whose existing files have been recorded.
    folders: HashSet<String>,
    /// Files already copied, skipped, or there before watching began.
    seen: HashSet<String>,
    /// Failed tries per file.
    attempts: HashMap<String, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ErrorKind {
    /// Checking the folders failed; cleared by the next successful check.
    Listing,
    /// Copying one screenshot failed; cleared by the next copied screenshot.
    File,
}

struct State {
    baselines: HashMap<String, Baseline>,
    status: PipelineStatus,
    error_kind: Option<ErrorKind>,
    /// Failed folder checks in a row.
    listing_failures: u32,
    /// Recent screenshots, newest first, at most [`HISTORY_LIMIT`].
    history: VecDeque<HistoryItem>,
    next_id: u64,
}

/// Failed folder checks in a row before the problem is shown. An unplugged
/// phone fails one check before the device list catches up (it's polled
/// every 1.5 s), and that shouldn't flash an error.
pub const LISTING_FAILURES_BEFORE_ERROR: u32 = 2;

/// Where copying one screenshot failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Pulling it from the phone: the phone has probably gone away.
    Phone,
    /// Putting it on the clipboard: another app probably holds it.
    Clipboard,
    /// On this PC (temporary folder, decoding): this file is the problem.
    Local,
}

/// Why copying one screenshot failed.
struct CopyError {
    message: String,
    stage: Stage,
}

impl Stage {
    /// Failed tries before giving up on the file.
    fn attempt_limit(self) -> u32 {
        match self {
            Stage::Phone => MAX_PULL_ATTEMPTS,
            Stage::Clipboard => MAX_CLIPBOARD_ATTEMPTS,
            Stage::Local => MAX_ATTEMPTS,
        }
    }

    /// Whether the rest of this tick should wait. After a phone or
    /// clipboard failure the next files would fail too, or (clipboard)
    /// get there before this older one and leave the wrong screenshot on
    /// the clipboard.
    fn stops_the_tick(self) -> bool {
        self != Stage::Local
    }
}

type Listener = Box<dyn Fn(&PipelineEvent) + Send + Sync>;

/// Watches a phone and copies its new screenshots to the clipboard.
pub struct Pipeline<S, C> {
    source: S,
    clipboard: Arc<C>,
    config: Mutex<PipelineConfig>,
    state: Mutex<State>,
    paused: AtomicBool,
    stopped: AtomicBool,
    /// Serialises ticks.
    tick_lock: tokio::sync::Mutex<()>,
    listener: Listener,
}

impl<S: ScreenshotSource, C: ClipboardSink> Pipeline<S, C> {
    pub fn new(
        source: S,
        clipboard: C,
        config: PipelineConfig,
        listener: impl Fn(&PipelineEvent) + Send + Sync + 'static,
    ) -> Self {
        Self {
            source,
            clipboard: Arc::new(clipboard),
            config: Mutex::new(config),
            state: Mutex::new(State {
                baselines: HashMap::new(),
                status: PipelineStatus::default(),
                error_kind: None,
                listing_failures: 0,
                history: VecDeque::new(),
                next_id: 1,
            }),
            paused: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            tick_lock: tokio::sync::Mutex::new(()),
            listener: Box::new(listener),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Every update leaves the state consistent, so a poisoned lock is still usable.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The current settings.
    pub fn config(&self) -> PipelineConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Replaces the settings; used from the next tick.
    pub fn set_config(&self, config: PipelineConfig) {
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
    }

    /// Sets the user's extra folders after checking each is a full phone path.
    pub fn set_custom_folders(&self, folders: Vec<String>) -> Result<(), String> {
        let folders = folders
            .iter()
            .map(|f| normalize_folder(f))
            .collect::<Result<Vec<_>, _>>()?;
        let mut config = self.config();
        config.custom_folders = folders;
        self.set_config(config);
        Ok(())
    }

    pub fn status(&self) -> PipelineStatus {
        self.state().status.clone()
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    /// Pauses or resumes. While paused, new screenshots are recorded as seen
    /// and never copied.
    pub fn set_paused(&self, paused: bool) -> PipelineStatus {
        self.paused.store(paused, Ordering::SeqCst);
        log::info!(
            "screenshot copying {}",
            if paused { "paused" } else { "resumed" }
        );
        self.update_status(|s| s.paused = paused)
    }

    fn emit(&self, event: PipelineEvent) {
        (self.listener)(&event);
    }

    /// Applies `change` to the status and sends it if it changed.
    fn update_status(&self, change: impl FnOnce(&mut PipelineStatus)) -> PipelineStatus {
        let mut state = self.state();
        let before = state.status.clone();
        change(&mut state.status);
        let after = state.status.clone();
        drop(state);
        if after != before {
            self.emit(PipelineEvent::Status(after.clone()));
        }
        after
    }

    /// Records a problem and tells the UI. A listing error that's already
    /// showing isn't sent again every tick.
    fn report(&self, kind: ErrorKind, file: Option<&str>, message: String) {
        let mut state = self.state();
        if kind == ErrorKind::Listing && state.status.last_error.as_deref() == Some(&message) {
            return;
        }
        state.error_kind = Some(kind);
        drop(state);
        log::warn!("{message}");
        self.update_status(|s| s.last_error = Some(message.clone()));
        self.emit(PipelineEvent::Error(PipelineErrorEvent {
            message,
            file: file.map(str::to_owned),
            time: now_ms(),
        }));
    }

    /// Counts a failed check of the phone; shows it from the second in a row.
    fn listing_failed(&self, message: String) {
        let failures = {
            let mut state = self.state();
            state.listing_failures += 1;
            state.listing_failures
        };
        if failures >= LISTING_FAILURES_BEFORE_ERROR {
            self.report(ErrorKind::Listing, None, message);
        }
    }

    /// Clears the current problem if it's of `kind`.
    fn clear_error(&self, kind: ErrorKind) {
        let mut state = self.state();
        if kind == ErrorKind::Listing {
            state.listing_failures = 0;
        }
        if state.error_kind != Some(kind) {
            return;
        }
        state.error_kind = None;
        drop(state);
        self.update_status(|s| s.last_error = None);
    }

    fn mark_seen(&self, key: &str, path: &str) {
        let mut state = self.state();
        let base = state.baselines.entry(key.to_owned()).or_default();
        base.attempts.remove(path);
        base.seen.insert(path.to_owned());
    }

    /// Counts a failed try and returns the total so far.
    fn add_attempt(&self, key: &str, path: &str) -> u32 {
        let mut state = self.state();
        let base = state.baselines.entry(key.to_owned()).or_default();
        let count = base.attempts.entry(path.to_owned()).or_insert(0);
        *count += 1;
        *count
    }

    /// One look at the phone: copies the screenshots that appeared since the
    /// last look, oldest first, and returns them. Does nothing unless
    /// `device` is ready to use.
    pub async fn tick(&self, device: Option<&Device>) -> Vec<ScreenshotCopied> {
        let _tick = self.tick_lock.lock().await;
        if self.stopped.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let Some(device) = device.filter(|d| d.state == DeviceState::Device) else {
            // The status card explains a missing phone; an old listing error would only confuse.
            self.clear_error(ErrorKind::Listing);
            return Vec::new();
        };
        let serial = device.serial.as_str();
        let folders = self.config().folders();

        let listing = match self.source.list(serial, &folders).await {
            Ok(listing) => listing,
            Err(e) => {
                self.listing_failed(format!("Couldn't check the phone for new screenshots: {e}"));
                return Vec::new();
            }
        };
        let detected_at = Instant::now();
        self.clear_error(ErrorKind::Listing);

        // The baseline follows the phone, not its adb serial, which changes
        // between USB and Wi-Fi and when Wi-Fi reconnects on a new port.
        let key = baseline_key(serial, listing.phone_id.as_deref());
        let key = key.as_str();
        let (watching, new) = self.take_new(key, &folders, &listing.folders, listing.paths);
        if let Some(existing) = watching {
            log::info!("watching a phone's screenshot folders ({existing} files already there)");
            self.emit(PipelineEvent::Watching {
                serial: serial.to_owned(),
                existing,
            });
        }
        if new.is_empty() {
            return Vec::new();
        }

        let ready = match self.wait_until_stable(serial, new).await {
            Ok(ready) => ready,
            Err(e) => {
                self.listing_failed(format!("Couldn't check a new screenshot on the phone: {e}"));
                return Vec::new();
            }
        };

        let mut copied = Vec::new();
        for info in ready {
            if self.stopped.load(Ordering::SeqCst) {
                break;
            }
            if self.is_paused() {
                self.mark_seen(key, &info.path);
                continue;
            }
            let copy = self.copy_one(
                &self.source,
                serial,
                device.display_name(),
                &info,
                detected_at,
            );
            match copy.await {
                Ok((item, save_error)) => {
                    self.mark_seen(key, &info.path);
                    copied.push(self.record_copied(item, save_error));
                }
                Err(e) => {
                    let name = file_name(&info.path);
                    let attempts = self.add_attempt(key, &info.path);
                    let gave_up = attempts >= e.stage.attempt_limit();
                    let message = if gave_up {
                        self.mark_seen(key, &info.path);
                        format!("{} ShotHop gave up on {name}.", e.message)
                    } else {
                        e.message
                    };
                    self.report(ErrorKind::File, Some(name), message);
                    if e.stage.stops_the_tick() && !gave_up {
                        // The next tick tries this file again, then the newer ones.
                        break;
                    }
                }
            }
        }
        copied
    }

    /// Records the files of folders seen for the first time as existing,
    /// and returns the image files not seen before (plus, on a phone's first
    /// look, how many files were already there). While paused, new files
    /// are recorded as seen instead.
    ///
    /// Files deleted from a folder that's there (`present`) are forgotten,
    /// so the baseline never grows beyond what's on the phone however long
    /// ShotHop runs. Files of a folder that's missing are kept: it may only
    /// be unavailable for now (a phone that hasn't been unlocked since it
    /// started), and its old files mustn't look new when it's back.
    fn take_new(
        &self,
        key: &str,
        folders: &[String],
        present: &[String],
        paths: Vec<String>,
    ) -> (Option<usize>, Vec<String>) {
        let paused = self.is_paused();
        let mut state = self.state();
        let base = state.baselines.entry(key.to_owned()).or_default();
        let first_look = base.folders.is_empty();
        let present: HashSet<&str> = present.iter().map(String::as_str).collect();
        if !present.is_empty() {
            let listed: HashSet<&str> = paths.iter().map(String::as_str).collect();
            let gone = |p: &String| present.contains(parent(p)) && !listed.contains(p.as_str());
            let before = base.seen.len();
            base.seen.retain(|p| !gone(p));
            base.attempts.retain(|p, _| !gone(p));
            // Rebuild the set after a removal, so its size follows what it
            // holds. A table that only loses entries stays at its high-water
            // mark, and how much of it can be reused depends on random
            // hashing, so memory varied from run to run by a doubling.
            if base.seen.len() < before {
                base.seen = std::mem::take(&mut base.seen).into_iter().collect();
            }
        }
        let fresh: HashSet<&str> = folders
            .iter()
            .map(String::as_str)
            .filter(|f| !base.folders.contains(*f))
            .collect();

        let mut existing = 0;
        let mut new = Vec::new();
        for path in paths {
            if !is_image_path(&path) {
                continue;
            }
            if fresh.contains(parent(&path)) {
                existing += 1;
                base.seen.insert(path);
            } else if !base.seen.contains(&path) && !new.contains(&path) {
                new.push(path);
            }
        }
        base.folders.extend(fresh.into_iter().map(str::to_owned));
        if paused {
            base.seen.extend(new.drain(..));
        }
        (first_look.then_some(existing), new)
    }

    /// Waits until each file's size is the same in two checks
    /// `stable_interval` apart. Returns the finished files, oldest first.
    /// Files that disappear are dropped; files still growing after
    /// `stable_rounds` checks are left for the next tick.
    async fn wait_until_stable(
        &self,
        serial: &str,
        paths: Vec<String>,
    ) -> Result<Vec<FileInfo>, SourceError> {
        let config = self.config();
        let mut last: HashMap<String, u64> = self
            .source
            .stat(serial, &paths)
            .await?
            .into_iter()
            .map(|info| (info.path, info.size))
            .collect();
        let mut pending: Vec<String> = paths.into_iter().filter(|p| last.contains_key(p)).collect();
        let mut ready = Vec::new();
        for _ in 0..config.stable_rounds {
            if pending.is_empty() {
                break;
            }
            tokio::time::sleep(config.stable_interval).await;
            let now = self.source.stat(serial, &pending).await?;
            let mut still_growing = Vec::new();
            for info in now {
                if info.size > 0 && last.get(&info.path) == Some(&info.size) {
                    ready.push(info);
                } else {
                    last.insert(info.path.clone(), info.size);
                    still_growing.push(info.path);
                }
            }
            pending = still_growing;
        }
        ready.sort_by(|a, b| a.mtime.cmp(&b.mtime).then_with(|| a.path.cmp(&b.path)));
        Ok(ready)
    }

    /// Pulls one screenshot to a temporary folder, puts it on the clipboard
    /// (shrunk if the user asked), saves a copy and keeps it in the history
    /// folder. The temporary folder is always removed.
    async fn copy_one<T: ScreenshotSource>(
        &self,
        source: &T,
        serial: &str,
        device_name: &str,
        info: &FileInfo,
        detected_at: Instant,
    ) -> Result<(HistoryItem, Option<String>), CopyError> {
        let name = file_name(&info.path).to_owned();
        let local_error = |message: String| CopyError {
            message,
            stage: Stage::Local,
        };
        let config = self.config();
        let temp_root = config.temp_root.clone().unwrap_or_else(std::env::temp_dir);
        let tmp = tempfile::Builder::new()
            .prefix(TEMP_PREFIX)
            .tempdir_in(temp_root)
            .map_err(|e| local_error(format!("Couldn't make a temporary folder: {e}")))?;
        let local = tmp.path().join(sanitize_file_name(&name));
        source
            .pull(serial, &info.path, &local)
            .await
            .map_err(|e| CopyError {
                message: format!("Couldn't copy {name} from the phone: {e}"),
                stage: Stage::Phone,
            })?;

        let id = self.next_id();
        let clipboard = self.clipboard.clone();
        let save_name = name.clone();
        let blocking_config = config.clone();
        let done = tokio::task::spawn_blocking(move || {
            copy_file(&local, clipboard.as_ref(), &blocking_config, id, &save_name)
        })
        .await
        .map_err(|e| local_error(format!("Copying {name} stopped unexpectedly: {e}")))?
        .map_err(|(stage, e)| CopyError {
            message: format!("Couldn't copy {name}: {e}"),
            stage,
        })?;
        drop(tmp);

        let latency_ms = u64::try_from(done.ready_at.duration_since(detected_at).as_millis())
            .unwrap_or(u64::MAX);
        let (width, height) = (done.width, done.height);
        log::info!(
            "screenshot ({width}x{height}) on the clipboard {latency_ms} ms after it was spotted"
        );

        let (local_path, save_error) = match done.saved {
            Some(Ok(path)) => (Some(path.to_string_lossy().into_owned()), None),
            Some(Err(e)) => (
                None,
                Some(format!(
                    "{name} is on the clipboard, but saving a copy failed: {e}"
                )),
            ),
            None => (None, None),
        };
        let copied = ScreenshotCopied {
            id,
            file: name,
            local_path,
            time: now_ms(),
            device: device_name.to_owned(),
            serial: serial.to_owned(),
            width,
            height,
            latency_ms,
            thumbnail: done.thumbnail,
        };
        let item = HistoryItem {
            copied,
            file: done.kept,
            preview: done.preview,
        };
        Ok((item, save_error))
    }

    /// Records a screenshot that reached the clipboard: history, status,
    /// the `Copied` event, and a failed save as a file error.
    fn record_copied(&self, item: HistoryItem, save_error: Option<String>) -> ScreenshotCopied {
        let done = item.copied.clone();
        self.push_history(item);
        let clear_file_error = {
            let mut state = self.state();
            let clear = state.error_kind == Some(ErrorKind::File);
            if clear {
                state.error_kind = None;
            }
            clear
        };
        self.update_status(|s| {
            s.last_copied = Some(done.clone());
            if clear_file_error {
                s.last_error = None;
            }
        });
        self.emit(PipelineEvent::Copied(done.clone()));
        if let Some(message) = save_error {
            self.report(ErrorKind::File, Some(&done.file), message);
        }
        done
    }

    /// Copies one screenshot that a phone pushed (an iPhone sending it over
    /// Wi-Fi), instead of one found by watching folders. `source` holds the
    /// file at `path` for `device`; `device_name` is what the window shows.
    /// Waits for a copy in progress, so Android and iPhone screenshots reach
    /// the clipboard one at a time. Nothing is retried: the phone is told
    /// what went wrong and can send it again.
    pub async fn deliver<T: ScreenshotSource>(
        &self,
        source: &T,
        device: &str,
        device_name: &str,
        path: &str,
        received_at: Instant,
    ) -> Result<ScreenshotCopied, DeliverError> {
        let _tick = self.tick_lock.lock().await;
        if self.stopped.load(Ordering::SeqCst) {
            return Err(DeliverError::Stopped);
        }
        if self.is_paused() {
            return Err(DeliverError::Paused);
        }
        let info = source
            .stat(device, &[path.to_owned()])
            .await
            .map_err(|e| DeliverError::Failed(format!("Couldn't read the screenshot: {e}")))?
            .into_iter()
            .find(|i| i.path == path)
            .ok_or_else(|| DeliverError::Failed("The screenshot was empty.".to_owned()))?;
        match self
            .copy_one(source, device, device_name, &info, received_at)
            .await
        {
            Ok((item, save_error)) => Ok(self.record_copied(item, save_error)),
            Err(e) => {
                self.report(ErrorKind::File, Some(file_name(path)), e.message.clone());
                Err(DeliverError::Failed(e.message))
            }
        }
    }

    fn next_id(&self) -> u64 {
        let mut state = self.state();
        let id = state.next_id;
        state.next_id += 1;
        id
    }

    /// Adds a screenshot to the history, dropping (and deleting) the oldest
    /// beyond [`HISTORY_LIMIT`].
    fn push_history(&self, item: HistoryItem) {
        let dropped: Vec<HistoryItem> = {
            let mut state = self.state();
            state.history.push_front(item);
            let keep = state.history.len().min(HISTORY_LIMIT);
            state.history.split_off(keep).into()
        };
        for old in dropped {
            remove_history_files(&old);
        }
    }

    /// This session's recent screenshots, newest first.
    pub fn history(&self) -> Vec<ScreenshotCopied> {
        self.state()
            .history
            .iter()
            .map(|item| item.copied.clone())
            .collect()
    }

    /// The preview image of a recent screenshot, for notifications.
    pub fn preview_file(&self, id: u64) -> Option<PathBuf> {
        self.find_history(id).and_then(|item| item.preview)
    }

    fn find_history(&self, id: u64) -> Option<HistoryItem> {
        self.state()
            .history
            .iter()
            .find(|item| item.copied.id == id)
            .cloned()
    }

    /// The file to show in Explorer for a recent screenshot: the saved copy
    /// if there is one, else the copy kept for this session.
    pub fn file_to_show(&self, id: u64) -> Result<PathBuf, String> {
        let item = self
            .find_history(id)
            .ok_or_else(|| "That screenshot is no longer in the list.".to_owned())?;
        item.copied
            .local_path
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .or(item.file.filter(|p| p.is_file()))
            .ok_or_else(|| "The file for that screenshot is gone.".to_owned())
    }

    /// Puts a recent screenshot on the clipboard again, at the current image size.
    pub async fn copy_again(&self, id: u64) -> Result<ScreenshotCopied, String> {
        let item = self
            .find_history(id)
            .ok_or_else(|| "That screenshot is no longer in the list.".to_owned())?;
        let source = item
            .file
            .clone()
            .filter(|p| p.is_file())
            .or_else(|| {
                item.copied
                    .local_path
                    .as_ref()
                    .map(PathBuf::from)
                    .filter(|p| p.is_file())
            })
            .ok_or_else(|| format!("The file for {} is gone.", item.copied.file))?;
        let clipboard = self.clipboard.clone();
        let scale = self.config().scale_percent;
        let name = item.copied.file.clone();
        tokio::task::spawn_blocking(move || {
            let image = scale_image(decode_file(&source)?, scale);
            clipboard.set_image(&image)
        })
        .await
        .map_err(|e| format!("Copying {name} stopped unexpectedly: {e}"))?
        .map_err(|e| format!("Couldn't copy {name} again: {e}"))?;
        log::info!("a recent screenshot was copied again");
        Ok(item.copied)
    }

    /// Deletes this session's history folder and forgets the list.
    pub fn clear_history(&self) {
        self.state().history.clear();
        if let Some(dir) = self.config().history_dir
            && dir.exists()
            && let Err(e) = std::fs::remove_dir_all(&dir)
        {
            log::warn!("couldn't empty the recent screenshots folder: {}", e.kind());
        }
    }

    /// Ticks every `interval` with the phone `active` returns, until [`Pipeline::stop`].
    pub async fn run(&self, interval: Duration, active: impl Fn() -> Option<Device>) {
        // Folders from a run that crashed mid-copy; an hour old so a second
        // ShotHop (or shothop-dev) copying right now is never touched.
        let temp_root = self.config().temp_root.unwrap_or_else(std::env::temp_dir);
        let removed = tokio::task::spawn_blocking(move || {
            remove_stale_temp_dirs(&temp_root, Duration::from_secs(3600))
        })
        .await
        .unwrap_or(0);
        if removed > 0 {
            log::info!("removed {removed} temporary folders left by an earlier run");
        }
        // Recent screenshots from an earlier run aren't listed any more.
        if let Some(dir) = self.config().history_dir {
            let _ = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(dir)).await;
        }
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if self.stopped.load(Ordering::SeqCst) {
                return;
            }
            let device = active();
            self.tick(device.as_ref()).await;
        }
    }

    /// Stops for good and waits for a tick in progress to finish, so no adb
    /// call starts after this returns.
    pub async fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _tick = self.tick_lock.lock().await;
    }
}

/// What [`copy_file`] did.
struct CopiedFile {
    width: u32,
    height: u32,
    ready_at: Instant,
    /// The saved copy, if saving is on, or what went wrong.
    saved: Option<Result<PathBuf, String>>,
    thumbnail: Option<String>,
    /// The original kept in the history folder.
    kept: Option<PathBuf>,
    preview: Option<PathBuf>,
}

/// The blocking part of copying a screenshot: decode, shrink, clipboard,
/// then (after the clipboard is ready) the saved copy, previews and the
/// history copy. Only decoding and the clipboard can fail it.
fn copy_file<C: ClipboardSink>(
    local: &Path,
    clipboard: &C,
    config: &PipelineConfig,
    id: u64,
    name: &str,
) -> Result<CopiedFile, (Stage, String)> {
    let image = decode_file(local).map_err(|e| (Stage::Local, e))?;
    let image = scale_image(image, valid_scale(config.scale_percent));
    let (width, height) = image.dimensions();
    clipboard
        .set_image(&image)
        .map_err(|e| (Stage::Clipboard, e))?;
    let ready_at = Instant::now();
    let saved = config
        .save_dir
        .as_ref()
        .map(|dir| save_copy(local, dir, name).map_err(|e| save_problem(&e)));
    let thumbnail = thumbnail_data_url(&image)
        .map_err(|e| log::warn!("{e}"))
        .ok();
    let (kept, preview) = match &config.history_dir {
        Some(dir) => keep_in_history(local, &image, dir, id),
        None => (None, None),
    };
    Ok(CopiedFile {
        width,
        height,
        ready_at,
        saved,
        thumbnail,
        kept,
        preview,
    })
}

/// Copies the original into the history folder as `<id>.<ext>` and writes
/// a preview `<id>-preview.jpg`. Failures only cost the feature.
fn keep_in_history(
    local: &Path,
    image: &image::RgbaImage,
    dir: &Path,
    id: u64,
) -> (Option<PathBuf>, Option<PathBuf>) {
    if let Err(e) = std::fs::create_dir_all(dir) {
        log::warn!("couldn't make the recent screenshots folder: {}", e.kind());
        return (None, None);
    }
    let ext = local
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("png");
    let kept = dir.join(format!("{id}.{ext}"));
    let kept = match std::fs::copy(local, &kept) {
        Ok(_) => Some(kept),
        Err(e) => {
            log::warn!("couldn't keep a recent screenshot: {}", e.kind());
            None
        }
    };
    let preview = dir.join(format!("{id}-preview.jpg"));
    let preview = match write_thumbnail(image, &preview) {
        Ok(()) => Some(preview),
        Err(_) => {
            log::warn!("couldn't make a notification preview");
            None
        }
    };
    (kept, preview)
}

fn remove_history_files(item: &HistoryItem) {
    for path in [&item.file, &item.preview].into_iter().flatten() {
        let _ = std::fs::remove_file(path);
    }
}

/// The key a phone's baseline is kept under: its hardware serial when it
/// reports a usable one, else the serial inside an mDNS name
/// (`adb-<serial>-<random>._adb-tls-connect._tcp`), else the adb serial.
pub fn baseline_key(adb_serial: &str, phone_id: Option<&str>) -> String {
    let from_mdns = || {
        adb_serial
            .contains("._adb")
            .then(|| crate::adb::devices::serial_in_mdns_name(adb_serial))
            .flatten()
            .and_then(valid_phone_id)
    };
    match phone_id.and_then(valid_phone_id).or_else(from_mdns) {
        Some(id) => format!("id:{id}"),
        None => format!("adb:{adb_serial}"),
    }
}

/// Why saving a copy failed, in plain English, with what to do about it.
fn save_problem(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
            "the disk is full. Free some space, or choose another folder in Settings.".into()
        }
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            "ShotHop isn't allowed to save there. Choose another folder in Settings.".into()
        }
        // Windows' own message; it never holds the path.
        _ => e.to_string(),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::Transport;
    use crate::screenshot::sim::{MemoryClipboard, SimulatedSource, tag_pixel, tagged_png};

    const SHOTS: &str = "/sdcard/Pictures/Screenshots";
    const DCIM: &str = "/sdcard/DCIM/Screenshots";

    fn phone(serial: &str) -> Device {
        Device {
            serial: serial.into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("SM S918B".into()),
            product: None,
        }
    }

    type Events = Arc<Mutex<Vec<PipelineEvent>>>;

    struct Harness {
        pipeline: Pipeline<SimulatedSource, MemoryClipboard>,
        source: SimulatedSource,
        clipboard: MemoryClipboard,
        events: Events,
        save_dir: PathBuf,
        temp_root: PathBuf,
        _dir: tempfile::TempDir,
    }

    impl Harness {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let save_dir = dir.path().join("Pictures").join("ShotHop");
            let temp_root = dir.path().join("temp");
            std::fs::create_dir_all(&temp_root).unwrap();
            let config = PipelineConfig {
                stable_interval: Duration::from_millis(1),
                temp_root: Some(temp_root.clone()),
                ..PipelineConfig::new(Some(save_dir.clone()))
            };
            let source = SimulatedSource::new();
            let clipboard = MemoryClipboard::new();
            let events: Events = Arc::default();
            let sink = events.clone();
            let pipeline = Pipeline::new(source.clone(), clipboard.clone(), config, move |e| {
                sink.lock().unwrap().push(e.clone());
            });
            Self {
                pipeline,
                source,
                clipboard,
                events,
                save_dir,
                temp_root,
                _dir: dir,
            }
        }

        fn add(&self, path: &str, tag: u32) {
            self.source.add(path, tagged_png(4, 3, tag));
        }

        async fn tick(&self, serial: &str) -> Vec<String> {
            let copied = self.pipeline.tick(Some(&phone(serial))).await;
            copied.into_iter().map(|c| c.file).collect()
        }

        fn clipboard_tags(&self) -> Vec<[u8; 4]> {
            self.clipboard
                .images()
                .iter()
                .map(|i| i.first_pixel)
                .collect()
        }

        fn errors(&self) -> Vec<String> {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    PipelineEvent::Error(e) => Some(e.message.clone()),
                    _ => None,
                })
                .collect()
        }

        fn temp_is_empty(&self) -> bool {
            std::fs::read_dir(&self.temp_root).unwrap().next().is_none()
        }
    }

    fn path(folder: &str, name: &str) -> String {
        format!("{folder}/{name}")
    }

    #[tokio::test]
    async fn first_look_records_existing_files_and_copies_nothing() {
        let h = Harness::new();
        h.add(&path(SHOTS, "old1.png"), 1);
        h.add(&path(DCIM, "old2.jpg"), 2);

        assert!(h.tick("A").await.is_empty());
        assert!(h.clipboard.images().is_empty());
        assert_eq!(
            h.events.lock().unwrap()[0],
            PipelineEvent::Watching {
                serial: "A".into(),
                existing: 2
            }
        );
        // A second look still copies nothing and doesn't announce again.
        assert!(h.tick("A").await.is_empty());
        let watching = h
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, PipelineEvent::Watching { .. }))
            .count();
        assert_eq!(watching, 1);
    }

    #[tokio::test]
    async fn new_screenshot_reaches_the_clipboard_and_the_save_folder() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "Screenshot_1.png"), 7);

        let copied = h.pipeline.tick(Some(&phone("A"))).await;
        assert_eq!(copied.len(), 1);
        let c = &copied[0];
        assert_eq!(c.file, "Screenshot_1.png");
        assert_eq!((c.width, c.height), (4, 3));
        assert_eq!(c.device, "SM S918B");
        assert_eq!(c.serial, "A");
        assert_eq!(h.clipboard_tags(), [tag_pixel(7)]);

        let saved = PathBuf::from(c.local_path.clone().unwrap());
        assert_eq!(saved, h.save_dir.join("Screenshot_1.png"));
        assert_eq!(std::fs::read(&saved).unwrap(), tagged_png(4, 3, 7));
        assert!(h.temp_is_empty(), "temporary files were left behind");

        let status = h.pipeline.status();
        assert_eq!(status.last_copied.as_ref(), Some(c));
        assert!(
            h.events
                .lock()
                .unwrap()
                .contains(&PipelineEvent::Copied(c.clone()))
        );

        // It's copied once only.
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.clipboard.images().len(), 1);
    }

    #[tokio::test]
    async fn burst_is_copied_oldest_first_so_the_newest_ends_on_the_clipboard() {
        let h = Harness::new();
        h.tick("A").await;
        // Names sort the other way round from their times.
        h.source
            .add_with_mtime(&path(SHOTS, "a.png"), tagged_png(2, 2, 3), 300);
        h.source
            .add_with_mtime(&path(SHOTS, "b.png"), tagged_png(2, 2, 1), 100);
        h.source
            .add_with_mtime(&path(DCIM, "c.png"), tagged_png(2, 2, 2), 200);

        assert_eq!(h.tick("A").await, ["b.png", "c.png", "a.png"]);
        assert_eq!(
            h.clipboard_tags(),
            [tag_pixel(1), tag_pixel(2), tag_pixel(3)]
        );
        assert_eq!(h.pipeline.status().last_copied.unwrap().file, "a.png");
    }

    #[tokio::test]
    async fn equal_times_fall_back_to_the_path() {
        let h = Harness::new();
        h.tick("A").await;
        h.source
            .add_with_mtime(&path(SHOTS, "s2.png"), tagged_png(2, 2, 2), 5);
        h.source
            .add_with_mtime(&path(SHOTS, "s1.png"), tagged_png(2, 2, 1), 5);
        assert_eq!(h.tick("A").await, ["s1.png", "s2.png"]);
    }

    #[tokio::test]
    async fn paused_screenshots_join_the_baseline_and_are_never_copied() {
        let h = Harness::new();
        h.tick("A").await;

        let status = h.pipeline.set_paused(true);
        assert!(status.paused);
        h.add(&path(SHOTS, "while_paused.png"), 1);
        assert!(h.tick("A").await.is_empty());

        assert!(!h.pipeline.set_paused(false).paused);
        assert!(
            h.tick("A").await.is_empty(),
            "a paused screenshot was copied after resuming"
        );

        h.add(&path(SHOTS, "after.png"), 2);
        assert_eq!(h.tick("A").await, ["after.png"]);
        assert_eq!(h.clipboard_tags(), [tag_pixel(2)]);

        let statuses: Vec<bool> = h
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                PipelineEvent::Status(s) => Some(s.paused),
                _ => None,
            })
            .collect();
        assert_eq!(statuses[..2], [true, false]);
    }

    #[tokio::test]
    async fn pausing_before_the_first_look_still_records_the_baseline() {
        let h = Harness::new();
        h.add(&path(SHOTS, "old.png"), 1);
        h.pipeline.set_paused(true);
        h.tick("A").await;
        h.pipeline.set_paused(false);
        assert!(h.tick("A").await.is_empty());
    }

    #[tokio::test]
    async fn screenshots_taken_while_disconnected_are_copied_after_reconnecting() {
        let h = Harness::new();
        h.add(&path(SHOTS, "old.png"), 1);
        h.tick("A").await;

        // Unplugged: the device manager reports no phone.
        assert!(h.pipeline.tick(None).await.is_empty());
        h.add(&path(SHOTS, "gap1.png"), 2);
        h.add(&path(SHOTS, "gap2.png"), 3);
        assert!(h.pipeline.tick(None).await.is_empty());

        // Plugged back in: the old baseline is still there.
        assert_eq!(h.tick("A").await, ["gap1.png", "gap2.png"]);
        assert_eq!(h.clipboard_tags(), [tag_pixel(2), tag_pixel(3)]);
    }

    #[tokio::test]
    async fn baseline_follows_the_phone_when_its_wifi_port_changes() {
        // Regression: the baseline was keyed by adb serial, so a Wi-Fi
        // reconnect on a new port (new `ip:port` serial) started a fresh
        // baseline and lost the screenshots taken during the drop.
        let h = Harness::new();
        h.source.set_phone_id(Some("R5CT1234ABC"));
        h.add(&path(SHOTS, "old.png"), 1);
        assert!(h.tick("192.168.1.20:41235").await.is_empty());

        // Dropped; two screenshots while away; back on another port.
        assert!(h.pipeline.tick(None).await.is_empty());
        h.add(&path(SHOTS, "gap1.png"), 2);
        h.add(&path(SHOTS, "gap2.png"), 3);
        assert_eq!(h.tick("192.168.1.20:37011").await, ["gap1.png", "gap2.png"]);
    }

    #[tokio::test]
    async fn switching_between_usb_and_wifi_keeps_the_baseline() {
        let h = Harness::new();
        h.source.set_phone_id(Some("R5CT1234ABC"));
        h.add(&path(SHOTS, "old.png"), 1);
        h.tick("R5CT1234ABC").await;
        h.add(&path(SHOTS, "new.png"), 2);
        assert_eq!(h.tick("192.168.1.20:5555").await, ["new.png"]);
        // Back on USB: nothing is copied twice.
        assert!(h.tick("R5CT1234ABC").await.is_empty());
        assert_eq!(h.clipboard_tags(), [tag_pixel(2)]);
    }

    #[test]
    fn baseline_keys() {
        assert_eq!(baseline_key("10.0.0.2:5555", Some("HW1234")), "id:HW1234");
        assert_eq!(
            baseline_key("adb-HW1234-AbCdEf._adb-tls-connect._tcp", None),
            "id:HW1234"
        );
        assert_eq!(baseline_key("10.0.0.2:5555", None), "adb:10.0.0.2:5555");
        // A placeholder serial many phones share isn't an identity.
        assert_eq!(baseline_key("R5CT1", Some("0123456789ABCDEF")), "adb:R5CT1");
    }

    #[tokio::test]
    async fn each_phone_has_its_own_baseline() {
        let h = Harness::new();
        h.add(&path(SHOTS, "a.png"), 1);
        h.tick("A").await;
        h.add(&path(SHOTS, "b.png"), 2);
        // Phone B sees both files for the first time: both are its baseline.
        assert!(h.tick("B").await.is_empty());
        // Phone A still copies b.png, which is new to it.
        assert_eq!(h.tick("A").await, ["b.png"]);
    }

    #[tokio::test]
    async fn phones_that_are_not_ready_are_left_alone() {
        let h = Harness::new();
        let mut unauthorized = phone("A");
        unauthorized.state = DeviceState::Unauthorized;
        assert!(h.pipeline.tick(Some(&unauthorized)).await.is_empty());
        assert_eq!(h.source.calls(), (0, 0, 0));
    }

    #[tokio::test]
    async fn file_still_being_written_waits_for_a_stable_size() {
        let h = Harness::new();
        h.tick("A").await;
        h.source
            .add_growing(&path(SHOTS, "slow.png"), tagged_png(4, 3, 5), 3);
        assert_eq!(h.tick("A").await, ["slow.png"]);
        let (_, stats, pulls) = h.source.calls();
        // The first check plus three growing ones, then one that matches.
        assert_eq!(stats, 5);
        assert_eq!(pulls, 1);
    }

    #[tokio::test]
    async fn stable_size_needs_two_matching_checks() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "x.png"), 1);
        h.tick("A").await;
        let (_, stats, _) = h.source.calls();
        assert_eq!(stats, 2);
    }

    #[tokio::test]
    async fn file_still_growing_after_every_check_is_left_for_the_next_tick() {
        let h = Harness::new();
        let mut config = h.pipeline.config();
        config.stable_rounds = 2;
        h.pipeline.set_config(config);
        h.tick("A").await;
        h.source
            .add_growing(&path(SHOTS, "huge.png"), tagged_png(4, 3, 9), 4);

        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.tick("A").await, ["huge.png"]);
        assert!(h.errors().is_empty());
    }

    #[tokio::test]
    async fn empty_file_is_not_stable() {
        let h = Harness::new();
        let mut config = h.pipeline.config();
        config.stable_rounds = 2;
        h.pipeline.set_config(config);
        h.tick("A").await;
        h.source.add(&path(SHOTS, "empty.png"), Vec::new());
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.source.calls().2, 0, "an empty file was pulled");
    }

    #[tokio::test]
    async fn file_deleted_before_copying_is_dropped_quietly() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "gone.png"), 1);
        let gone = path(SHOTS, "gone.png");
        // Listed, then deleted before the size check.
        let paths = h.source.list("A", &[SHOTS.to_owned()]).await.unwrap().paths;
        h.source.remove(&gone);
        let ready = h.pipeline.wait_until_stable("A", paths).await.unwrap();
        assert!(ready.is_empty());
        assert!(h.tick("A").await.is_empty());
        assert!(h.errors().is_empty());
    }

    #[tokio::test]
    async fn failed_listing_is_reported_once_and_never_resets_the_baseline() {
        let h = Harness::new();
        h.add(&path(SHOTS, "old.png"), 1);
        h.tick("A").await;

        h.source.fail_next_lists(3);
        for _ in 0..3 {
            assert!(h.tick("A").await.is_empty());
        }
        assert_eq!(h.errors().len(), 1, "{:?}", h.errors());
        assert!(
            h.pipeline
                .status()
                .last_error
                .unwrap()
                .starts_with("Couldn't check the phone")
        );

        // Recovery: the error clears and old files are still not copied.
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.pipeline.status().last_error, None);
        assert!(h.clipboard.images().is_empty());
    }

    #[tokio::test]
    async fn one_failed_check_while_unplugging_shows_no_error() {
        let h = Harness::new();
        h.tick("A").await;
        // The phone is unplugged; the device list hasn't noticed yet.
        h.source.set_connected(false);
        h.tick("A").await;
        // Now it has.
        h.pipeline.tick(None).await;
        assert!(h.errors().is_empty(), "{:?}", h.errors());
        assert_eq!(h.pipeline.status().last_error, None);

        // A failure, a success, a failure: never two in a row, so no error.
        h.source.set_connected(true);
        for _ in 0..3 {
            h.source.fail_next_lists(1);
            h.tick("A").await;
            h.tick("A").await;
        }
        assert!(h.errors().is_empty(), "{:?}", h.errors());
    }

    #[tokio::test]
    async fn listing_error_clears_when_the_phone_goes_away() {
        let h = Harness::new();
        h.tick("A").await;
        h.source.fail_next_lists(2);
        h.tick("A").await;
        h.tick("A").await;
        assert!(h.pipeline.status().last_error.is_some());
        h.pipeline.tick(None).await;
        assert_eq!(h.pipeline.status().last_error, None);
    }

    #[tokio::test]
    async fn failed_pull_is_retried_on_the_next_tick_without_duplicates() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "one.png"), 1);
        h.add(&path(SHOTS, "two.png"), 2);
        h.source.fail_next_pulls(1);

        // The first pull fails: the phone may be gone, so the tick stops.
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.errors().len(), 1);
        assert!(h.errors()[0].starts_with("Couldn't copy one.png from the phone"));
        assert!(h.pipeline.status().last_error.is_some());

        assert_eq!(h.tick("A").await, ["one.png", "two.png"]);
        assert_eq!(h.pipeline.status().last_error, None);
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.clipboard.images().len(), 2);
        assert!(h.temp_is_empty());
    }

    #[tokio::test]
    async fn corrupt_screenshot_is_given_up_after_three_tries() {
        let h = Harness::new();
        h.tick("A").await;
        h.source
            .add(&path(SHOTS, "bad.png"), b"\x89PNG broken".to_vec());
        h.add(&path(SHOTS, "good.png"), 4);

        // A local failure doesn't stop the tick: the next file is still copied.
        assert_eq!(h.tick("A").await, ["good.png"]);
        assert!(h.tick("A").await.is_empty());
        assert!(h.tick("A").await.is_empty());
        let errors = h.errors();
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(
            errors[2].ends_with("ShotHop gave up on bad.png."),
            "{errors:?}"
        );

        // Given up: no more tries.
        let pulls = h.source.calls().2;
        h.tick("A").await;
        assert_eq!(h.source.calls().2, pulls);
        assert!(h.temp_is_empty());
    }

    #[tokio::test]
    async fn file_that_never_pulls_is_given_up_so_newer_ones_get_through() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "a_stuck.png"), 1);
        h.add(&path(SHOTS, "b_next.png"), 2);
        h.source.fail_next_pulls(MAX_PULL_ATTEMPTS);
        for _ in 1..MAX_PULL_ATTEMPTS {
            assert!(h.tick("A").await.is_empty());
        }
        // The last failure gives up on it and moves on to the next file.
        assert_eq!(h.tick("A").await, ["b_next.png"]);
        assert!(
            h.errors()
                .last()
                .unwrap()
                .ends_with("ShotHop gave up on a_stuck.png.")
        );
        assert!(h.tick("A").await.is_empty());
    }

    #[tokio::test]
    async fn busy_clipboard_is_retried_on_the_next_tick() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "x.png"), 1);
        h.clipboard.fail_next(1);
        assert!(h.tick("A").await.is_empty());
        assert!(h.errors()[0].contains("in use by another app"));
        assert_eq!(h.tick("A").await, ["x.png"]);
        assert_eq!(h.pipeline.status().last_error, None);
    }

    /// Regression: a busy clipboard used to move on to the next screenshot,
    /// so an older one copied on the next tick ended on the clipboard.
    #[tokio::test]
    async fn busy_clipboard_waits_so_the_newest_still_ends_on_the_clipboard() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "a_older.png"), 1);
        h.add(&path(SHOTS, "b_newer.png"), 2);
        h.clipboard.fail_next(1);
        assert!(h.tick("A").await.is_empty(), "the newer one went first");
        assert_eq!(h.tick("A").await, ["a_older.png", "b_newer.png"]);
        assert_eq!(h.clipboard_tags(), [tag_pixel(1), tag_pixel(2)]);
        assert!(h.temp_is_empty());
    }

    #[tokio::test]
    async fn clipboard_held_for_long_is_given_up_after_about_ten_seconds() {
        let h = Harness::new();
        h.tick("A").await;
        h.add(&path(SHOTS, "a_held.png"), 1);
        h.add(&path(SHOTS, "b_next.png"), 2);
        h.clipboard.fail_next(MAX_CLIPBOARD_ATTEMPTS);
        for _ in 1..MAX_CLIPBOARD_ATTEMPTS {
            assert!(h.tick("A").await.is_empty());
        }
        // The last failure gives up on it; the newer one gets through.
        assert_eq!(h.tick("A").await, ["b_next.png"]);
        let errors = h.errors();
        assert_eq!(errors.len() as u32, MAX_CLIPBOARD_ATTEMPTS);
        assert!(
            errors
                .last()
                .unwrap()
                .ends_with("ShotHop gave up on a_held.png."),
            "{errors:?}"
        );
        assert!(h.temp_is_empty());
    }

    #[test]
    fn save_problems_say_what_to_do() {
        use std::io::{Error, ErrorKind};
        // ERROR_DISK_FULL, as Windows reports a full disk.
        let full = save_problem(&Error::from_raw_os_error(112));
        assert!(full.starts_with("the disk is full."), "{full}");
        assert!(save_problem(&Error::from(ErrorKind::StorageFull)).contains("Settings"));
        let denied = save_problem(&Error::from(ErrorKind::PermissionDenied));
        assert!(denied.starts_with("ShotHop isn't allowed to save there."));
        assert!(!save_problem(&Error::other("odd")).is_empty());
    }

    #[tokio::test]
    async fn deleted_screenshots_are_forgotten_so_the_baseline_stays_small() {
        let h = Harness::new();
        h.add(&path(SHOTS, "old.png"), 1);
        h.add(&path(DCIM, "keep.png"), 2);
        h.tick("A").await;
        h.add(&path(SHOTS, "new.png"), 3);
        assert_eq!(h.tick("A").await, ["new.png"]);
        let seen = |h: &Harness| h.pipeline.state().baselines["adb:A"].seen.len();
        assert_eq!(seen(&h), 3);

        // Deleted from a folder that's still there: forgotten.
        h.source.remove(&path(SHOTS, "old.png"));
        h.tick("A").await;
        assert_eq!(seen(&h), 2);

        // A folder that's gone (emptied, or storage not ready): kept, and
        // its files aren't copied again when they're back.
        h.source.remove(&path(DCIM, "keep.png"));
        h.tick("A").await;
        assert_eq!(seen(&h), 2);
        h.add(&path(DCIM, "keep.png"), 2);
        assert!(h.tick("A").await.is_empty(), "an old screenshot was copied");
    }

    #[tokio::test]
    async fn the_baseline_gives_memory_back_after_a_big_clear_out() {
        let h = Harness::new();
        h.tick("A").await;
        for i in 0..300 {
            h.add(&path(SHOTS, &format!("s{i:03}.png")), i);
        }
        h.add(&path(DCIM, "stays.png"), 999);
        assert_eq!(h.tick("A").await.len(), 301);
        let capacity = |h: &Harness| h.pipeline.state().baselines["adb:A"].seen.capacity();
        assert!(capacity(&h) >= 301);
        for i in 0..300 {
            h.source.remove(&path(SHOTS, &format!("s{i:03}.png")));
        }
        h.add(&path(SHOTS, "last.png"), 1000);
        h.tick("A").await;
        assert!(capacity(&h) <= 64, "capacity stayed at {}", capacity(&h));
    }

    #[tokio::test]
    async fn the_baseline_size_follows_what_it_holds_after_a_deletion() {
        // A table that only loses entries keeps its size, and how much of it
        // is reusable depends on random hashing: the soak's heap check failed
        // now and then by one table doubling.
        let h = Harness::new();
        h.tick("A").await;
        for i in 0..200 {
            h.add(&path(SHOTS, &format!("s{i:03}.png")), i);
        }
        assert_eq!(h.tick("A").await.len(), 200);
        for i in 0..100 {
            h.source.remove(&path(SHOTS, &format!("s{i:03}.png")));
        }
        h.tick("A").await;
        let fresh: std::collections::HashSet<u32> = (0..100).collect();
        let state = h.pipeline.state();
        let seen = &state.baselines["adb:A"].seen;
        assert_eq!(seen.len(), 100);
        assert_eq!(seen.capacity(), fresh.capacity());
    }

    #[tokio::test]
    async fn a_new_screenshot_with_a_deleted_ones_name_is_copied() {
        let h = Harness::new();
        h.add(&path(SHOTS, "keep.png"), 1);
        h.tick("A").await;
        h.add(&path(SHOTS, "Screenshot.png"), 2);
        assert_eq!(h.tick("A").await, ["Screenshot.png"]);
        h.source.remove(&path(SHOTS, "Screenshot.png"));
        h.tick("A").await;
        h.add(&path(SHOTS, "Screenshot.png"), 3);
        assert_eq!(h.tick("A").await, ["Screenshot.png"]);
        assert_eq!(h.clipboard_tags(), [tag_pixel(2), tag_pixel(3)]);
    }

    #[tokio::test]
    async fn a_tall_scrolling_screenshot_is_copied() {
        let h = Harness::new();
        h.tick("A").await;
        h.source
            .add(&path(SHOTS, "long.png"), tagged_png(1080, 16_000, 5));
        let copied = h.pipeline.tick(Some(&phone("A"))).await;
        assert_eq!(copied.len(), 1);
        assert_eq!((copied[0].width, copied[0].height), (1080, 16_000));
        assert!(copied[0].thumbnail.is_some());
        assert!(h.temp_is_empty());
    }

    #[tokio::test]
    async fn an_image_too_big_to_decode_is_given_up_with_a_message() {
        let h = Harness::new();
        h.tick("A").await;
        // A PNG header claiming 60000 x 60000 pixels (14 GB of RGBA).
        h.source
            .add(&path(SHOTS, "huge.png"), png_header(60_000, 60_000));
        for _ in 0..MAX_ATTEMPTS {
            assert!(h.tick("A").await.is_empty());
        }
        let errors = h.errors();
        assert!(
            errors[0].starts_with("Couldn't copy huge.png:"),
            "{errors:?}"
        );
        assert!(
            errors
                .last()
                .unwrap()
                .ends_with("ShotHop gave up on huge.png.")
        );
        assert!(h.clipboard.images().is_empty());
        assert!(h.temp_is_empty());
    }

    /// A PNG signature and IHDR chunk for an RGBA image, with no pixel data.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(b"IHDR");
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        let crc = crc32(&ihdr);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&crc.to_be_bytes());
        png
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[tokio::test]
    async fn saving_can_be_turned_off() {
        let h = Harness::new();
        let mut config = h.pipeline.config();
        config.save_dir = None;
        h.pipeline.set_config(config);
        h.tick("A").await;
        h.add(&path(SHOTS, "x.png"), 1);
        let copied = h.pipeline.tick(Some(&phone("A"))).await;
        assert_eq!(copied[0].local_path, None);
        assert!(!h.save_dir.exists());
        assert!(h.temp_is_empty());
    }

    #[tokio::test]
    async fn failed_save_still_copies_and_reports_it() {
        let h = Harness::new();
        // A file where the save folder should be.
        std::fs::create_dir_all(h.save_dir.parent().unwrap()).unwrap();
        std::fs::write(&h.save_dir, b"in the way").unwrap();
        h.tick("A").await;
        h.add(&path(SHOTS, "x.png"), 1);

        let copied = h.pipeline.tick(Some(&phone("A"))).await;
        assert_eq!(copied[0].local_path, None);
        assert_eq!(h.clipboard.images().len(), 1);
        let status = h.pipeline.status();
        assert!(
            status
                .last_error
                .unwrap()
                .starts_with("x.png is on the clipboard, but saving a copy failed")
        );
        // The copy counts as done.
        assert!(h.tick("A").await.is_empty());
    }

    #[tokio::test]
    async fn custom_folders_are_watched_and_baselined_when_added() {
        let h = Harness::new();
        let custom = "/sdcard/My Shots";
        h.add(&path(custom, "before.png"), 1);
        h.tick("A").await;

        // Not watched yet: nothing happens.
        h.add(&path(custom, "unwatched.png"), 2);
        assert!(h.tick("A").await.is_empty());

        // Adding the folder records what's already in it.
        h.pipeline
            .set_custom_folders(vec![format!("{custom}/")])
            .unwrap();
        assert!(h.tick("A").await.is_empty());

        h.add(&path(custom, "new.png"), 3);
        assert_eq!(h.tick("A").await, ["new.png"]);
    }

    #[tokio::test]
    async fn folder_created_after_connecting_is_watched() {
        let h = Harness::new();
        h.tick("A").await;
        // /sdcard/Screenshots didn't exist at the first look (counted as empty).
        h.add("/sdcard/Screenshots/first.png", 1);
        assert_eq!(h.tick("A").await, ["first.png"]);
    }

    #[test]
    fn custom_folders_must_be_full_paths() {
        let h = Harness::new();
        assert!(
            h.pipeline
                .set_custom_folders(vec!["DCIM/x".into()])
                .is_err()
        );
        assert!(h.pipeline.config().custom_folders.is_empty());
    }

    #[test]
    fn folders_include_defaults_once() {
        let mut config = PipelineConfig::new(None);
        config.custom_folders = vec![SHOTS.into(), "/sdcard/Extra/".into(), "bad".into()];
        assert_eq!(
            config.folders(),
            [SHOTS, DCIM, "/sdcard/Screenshots", "/sdcard/Extra"]
        );
    }

    #[tokio::test]
    async fn other_files_are_ignored() {
        let h = Harness::new();
        h.tick("A").await;
        h.source
            .add(&path(SHOTS, "screen-recording.mp4"), vec![1, 2, 3]);
        h.source
            .add(&path(SHOTS, ".pending-1-x.png"), vec![1, 2, 3]);
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.source.calls().1, 0, "ignored files were checked");
    }

    #[tokio::test]
    async fn stop_ends_ticks_and_the_run_loop() {
        let h = Arc::new(Harness::new());
        let run = tokio::spawn({
            let h = h.clone();
            async move {
                h.pipeline
                    .run(Duration::from_millis(5), || Some(phone("A")))
                    .await
            }
        });
        tokio::time::sleep(Duration::from_millis(30)).await;
        h.pipeline.stop().await;
        tokio::time::timeout(Duration::from_secs(2), run)
            .await
            .expect("the run loop didn't stop")
            .unwrap();
        let lists = h.source.calls().0;
        assert!(lists >= 1);
        h.add(&path(SHOTS, "late.png"), 1);
        assert!(h.tick("A").await.is_empty());
        assert_eq!(h.source.calls().0, lists, "a tick ran after stop");
    }

    /// A harness that keeps a history in `<tmp>/history`.
    fn with_history(h: &Harness) -> PathBuf {
        let dir = h.temp_root.parent().unwrap().join("history");
        let mut config = h.pipeline.config();
        config.history_dir = Some(dir.clone());
        h.pipeline.set_config(config);
        dir
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|d| {
                d.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[tokio::test]
    async fn history_keeps_the_newest_twenty_with_previews() {
        let h = Harness::new();
        let dir = with_history(&h);
        assert!(h.tick("A").await.is_empty());
        for i in 0..25u32 {
            h.source.add_with_mtime(
                &path(SHOTS, &format!("s{i:02}.png")),
                tagged_png(40, 80, i + 1),
                1_000 + i64::from(i),
            );
        }
        assert_eq!(h.tick("A").await.len(), 25);

        let history = h.pipeline.history();
        assert_eq!(history.len(), HISTORY_LIMIT);
        // Newest first, ids unique and increasing with age.
        assert_eq!(history[0].file, "s24.png");
        assert_eq!(history[19].file, "s05.png");
        assert!(history.windows(2).all(|w| w[0].id > w[1].id));
        assert!(history.iter().all(|c| {
            c.thumbnail
                .as_deref()
                .is_some_and(|t| t.starts_with("data:image/jpeg;base64,"))
        }));
        // Only the files of the listed screenshots stay on disk.
        let mut expected: Vec<String> = history
            .iter()
            .flat_map(|c| [format!("{}.png", c.id), format!("{}-preview.jpg", c.id)])
            .collect();
        expected.sort();
        assert_eq!(files_in(&dir), expected);
        assert!(h.pipeline.preview_file(history[0].id).unwrap().is_file());

        h.pipeline.clear_history();
        assert!(h.pipeline.history().is_empty());
        assert!(!dir.exists());
    }

    #[tokio::test]
    async fn copy_again_puts_the_screenshot_back_on_the_clipboard() {
        let h = Harness::new();
        with_history(&h);
        let mut config = h.pipeline.config();
        config.save_dir = None;
        h.pipeline.set_config(config);
        assert!(h.tick("A").await.is_empty());
        h.source
            .add_with_mtime(&path(SHOTS, "a.png"), tagged_png(40, 80, 1), 1);
        h.source
            .add_with_mtime(&path(SHOTS, "b.png"), tagged_png(40, 80, 2), 2);
        assert_eq!(h.tick("A").await, ["a.png", "b.png"]);
        let first = h.pipeline.history()[1].clone();
        assert_eq!(first.file, "a.png");

        let again = h.pipeline.copy_again(first.id).await.unwrap();
        assert_eq!(again.id, first.id);
        assert_eq!(
            h.clipboard_tags(),
            [tag_pixel(1), tag_pixel(2), tag_pixel(1)]
        );
        // Without a saved copy, Explorer shows the session copy.
        let shown = h.pipeline.file_to_show(first.id).unwrap();
        assert!(shown.is_file());

        assert!(h.pipeline.copy_again(999).await.is_err());
        assert!(h.pipeline.file_to_show(999).is_err());
    }

    #[tokio::test]
    async fn show_in_folder_prefers_the_saved_copy() {
        let h = Harness::new();
        with_history(&h);
        assert!(h.tick("A").await.is_empty());
        h.add(&path(SHOTS, "a.png"), 1);
        h.tick("A").await;
        let copied = h.pipeline.history()[0].clone();
        assert_eq!(
            h.pipeline.file_to_show(copied.id).unwrap(),
            h.save_dir.join("a.png")
        );
        // The saved copy was deleted: fall back to the session copy.
        std::fs::remove_file(h.save_dir.join("a.png")).unwrap();
        let shown = h.pipeline.file_to_show(copied.id).unwrap();
        assert_ne!(shown, h.save_dir.join("a.png"));
        assert!(shown.is_file());
    }

    #[tokio::test]
    async fn without_a_history_folder_nothing_is_kept_on_disk() {
        let h = Harness::new();
        assert!(h.tick("A").await.is_empty());
        h.add(&path(SHOTS, "a.png"), 1);
        h.tick("A").await;
        let copied = h.pipeline.history()[0].clone();
        assert!(copied.thumbnail.is_some());
        assert!(h.pipeline.preview_file(copied.id).is_none());
        // Still copyable again from the saved copy.
        h.pipeline.copy_again(copied.id).await.unwrap();
        assert_eq!(h.clipboard.images().len(), 2);
    }

    #[tokio::test]
    async fn shrinks_the_clipboard_image_but_saves_the_original() {
        let h = Harness::new();
        let mut config = h.pipeline.config();
        config.scale_percent = 50;
        h.pipeline.set_config(config);
        assert!(h.tick("A").await.is_empty());
        h.source
            .add(&path(SHOTS, "a.png"), tagged_png(1080, 2400, 1));
        h.tick("A").await;

        let image = &h.clipboard.images()[0];
        assert_eq!((image.width, image.height), (540, 1200));
        let copied = h.pipeline.history()[0].clone();
        assert_eq!((copied.width, copied.height), (540, 1200));
        let saved = image::open(h.save_dir.join("a.png")).unwrap();
        assert_eq!((saved.width(), saved.height()), (1080, 2400));

        // Copy again follows the current setting.
        let mut config = h.pipeline.config();
        config.scale_percent = 75;
        h.pipeline.set_config(config);
        h.pipeline.copy_again(copied.id).await.unwrap();
        let image = &h.clipboard.images()[1];
        assert_eq!((image.width, image.height), (810, 1800));
    }

    #[tokio::test]
    async fn a_pushed_screenshot_is_copied_like_a_watched_one() {
        let h = Harness::new();
        let pushed = SimulatedSource::new();
        pushed.add("/iphone/inbox/1/iPhone_1.png", tagged_png(4, 3, 42));
        let copied = h
            .pipeline
            .deliver(
                &pushed,
                "iphone",
                "Test iPhone",
                "/iphone/inbox/1/iPhone_1.png",
                Instant::now(),
            )
            .await
            .unwrap();
        assert_eq!(copied.device, "Test iPhone");
        assert_eq!(copied.file, "iPhone_1.png");
        assert_eq!(h.clipboard_tags(), [tag_pixel(42)]);
        assert_eq!(h.pipeline.history()[0].id, copied.id);
        assert_eq!(h.pipeline.status().last_copied, Some(copied.clone()));
        assert!(copied.local_path.is_some());
        assert!(h.temp_is_empty());
        // The Android phone's baseline isn't touched.
        h.add(&path(SHOTS, "old.png"), 1);
        assert!(h.tick("usb-1").await.is_empty());
    }

    #[tokio::test]
    async fn a_pushed_screenshot_is_dropped_while_paused_or_stopped() {
        let h = Harness::new();
        let pushed = SimulatedSource::new();
        pushed.add("/i/a.png", tagged_png(4, 3, 1));
        h.pipeline.set_paused(true);
        let r = h
            .pipeline
            .deliver(&pushed, "iphone", "iPhone", "/i/a.png", Instant::now())
            .await;
        assert_eq!(r.unwrap_err(), DeliverError::Paused);
        h.pipeline.set_paused(false);
        h.pipeline.stop().await;
        let r = h
            .pipeline
            .deliver(&pushed, "iphone", "iPhone", "/i/a.png", Instant::now())
            .await;
        assert_eq!(r.unwrap_err(), DeliverError::Stopped);
        assert!(h.clipboard.images().is_empty());
    }

    #[tokio::test]
    async fn a_pushed_screenshot_that_fails_is_reported_once() {
        let h = Harness::new();
        let pushed = SimulatedSource::new();
        pushed.add("/i/bad.png", b"not an image".to_vec());
        let r = h
            .pipeline
            .deliver(&pushed, "iphone", "iPhone", "/i/bad.png", Instant::now())
            .await;
        assert!(matches!(r, Err(DeliverError::Failed(_))));
        assert_eq!(h.errors().len(), 1);
        // A missing file is an error, not a panic.
        let r = h
            .pipeline
            .deliver(
                &pushed,
                "iphone",
                "iPhone",
                "/i/missing.png",
                Instant::now(),
            )
            .await;
        assert!(matches!(r, Err(DeliverError::Failed(_))));
        assert!(h.temp_is_empty());
    }

    #[test]
    fn events_serialize_in_camel_case() {
        let copied = ScreenshotCopied {
            id: 7,
            file: "a.png".into(),
            local_path: None,
            time: 1,
            device: "Pixel 8".into(),
            serial: "S".into(),
            width: 2,
            height: 3,
            latency_ms: 4,
            thumbnail: None,
        };
        let json = serde_json::to_value(PipelineStatus {
            paused: true,
            last_copied: Some(copied),
            last_error: None,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "paused": true,
                "lastCopied": {
                    "id": 7, "thumbnail": null,
                    "file": "a.png", "localPath": null, "time": 1, "device": "Pixel 8",
                    "serial": "S", "width": 2, "height": 3, "latencyMs": 4
                },
                "lastError": null
            })
        );
    }
}
