//! Update checks against GitHub Releases (FR-21): check shortly after
//! launch, then every 6 hours and when asked; offer a newer ShotHop in a
//! banner; download it when the user chooses **Update now**; install it
//! only when they choose **Restart now**.
//!
//! [`UpdateManager`] holds the logic and talks to an [`UpdateSource`];
//! the app uses [`TauriUpdates`] (`tauri-plugin-updater`, `latest.json` on
//! GitHub Releases, signature checked against the public key in
//! `tauri.conf.json`), tests use a fake. What the user chose ("Later",
//! "Skip this version") and which versions were announced are kept in
//! `updates.json`, so they survive a restart.

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::settings::JsonStore;

/// Event carrying the [`UpdateStatus`] whenever it changes.
pub const UPDATE_STATUS_EVENT: &str = "update-status";
/// Time between automatic checks.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How long "Later" hides the banner.
pub const LATER_FOR: Duration = Duration::from_secs(24 * 60 * 60);
/// Wait after launch before the first automatic check, so starting
/// ShotHop stays quick and quiet.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// How often the background task looks at the clock. The wall clock is
/// used (not a 6-hour timer) so a PC that sleeps still checks on time, and
/// a banner put off with "Later" comes back within this time once 24 hours
/// have passed.
pub const CLOCK_TICK: Duration = Duration::from_secs(15 * 60);
/// Longest wait for `latest.json`; a hung check would block downloads.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest time for downloading the installer (about 7 MB).
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Where the release page for a version is.
pub const RELEASES_URL: &str = "https://github.com/mrakiyaaa/shothop/releases/tag/v";
/// Store file for what the user chose about updates.
pub const UPDATES_FILE: &str = "updates.json";
/// Key of that state in [`UPDATES_FILE`].
pub const UPDATES_KEY: &str = "state";
/// A line of the release notes starting with this (any case) marks a critical
/// update.
pub const CRITICAL_MARKER: &str = "[critical]";
/// Shown when a critical update's notes give no reason.
pub const CRITICAL_FALLBACK: &str = "This update fixes an important problem.";
/// Longest reason line shown in the banner.
const REASON_MAX: usize = 200;

/// A newer version found by a check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    /// The release notes from `latest.json` (may be empty).
    pub notes: String,
    /// Set for a critical update: the one-line reason from the notes.
    pub critical: Option<String>,
}

impl UpdateInfo {
    pub fn new(version: impl Into<String>, notes: Option<String>) -> Self {
        let notes = notes.unwrap_or_default().trim().to_owned();
        Self {
            version: version.into(),
            critical: critical_reason(&notes),
            notes,
        }
    }
}

/// Whether `notes` mark a critical update, and if so the reason to show:
/// the text on the marker's line (without the marker), else the next
/// non-empty line, else [`CRITICAL_FALLBACK`].
pub fn critical_reason(notes: &str) -> Option<String> {
    let lines: Vec<&str> = notes.lines().collect();
    let at = lines
        .iter()
        // At the start of a line, after any heading, list or quote signs: the
        // notes also list commit subjects, which may only mention the marker.
        .position(|l| {
            l.trim_start_matches(['#', '-', '*', '>', ' ', '\t'])
                .to_lowercase()
                .starts_with(CRITICAL_MARKER)
        })?;
    let clean = |line: &str| -> String {
        let lower = line.to_lowercase();
        let mut text = line.to_owned();
        if let Some(start) = lower.find(CRITICAL_MARKER) {
            // The marker is ASCII, so byte offsets match in both strings.
            text.replace_range(start..start + CRITICAL_MARKER.len(), "");
        }
        text.trim()
            .trim_start_matches(['#', '-', '*', '>', ':', ' '])
            .trim_end_matches([':', ' '])
            .trim()
            .to_owned()
    };
    let reason = std::iter::once(clean(lines[at]))
        .chain(lines[at + 1..].iter().map(|l| clean(l)))
        .find(|l| !l.is_empty())
        .unwrap_or_else(|| CRITICAL_FALLBACK.to_owned());
    Some(if reason.chars().count() > REASON_MAX {
        reason.chars().take(REASON_MAX - 3).collect::<String>() + "..."
    } else {
        reason
    })
}

/// Whether `version` is a pre-release (`1.2.0-beta.1`). Pre-releases are
/// never offered: GitHub's `releases/latest` already skips them, this is a
/// second guard in case one is published without the pre-release tick.
pub fn is_prerelease(version: &str) -> bool {
    version.split('+').next().unwrap_or_default().contains('-')
}

/// What the updater is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateState {
    /// No check has finished yet (or the last automatic one failed quietly).
    Idle,
    Checking,
    UpToDate,
    /// A newer version can be downloaded; waits for the user.
    Available {
        update: UpdateInfo,
    },
    /// Downloading; `percent` is `None` when the size isn't known.
    Downloading {
        update: UpdateInfo,
        percent: Option<u8>,
    },
    /// Downloaded and the signature checked: waits for "Restart now".
    Ready {
        update: UpdateInfo,
    },
    /// The installer is starting; ShotHop closes and reopens.
    Installing {
        update: UpdateInfo,
    },
    /// Downloading or installing `update` failed; "Try again" downloads it again.
    Failed {
        update: UpdateInfo,
        message: String,
    },
    /// A check the user asked for failed (plain-English message).
    Error {
        message: String,
    },
}

impl UpdateState {
    /// The update this state is about, if any.
    pub fn update(&self) -> Option<&UpdateInfo> {
        match self {
            Self::Available { update }
            | Self::Downloading { update, .. }
            | Self::Ready { update }
            | Self::Installing { update }
            | Self::Failed { update, .. } => Some(update),
            _ => None,
        }
    }
}

/// Sent to the window as the `update-status` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    #[serde(flatten)]
    pub state: UpdateState,
    /// The banner is hidden: "Later" (for 24 hours) or "Skip this version"
    /// was chosen for the version on offer. Never set for a critical update.
    pub dismissed: bool,
    /// "Skip this version" was chosen for the version on offer: the tray
    /// doesn't mention it either.
    pub skipped: bool,
    /// Automatic checks are on (Settings).
    pub auto_check: bool,
}

impl UpdateStatus {
    /// The version the tray shows as "Update available", if any.
    pub fn waiting_version(&self) -> Option<&str> {
        match &self.state {
            UpdateState::Installing { .. } => None,
            state if !self.skipped => state.update().map(|u| u.version.as_str()),
            _ => None,
        }
    }
}

/// "Later" for one version, until a time (seconds since 1970).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Later {
    pub version: String,
    pub until: u64,
}

/// What's kept in [`UPDATES_FILE`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdatePrefs {
    /// The last version announced with a Windows notification.
    pub notified: Option<String>,
    /// "Skip this version".
    pub skipped: Option<String>,
    pub later: Option<Later>,
}

impl UpdatePrefs {
    /// Reads the stored value; anything unreadable gives the defaults.
    pub fn from_json(value: Option<serde_json::Value>) -> Self {
        value
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }
}

fn unix_secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Why an update step failed. Only the kind is logged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    #[error("network")]
    Network,
    #[error("signature")]
    Signature,
    #[error("install")]
    Install,
    #[error("other")]
    Other,
}

impl UpdateError {
    /// What the user reads.
    pub fn message(&self, step: Step) -> String {
        match (self, step) {
            (Self::Network, Step::Check) => {
                "Couldn't reach GitHub to check for updates. Check your internet connection and try again.".into()
            }
            (Self::Network, _) => {
                "The download stopped. Check your internet connection and try again.".into()
            }
            (Self::Signature, _) => {
                "The download's signature didn't match, so ShotHop won't install it.".into()
            }
            (_, Step::Check) => "Couldn't check for updates. Try again later.".into(),
            (_, Step::Download) => "The download didn't work. Try again.".into(),
            (_, Step::Install) => "Couldn't start the installer. Try again.".into(),
        }
    }
}

/// Which step failed, for the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Check,
    Download,
    Install,
}

/// Where updates come from.
pub trait UpdateSource: Send + Sync + 'static {
    /// The found update, kept until it's installed.
    type Pending: Send + 'static;

    /// Looks for a version newer than the running one.
    fn check(
        &self,
    ) -> impl Future<Output = Result<Option<(UpdateInfo, Self::Pending)>, UpdateError>> + Send;

    /// Downloads the installer and checks its signature. `progress` gets
    /// the bytes so far and the total, when known.
    fn download(
        &self,
        pending: &Self::Pending,
        progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> impl Future<Output = Result<Vec<u8>, UpdateError>> + Send;

    /// Runs the installer. On Windows this ends the process when it works.
    fn install(&self, pending: Self::Pending, bytes: Vec<u8>) -> Result<(), UpdateError>;
}

/// The result of [`UpdateManager::restart`] when it returns.
#[derive(Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    /// Nothing downloaded, or another step is running.
    NothingToDo,
    /// The installer couldn't start after ShotHop had stopped its work
    /// (adb, Wi-Fi): ShotHop should restart.
    FailedAfterShutdown,
    /// The installer was started (only seen where it doesn't end the process).
    Started,
}

struct Inner<P> {
    state: UpdateState,
    pending: Option<P>,
    /// The verified download, waiting for "Restart now".
    bytes: Option<Vec<u8>>,
    prefs: UpdatePrefs,
    last_check: Option<SystemTime>,
    /// The status last sent, so only changes are sent.
    sent: Option<UpdateStatus>,
}

type Clock = Box<dyn Fn() -> SystemTime + Send + Sync>;

/// Checks for updates, remembers what was found and what the user chose,
/// and downloads and installs on request.
pub struct UpdateManager<S: UpdateSource> {
    source: S,
    current_version: String,
    inner: Mutex<Inner<S::Pending>>,
    auto_check: AtomicBool,
    busy: tokio::sync::Mutex<()>,
    store: Box<dyn JsonStore>,
    clock: Clock,
    on_status: Box<dyn Fn(&UpdateStatus) + Send + Sync>,
    on_announce: Box<dyn Fn(&UpdateInfo) + Send + Sync>,
}

impl<S: UpdateSource> UpdateManager<S> {
    pub fn new(
        source: S,
        current_version: impl Into<String>,
        auto_check: bool,
        store: impl JsonStore,
        on_status: impl Fn(&UpdateStatus) + Send + Sync + 'static,
    ) -> Self {
        let prefs = match store.load() {
            Ok(value) => UpdatePrefs::from_json(value),
            Err(_) => {
                log::warn!("couldn't read the update choices; starting fresh");
                UpdatePrefs::default()
            }
        };
        Self {
            source,
            current_version: current_version.into(),
            inner: Mutex::new(Inner {
                state: UpdateState::Idle,
                pending: None,
                bytes: None,
                prefs,
                last_check: None,
                sent: None,
            }),
            auto_check: AtomicBool::new(auto_check),
            busy: tokio::sync::Mutex::new(()),
            store: Box::new(store),
            clock: Box::new(SystemTime::now),
            on_status: Box::new(on_status),
            on_announce: Box::new(|_| {}),
        }
    }

    /// Called once per new version found (never twice for a version, even
    /// across restarts): the app shows a Windows notification.
    pub fn on_announce(mut self, f: impl Fn(&UpdateInfo) + Send + Sync + 'static) -> Self {
        self.on_announce = Box::new(f);
        self
    }

    /// Replaces the wall clock (tests).
    pub fn with_clock(mut self, clock: impl Fn() -> SystemTime + Send + Sync + 'static) -> Self {
        self.clock = Box::new(clock);
        self
    }

    fn now(&self) -> SystemTime {
        (self.clock)()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<S::Pending>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn view(&self, inner: &Inner<S::Pending>) -> UpdateStatus {
        let (dismissed, skipped) = match &inner.state {
            UpdateState::Available { update } if update.critical.is_none() => {
                let prefs = &inner.prefs;
                let skipped = prefs.skipped.as_ref() == Some(&update.version);
                let later = prefs.later.as_ref().is_some_and(|l| {
                    l.version == update.version && unix_secs(self.now()) < l.until
                });
                (skipped || later, skipped)
            }
            _ => (false, false),
        };
        UpdateStatus {
            current_version: self.current_version.clone(),
            state: inner.state.clone(),
            dismissed,
            skipped,
            auto_check: self.auto_check.load(Ordering::SeqCst),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.view(&self.lock())
    }

    /// Sends the status if it changed since the last one sent.
    fn publish(&self) -> UpdateStatus {
        let (status, changed) = {
            let mut inner = self.lock();
            let status = self.view(&inner);
            let changed = inner.sent.as_ref() != Some(&status);
            if changed {
                inner.sent = Some(status.clone());
            }
            (status, changed)
        };
        if changed {
            (self.on_status)(&status);
        }
        status
    }

    fn set_state(&self, state: UpdateState) -> UpdateStatus {
        self.lock().state = state;
        self.publish()
    }

    fn save_prefs(&self, prefs: UpdatePrefs) {
        let value = serde_json::to_value(&prefs).unwrap_or(serde_json::Value::Null);
        if self.store.save(value).is_err() {
            log::warn!("couldn't save the update choices");
        }
    }

    /// Changes the stored choices and saves them.
    fn change_prefs(&self, change: impl FnOnce(&mut UpdatePrefs)) {
        let prefs = {
            let mut inner = self.lock();
            change(&mut inner.prefs);
            inner.prefs.clone()
        };
        self.save_prefs(prefs);
    }

    /// Turns automatic checks on or off.
    pub fn set_auto_check(&self, enabled: bool) {
        self.auto_check.store(enabled, Ordering::SeqCst);
        self.publish();
    }

    /// The version on offer, if it may be put off (not critical).
    fn dismissable(&self) -> Option<String> {
        match &self.lock().state {
            UpdateState::Available { update } if update.critical.is_none() => {
                Some(update.version.clone())
            }
            _ => None,
        }
    }

    /// "Later": hides the banner for the version on offer for 24 hours (a
    /// newer version shows at once). Does nothing for a critical update.
    pub fn later(&self) -> UpdateStatus {
        if let Some(version) = self.dismissable() {
            let until = unix_secs(self.now()).saturating_add(LATER_FOR.as_secs());
            self.change_prefs(|p| p.later = Some(Later { version, until }));
        }
        self.publish()
    }

    /// "Skip this version": no banner, tray item or notification for the
    /// version on offer; the next version shows again. Does nothing for a
    /// critical update.
    pub fn skip(&self) -> UpdateStatus {
        if let Some(version) = self.dismissable() {
            self.change_prefs(|p| {
                p.skipped = Some(version);
                p.later = None;
            });
        }
        self.publish()
    }

    /// Re-sends the status if time changed it (a "Later" ran out).
    pub fn refresh(&self) -> UpdateStatus {
        self.publish()
    }

    /// Checks for an update. `manual` checks (the user asked) show errors;
    /// automatic ones fail quietly, since being offline is normal. A check
    /// never replaces an update that's downloading or downloaded.
    pub async fn check(&self, manual: bool) -> UpdateStatus {
        let Ok(_busy) = self.busy.try_lock() else {
            // A check or download is already running; its result will be sent.
            return self.status();
        };
        let before = self.lock().state.clone();
        if matches!(
            before,
            UpdateState::Ready { .. } | UpdateState::Installing { .. }
        ) {
            return self.status();
        }
        if manual {
            // Automatic checks run unseen: the banner doesn't flicker.
            self.set_state(UpdateState::Checking);
        }
        let result = self.source.check().await;
        self.lock().last_check = Some(self.now());
        let result = match result {
            Ok(Some((update, _))) if is_prerelease(&update.version) => {
                log::info!("ignoring pre-release {}", update.version);
                Ok(None)
            }
            other => other,
        };
        match result {
            Ok(Some((update, pending))) => {
                log::info!("ShotHop {} is available", update.version);
                let announce = {
                    let mut inner = self.lock();
                    inner.pending = Some(pending);
                    inner.bytes = None;
                    inner.state = UpdateState::Available {
                        update: update.clone(),
                    };
                    let prefs = &inner.prefs;
                    let new = prefs.notified.as_ref() != Some(&update.version);
                    let skipped = update.critical.is_none()
                        && prefs.skipped.as_ref() == Some(&update.version);
                    new && !skipped
                };
                if announce {
                    self.change_prefs(|p| p.notified = Some(update.version.clone()));
                    (self.on_announce)(&update);
                }
                self.publish()
            }
            Ok(None) => {
                {
                    let mut inner = self.lock();
                    inner.pending = None;
                    inner.bytes = None;
                }
                self.set_state(UpdateState::UpToDate)
            }
            Err(e) => {
                log::warn!("couldn't check for updates: {e}");
                let has_update = matches!(
                    before,
                    UpdateState::Available { .. } | UpdateState::Failed { .. }
                );
                if has_update {
                    // Keep offering the update found earlier.
                    self.set_state(before)
                } else if manual {
                    self.set_state(UpdateState::Error {
                        message: e.message(Step::Check),
                    })
                } else if before == UpdateState::UpToDate {
                    self.set_state(before)
                } else {
                    self.set_state(UpdateState::Idle)
                }
            }
        }
    }

    /// "Update now" (or "Try again"): downloads the update on offer and
    /// checks its signature. Installs nothing: when it works the state is
    /// `Ready`, waiting for "Restart now".
    pub async fn download(&self) -> UpdateStatus {
        // Waits for a check that's running (an automatic one may have just
        // started), so the click isn't lost; a second click while
        // downloading finds the state changed and does nothing.
        let _busy = self.busy.lock().await;
        let (update, pending) = {
            let mut inner = self.lock();
            let update = match &inner.state {
                UpdateState::Available { update } | UpdateState::Failed { update, .. } => {
                    update.clone()
                }
                _ => return self.view(&inner),
            };
            let Some(pending) = inner.pending.take() else {
                return self.view(&inner);
            };
            (update, pending)
        };
        log::info!("downloading ShotHop {}", update.version);
        self.set_state(UpdateState::Downloading {
            update: update.clone(),
            percent: None,
        });
        let mut last_percent: Option<u8> = None;
        let result = self
            .source
            .download(&pending, |done, total| {
                let percent = download_percent(done, total);
                if percent.is_some() && percent != last_percent {
                    last_percent = percent;
                    self.set_state(UpdateState::Downloading {
                        update: update.clone(),
                        percent,
                    });
                }
            })
            .await;
        let state = match result {
            Ok(bytes) => {
                log::info!(
                    "ShotHop {} downloaded and its signature checked",
                    update.version
                );
                self.lock().bytes = Some(bytes);
                UpdateState::Ready { update }
            }
            Err(e) => {
                log::warn!("couldn't download the update: {e}");
                UpdateState::Failed {
                    message: e.message(Step::Download),
                    update,
                }
            }
        };
        self.lock().pending = Some(pending);
        self.set_state(state)
    }

    /// "Restart now": installs the downloaded update. `before_install` runs
    /// first and must stop everything that holds files in the install
    /// folder (the adb server). Nothing happens unless an update is `Ready`.
    pub async fn restart<F: Future<Output = ()> + Send>(
        &self,
        before_install: F,
    ) -> InstallOutcome {
        let Ok(_busy) = self.busy.try_lock() else {
            return InstallOutcome::NothingToDo;
        };
        let (update, pending, bytes) = {
            let mut inner = self.lock();
            let UpdateState::Ready { update } = inner.state.clone() else {
                return InstallOutcome::NothingToDo;
            };
            let (Some(pending), Some(bytes)) = (inner.pending.take(), inner.bytes.take()) else {
                return InstallOutcome::NothingToDo;
            };
            (update, pending, bytes)
        };
        self.set_state(UpdateState::Installing {
            update: update.clone(),
        });
        log::info!("installing ShotHop {}", update.version);
        before_install.await;
        match self.source.install(pending, bytes) {
            Ok(()) => InstallOutcome::Started,
            Err(e) => {
                log::warn!("couldn't start the update installer: {e}");
                self.set_state(UpdateState::Failed {
                    message: e.message(Step::Install),
                    update,
                });
                InstallOutcome::FailedAfterShutdown
            }
        }
    }

    /// Checks after `first_delay`, then whenever [`CHECK_EVERY`] has passed
    /// since the last check, while automatic checks are on. Looks every
    /// `tick`. Never returns.
    pub async fn run(&self, first_delay: Duration, tick: Duration) {
        tokio::time::sleep(first_delay).await;
        loop {
            let last = self.lock().last_check;
            if self.auto_check.load(Ordering::SeqCst) && check_due(last, self.now()) {
                self.check(false).await;
            }
            self.refresh();
            tokio::time::sleep(tick).await;
        }
    }
}

/// Whether an automatic check is due: never checked, [`CHECK_EVERY`] has
/// passed, or the clock went backwards.
pub fn check_due(last: Option<SystemTime>, now: SystemTime) -> bool {
    match last {
        None => true,
        Some(last) => match now.duration_since(last) {
            Ok(elapsed) => elapsed >= CHECK_EVERY,
            Err(_) => true,
        },
    }
}

/// Download progress in whole percent, if the size is known.
pub fn download_percent(done: u64, total: Option<u64>) -> Option<u8> {
    match total {
        Some(total) if total > 0 => Some((done.min(total).saturating_mul(100) / total) as u8),
        _ => None,
    }
}

/// The release page for `version`.
pub fn release_url(version: &str) -> String {
    format!("{RELEASES_URL}{version}")
}

/// Updates from GitHub Releases through `tauri-plugin-updater`.
pub struct TauriUpdates<R: tauri::Runtime> {
    app: tauri::AppHandle<R>,
}

impl<R: tauri::Runtime> TauriUpdates<R> {
    pub fn new(app: tauri::AppHandle<R>) -> Self {
        Self { app }
    }
}

fn plugin_error(e: &tauri_plugin_updater::Error) -> UpdateError {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Reqwest(_) | E::Network(_) => UpdateError::Network,
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::MissingSignedVersion
        | E::SignedVersionMismatch { .. } => UpdateError::Signature,
        _ => UpdateError::Other,
    }
}

impl<R: tauri::Runtime> UpdateSource for TauriUpdates<R> {
    type Pending = tauri_plugin_updater::Update;

    async fn check(&self) -> Result<Option<(UpdateInfo, Self::Pending)>, UpdateError> {
        use tauri_plugin_updater::UpdaterExt;
        let updater = self
            .app
            .updater_builder()
            .timeout(CHECK_TIMEOUT)
            .build()
            .map_err(|e| plugin_error(&e))?;
        let found = updater.check().await.map_err(|e| plugin_error(&e))?;
        Ok(found.map(|mut update| {
            // The timeout covers a whole request: give the download longer.
            update.timeout = Some(DOWNLOAD_TIMEOUT);
            let info = UpdateInfo::new(update.version.clone(), update.body.clone());
            (info, update)
        }))
    }

    async fn download(
        &self,
        pending: &Self::Pending,
        mut progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> Result<Vec<u8>, UpdateError> {
        let mut done: u64 = 0;
        // `download` checks the signature (and the signed version) before
        // returning the bytes.
        pending
            .download(
                |chunk, total| {
                    done = done.saturating_add(chunk as u64);
                    progress(done, total);
                },
                || {},
            )
            .await
            .map_err(|e| plugin_error(&e))
    }

    fn install(&self, pending: Self::Pending, bytes: Vec<u8>) -> Result<(), UpdateError> {
        pending.install(bytes).map_err(|e| match plugin_error(&e) {
            UpdateError::Other => UpdateError::Install,
            other => other,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, AtomicUsize};

    use serde_json::json;

    use super::*;
    use crate::settings::MemoryJsonStore;

    /// What a fake check returns: a version and its notes.
    type Found = Option<(&'static str, &'static str)>;

    #[derive(Default)]
    struct Fake {
        /// What each check returns, in order; then "up to date".
        checks: Mutex<Vec<Result<Found, UpdateError>>>,
        /// What each download returns, in order; then success.
        downloads: Mutex<Vec<Result<Vec<u8>, UpdateError>>>,
        install: Mutex<Option<Result<(), UpdateError>>>,
        installed: Mutex<Vec<(String, Vec<u8>)>>,
        check_calls: AtomicUsize,
        /// How long each check takes (tokio time).
        check_delay: Mutex<Duration>,
    }

    impl UpdateSource for Arc<Fake> {
        type Pending = String;

        async fn check(&self) -> Result<Option<(UpdateInfo, String)>, UpdateError> {
            self.check_calls.fetch_add(1, Ordering::SeqCst);
            let delay = *self.check_delay.lock().unwrap();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let mut checks = self.checks.lock().unwrap();
            let next = if checks.is_empty() {
                Ok(None)
            } else {
                checks.remove(0)
            };
            next.map(|found| {
                found.map(|(v, notes)| (UpdateInfo::new(v, Some(notes.into())), v.to_string()))
            })
        }

        async fn download(
            &self,
            _pending: &String,
            mut progress: impl FnMut(u64, Option<u64>) + Send,
        ) -> Result<Vec<u8>, UpdateError> {
            for done in [0, 25, 50, 50, 100] {
                progress(done, Some(100));
            }
            let mut downloads = self.downloads.lock().unwrap();
            if downloads.is_empty() {
                Ok(vec![1, 2, 3])
            } else {
                downloads.remove(0)
            }
        }

        fn install(&self, pending: String, bytes: Vec<u8>) -> Result<(), UpdateError> {
            self.installed.lock().unwrap().push((pending, bytes));
            self.install.lock().unwrap().take().unwrap_or(Ok(()))
        }
    }

    type Events = Arc<Mutex<Vec<UpdateStatus>>>;
    type Announced = Arc<Mutex<Vec<String>>>;

    /// A settable wall clock, in seconds.
    #[derive(Clone)]
    struct TestClock(Arc<AtomicU64>);

    impl TestClock {
        fn new() -> Self {
            Self(Arc::new(AtomicU64::new(1_800_000_000)))
        }
        fn advance(&self, d: Duration) {
            self.0.fetch_add(d.as_secs(), Ordering::SeqCst);
        }
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
        }
    }

    struct Harness {
        m: UpdateManager<Arc<Fake>>,
        events: Events,
        announced: Announced,
        clock: TestClock,
        store: MemoryJsonStore,
    }

    fn harness_with(fake: &Arc<Fake>, store: MemoryJsonStore, clock: TestClock) -> Harness {
        let events: Events = Arc::default();
        let announced: Announced = Arc::default();
        let sink = events.clone();
        let heard = announced.clone();
        let c = clock.clone();
        let m = UpdateManager::new(fake.clone(), "0.1.0", true, store.clone(), move |s| {
            sink.lock().unwrap().push(s.clone())
        })
        .on_announce(move |u| heard.lock().unwrap().push(u.version.clone()))
        .with_clock(move || c.now());
        Harness {
            m,
            events,
            announced,
            clock,
            store,
        }
    }

    fn harness(fake: &Arc<Fake>) -> Harness {
        harness_with(fake, MemoryJsonStore::default(), TestClock::new())
    }

    fn fake_with(checks: Vec<Result<Found, UpdateError>>) -> Arc<Fake> {
        let fake = Arc::new(Fake::default());
        *fake.checks.lock().unwrap() = checks;
        fake
    }

    fn found(v: &'static str) -> Result<Found, UpdateError> {
        Ok(Some((v, "- Faster copies")))
    }

    fn states(events: &Events) -> Vec<&'static str> {
        events
            .lock()
            .unwrap()
            .iter()
            .map(|s| match s.state {
                UpdateState::Idle => "idle",
                UpdateState::Checking => "checking",
                UpdateState::UpToDate => "upToDate",
                UpdateState::Available { .. } => "available",
                UpdateState::Downloading { .. } => "downloading",
                UpdateState::Ready { .. } => "ready",
                UpdateState::Installing { .. } => "installing",
                UpdateState::Failed { .. } => "failed",
                UpdateState::Error { .. } => "error",
            })
            .collect()
    }

    #[tokio::test]
    async fn a_newer_version_is_offered_with_its_notes_and_nothing_is_downloaded() {
        let fake = fake_with(vec![found("0.2.0"), found("0.2.0")]);
        let h = harness(&fake);
        let status = h.m.check(false).await;
        let UpdateState::Available { update } = &status.state else {
            panic!("expected an update: {status:?}");
        };
        assert_eq!(update.version, "0.2.0");
        assert_eq!(update.notes, "- Faster copies");
        assert_eq!(update.critical, None);
        assert_eq!(status.current_version, "0.1.0");
        assert!(!status.dismissed && !status.skipped);
        assert_eq!(status.waiting_version(), Some("0.2.0"));
        assert!(fake.installed.lock().unwrap().is_empty());
        assert_eq!(
            states(&h.events),
            ["available"],
            "an automatic check runs unseen"
        );
        h.m.check(true).await;
        assert_eq!(states(&h.events), ["available", "checking", "available"]);
    }

    #[tokio::test]
    async fn no_update_means_up_to_date() {
        let fake = fake_with(vec![Ok(None)]);
        let h = harness(&fake);
        let status = h.m.check(true).await;
        assert_eq!(status.state, UpdateState::UpToDate);
        assert_eq!(status.waiting_version(), None);
    }

    #[tokio::test]
    async fn pre_releases_are_never_offered() {
        let fake = fake_with(vec![found("0.2.0-beta.1"), found("0.2.0+build-7")]);
        let h = harness(&fake);
        assert_eq!(h.m.check(false).await.state, UpdateState::UpToDate);
        assert!(h.announced.lock().unwrap().is_empty());
        // Build metadata with a dash isn't a pre-release.
        assert!(matches!(
            h.m.check(false).await.state,
            UpdateState::Available { .. }
        ));
    }

    #[test]
    fn pre_release_versions_are_recognised() {
        assert!(is_prerelease("1.0.0-beta.1"));
        assert!(is_prerelease("1.0.0-rc.1+abc"));
        assert!(!is_prerelease("1.0.0"));
        assert!(!is_prerelease("1.0.0+build-1"));
    }

    #[tokio::test]
    async fn a_failed_automatic_check_stays_quiet_and_a_manual_one_explains() {
        let fake = fake_with(vec![Err(UpdateError::Network), Err(UpdateError::Network)]);
        let h = harness(&fake);
        assert_eq!(h.m.check(false).await.state, UpdateState::Idle);
        assert!(h.announced.lock().unwrap().is_empty());
        let UpdateState::Error { message } = h.m.check(true).await.state else {
            panic!("expected an error");
        };
        assert!(message.contains("internet connection"), "{message}");
    }

    #[tokio::test]
    async fn a_failed_check_keeps_an_update_found_earlier() {
        let fake = fake_with(vec![
            found("0.2.0"),
            Err(UpdateError::Network),
            Err(UpdateError::Network),
        ]);
        let h = harness(&fake);
        h.m.check(false).await;
        assert!(matches!(
            h.m.check(false).await.state,
            UpdateState::Available { .. }
        ));
        assert!(matches!(
            h.m.check(true).await.state,
            UpdateState::Available { .. }
        ));
        // ...and it can still be downloaded.
        assert!(matches!(
            h.m.download().await.state,
            UpdateState::Ready { .. }
        ));
    }

    #[tokio::test]
    async fn update_now_downloads_then_waits_for_restart_now() {
        let fake = fake_with(vec![found("0.2.0")]);
        let h = harness(&fake);
        h.m.check(true).await;
        let status = h.m.download().await;
        assert!(matches!(status.state, UpdateState::Ready { .. }));
        assert!(
            fake.installed.lock().unwrap().is_empty(),
            "never installs without Restart now"
        );
        let percents: Vec<_> = h
            .events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|s| match &s.state {
                UpdateState::Downloading { percent, .. } => Some(*percent),
                _ => None,
            })
            .collect();
        // Each percent once, in order.
        assert_eq!(percents, vec![None, Some(0), Some(25), Some(50), Some(100)]);
        // A check while it waits doesn't throw the download away.
        assert!(matches!(
            h.m.check(false).await.state,
            UpdateState::Ready { .. }
        ));
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1);
        assert_eq!(status.waiting_version(), Some("0.2.0"));
    }

    #[tokio::test]
    async fn restart_now_shuts_down_then_runs_the_installer() {
        let fake = fake_with(vec![found("0.2.0")]);
        let h = harness(&fake);
        h.m.check(true).await;
        // Nothing to install before the download.
        assert_eq!(h.m.restart(async {}).await, InstallOutcome::NothingToDo);
        h.m.download().await;
        let shut_down = Arc::new(AtomicBool::new(false));
        let flag = shut_down.clone();
        let fake_for_hook = fake.clone();
        let outcome =
            h.m.restart(async move {
                // The installer hasn't run yet when ShotHop stops its work.
                assert!(fake_for_hook.installed.lock().unwrap().is_empty());
                flag.store(true, Ordering::SeqCst);
            })
            .await;
        assert_eq!(outcome, InstallOutcome::Started);
        assert!(shut_down.load(Ordering::SeqCst));
        assert_eq!(
            *fake.installed.lock().unwrap(),
            vec![("0.2.0".to_string(), vec![1, 2, 3])]
        );
        let status = h.m.status();
        assert!(matches!(status.state, UpdateState::Installing { .. }));
        assert_eq!(status.waiting_version(), None);
    }

    #[tokio::test]
    async fn a_failed_download_explains_and_try_again_works() {
        let fake = fake_with(vec![found("0.2.0")]);
        *fake.downloads.lock().unwrap() =
            vec![Err(UpdateError::Signature), Err(UpdateError::Network)];
        let h = harness(&fake);
        h.m.check(true).await;
        let UpdateState::Failed { update, message } = h.m.download().await.state else {
            panic!("expected a failure");
        };
        assert_eq!(update.version, "0.2.0");
        assert!(message.contains("signature"), "{message}");
        assert!(fake.installed.lock().unwrap().is_empty());
        let UpdateState::Failed { message, .. } = h.m.download().await.state else {
            panic!("expected a failure");
        };
        assert!(message.contains("internet connection"), "{message}");
        // Try again.
        assert!(matches!(
            h.m.download().await.state,
            UpdateState::Ready { .. }
        ));
        assert_eq!(h.m.restart(async {}).await, InstallOutcome::Started);
    }

    #[tokio::test(start_paused = true)]
    async fn update_now_during_an_automatic_check_waits_for_it() {
        let fake = fake_with(vec![found("0.2.0"), found("0.2.0")]);
        let h = harness(&fake);
        h.m.check(false).await;
        *fake.check_delay.lock().unwrap() = Duration::from_secs(5);
        let (_, status) = tokio::join!(h.m.check(false), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            h.m.download().await
        });
        assert!(
            matches!(status.state, UpdateState::Ready { .. }),
            "{status:?}"
        );
    }

    #[tokio::test]
    async fn an_installer_that_fails_to_start_asks_for_a_restart() {
        let fake = fake_with(vec![found("0.2.0")]);
        *fake.install.lock().unwrap() = Some(Err(UpdateError::Install));
        let h = harness(&fake);
        h.m.check(true).await;
        h.m.download().await;
        assert_eq!(
            h.m.restart(async {}).await,
            InstallOutcome::FailedAfterShutdown
        );
        assert!(matches!(h.m.status().state, UpdateState::Failed { .. }));
    }

    #[tokio::test]
    async fn download_without_an_update_does_nothing() {
        let fake = fake_with(vec![Ok(None)]);
        let h = harness(&fake);
        assert_eq!(h.m.download().await.state, UpdateState::Idle);
        h.m.check(true).await;
        assert_eq!(h.m.download().await.state, UpdateState::UpToDate);
        assert_eq!(h.m.restart(async {}).await, InstallOutcome::NothingToDo);
        assert!(fake.installed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn later_hides_the_banner_for_24_hours() {
        let fake = fake_with(vec![found("0.2.0"), found("0.2.0")]);
        let h = harness(&fake);
        h.m.check(false).await;
        let status = h.m.later();
        assert!(status.dismissed);
        assert!(!status.skipped, "the tray still offers it");
        assert_eq!(status.waiting_version(), Some("0.2.0"));
        h.clock.advance(Duration::from_secs(23 * 60 * 60));
        assert!(h.m.check(false).await.dismissed, "still hidden after 23 h");
        h.clock.advance(Duration::from_secs(60 * 60));
        let before = h.events.lock().unwrap().len();
        // The background task's tick shows it again without a new check.
        let status = h.m.refresh();
        assert!(!status.dismissed, "back after 24 h");
        assert_eq!(h.events.lock().unwrap().len(), before + 1);
    }

    #[tokio::test]
    async fn later_is_kept_across_restarts() {
        let fake = fake_with(vec![found("0.2.0")]);
        let h = harness(&fake);
        h.m.check(false).await;
        h.m.later();
        // A new run of the app with the same store.
        let fake2 = fake_with(vec![found("0.2.0")]);
        let h2 = harness_with(&fake2, h.store.clone(), h.clock.clone());
        assert!(h2.m.check(false).await.dismissed);
    }

    #[tokio::test]
    async fn a_newer_version_shows_even_after_later() {
        let fake = fake_with(vec![found("0.2.0"), found("0.3.0")]);
        let h = harness(&fake);
        h.m.check(false).await;
        assert!(h.m.later().dismissed);
        let status = h.m.check(false).await;
        assert_eq!(status.state.update().unwrap().version, "0.3.0");
        assert!(!status.dismissed);
    }

    #[tokio::test]
    async fn skip_this_version_hides_it_until_the_next_one() {
        let fake = fake_with(vec![found("0.2.0"), found("0.2.0"), found("0.3.0")]);
        let h = harness(&fake);
        h.m.check(false).await;
        let status = h.m.skip();
        assert!(status.dismissed && status.skipped);
        assert_eq!(status.waiting_version(), None, "the tray doesn't offer it");
        h.clock.advance(Duration::from_secs(30 * 24 * 60 * 60));
        assert!(h.m.check(false).await.skipped, "skipped for good");
        let status = h.m.check(false).await;
        assert_eq!(status.state.update().unwrap().version, "0.3.0");
        assert!(!status.dismissed && !status.skipped);
        assert_eq!(
            h.store.value().unwrap()["skipped"],
            json!("0.2.0"),
            "kept in updates.json"
        );
    }

    #[tokio::test]
    async fn one_notification_per_version_even_across_restarts() {
        let fake = fake_with(vec![found("0.2.0"), found("0.2.0"), found("0.3.0")]);
        let h = harness(&fake);
        for _ in 0..3 {
            h.m.check(false).await;
        }
        assert_eq!(*h.announced.lock().unwrap(), ["0.2.0", "0.3.0"]);
        let fake2 = fake_with(vec![found("0.3.0")]);
        let h2 = harness_with(&fake2, h.store.clone(), h.clock.clone());
        h2.m.check(false).await;
        assert!(h2.announced.lock().unwrap().is_empty(), "never repeated");
    }

    #[tokio::test]
    async fn a_skipped_version_is_not_announced() {
        let store = MemoryJsonStore::new(Some(json!({ "skipped": "0.2.0" })));
        let fake = fake_with(vec![found("0.2.0")]);
        let h = harness_with(&fake, store, TestClock::new());
        assert!(h.m.check(false).await.dismissed);
        assert!(h.announced.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_critical_update_cant_be_put_off() {
        let store = MemoryJsonStore::new(Some(json!({
            "skipped": "0.2.0",
            "later": { "version": "0.2.0", "until": u64::MAX }
        })));
        let fake = Arc::new(Fake::default());
        *fake.checks.lock().unwrap() = vec![Ok(Some((
            "0.2.0",
            "## ShotHop 0.2.0\n[critical] Fixes screenshots being copied to the wrong phone.\n- other",
        )))];
        let h = harness_with(&fake, store, TestClock::new());
        let status = h.m.check(false).await;
        assert_eq!(
            status.state.update().unwrap().critical.as_deref(),
            Some("Fixes screenshots being copied to the wrong phone.")
        );
        assert!(!status.dismissed, "earlier choices don't hide it");
        assert_eq!(*h.announced.lock().unwrap(), ["0.2.0"]);
        assert!(!h.m.later().dismissed, "Later does nothing");
        assert!(!h.m.skip().dismissed, "Skip does nothing");
        assert_eq!(h.m.status().waiting_version(), Some("0.2.0"));
    }

    #[test]
    fn a_change_that_only_mentions_the_marker_isnt_critical() {
        // latest.json's notes list the commit subjects. This one made the
        // first 1.0.0 draft a critical update.
        let notes = "First stable release.\n\nChanges:\n\
            - feat(release): release notes in latest.json, [critical] from the tag message\n\
            - docs: how to mark a release [critical]";
        assert_eq!(critical_reason(notes), None);
        assert_eq!(
            critical_reason("Mentions [critical] first.\n**[critical]** Stops a crash").as_deref(),
            Some("Stops a crash")
        );
    }

    #[test]
    fn the_critical_reason_comes_from_the_notes() {
        assert_eq!(critical_reason("- Faster copies"), None);
        assert_eq!(
            critical_reason("Intro\n- [CRITICAL]: Stops a crash on start").as_deref(),
            Some("Stops a crash on start")
        );
        assert_eq!(
            critical_reason("[critical]\n\nFixes a security problem in Wi-Fi pairing.\nMore")
                .as_deref(),
            Some("Fixes a security problem in Wi-Fi pairing.")
        );
        assert_eq!(
            critical_reason("[critical]").as_deref(),
            Some(CRITICAL_FALLBACK)
        );
        let long = format!("[critical] {}", "a".repeat(500));
        assert_eq!(critical_reason(&long).unwrap().chars().count(), REASON_MAX);
    }

    #[test]
    fn unreadable_choices_give_the_defaults() {
        assert_eq!(UpdatePrefs::from_json(None), UpdatePrefs::default());
        assert_eq!(
            UpdatePrefs::from_json(Some(json!("garbage"))),
            UpdatePrefs::default()
        );
        assert_eq!(
            UpdatePrefs::from_json(Some(json!({ "notified": "1.0.0", "extra": 1 }))).notified,
            Some("1.0.0".into())
        );
    }

    #[tokio::test]
    async fn a_store_that_cant_save_doesnt_stop_updates() {
        let store = MemoryJsonStore::default();
        store.fail_saves(true);
        let fake = fake_with(vec![found("0.2.0")]);
        let h = harness_with(&fake, store, TestClock::new());
        h.m.check(false).await;
        assert!(h.m.later().dismissed, "hidden for this run at least");
    }

    #[tokio::test]
    async fn auto_check_switch_is_reported_once() {
        let fake = fake_with(vec![]);
        let h = harness(&fake);
        h.m.refresh();
        h.m.set_auto_check(false);
        h.m.set_auto_check(false);
        assert!(!h.m.status().auto_check);
        assert_eq!(h.events.lock().unwrap().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn run_checks_after_the_start_delay_then_every_6_hours() {
        let fake = fake_with(vec![]);
        let h = harness(&fake);
        let clock = h.clock.clone();
        let m = Arc::new(h.m);
        let runner = m.clone();
        let task = tokio::spawn(async move {
            runner
                .run(Duration::from_secs(10), Duration::from_secs(60))
                .await
        });
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 0);
        tokio::time::sleep(Duration::from_secs(10)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1, "start-up check");
        // Five hours later: no new check.
        clock.advance(Duration::from_secs(5 * 60 * 60));
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1);
        // Six hours after the first: checked again at the next tick.
        clock.advance(Duration::from_secs(60 * 60));
        tokio::time::sleep(Duration::from_secs(61)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 2);
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn run_skips_checks_while_automatic_checks_are_off() {
        let fake = fake_with(vec![]);
        let h = harness(&fake);
        h.m.set_auto_check(false);
        let m = Arc::new(h.m);
        let runner = m.clone();
        let task = tokio::spawn(async move {
            runner
                .run(Duration::from_secs(1), Duration::from_secs(60))
                .await
        });
        tokio::time::sleep(Duration::from_secs(300)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 0);
        m.set_auto_check(true);
        tokio::time::sleep(Duration::from_secs(61)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1);
        task.abort();
    }

    #[test]
    fn a_check_is_due_every_6_hours_or_when_the_clock_goes_back() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000);
        assert!(check_due(None, now));
        assert!(!check_due(Some(now - Duration::from_secs(5 * 3600)), now));
        assert!(check_due(Some(now - CHECK_EVERY), now));
        assert!(check_due(Some(now + Duration::from_secs(60)), now));
    }

    #[test]
    fn percent_is_whole_and_capped() {
        assert_eq!(download_percent(0, Some(200)), Some(0));
        assert_eq!(download_percent(199, Some(200)), Some(99));
        assert_eq!(download_percent(300, Some(200)), Some(100));
        assert_eq!(download_percent(10, None), None);
        assert_eq!(download_percent(10, Some(0)), None);
    }

    #[test]
    fn status_serializes_for_the_window() {
        let fake = fake_with(vec![]);
        let h = harness(&fake);
        let json = serde_json::to_value(h.m.status()).unwrap();
        assert_eq!(
            json,
            json!({
                "currentVersion": "0.1.0",
                "state": "idle",
                "dismissed": false,
                "skipped": false,
                "autoCheck": true
            })
        );
        let json = serde_json::to_value(UpdateState::Failed {
            update: UpdateInfo::new("0.2.0", Some("[critical] Fix".into())),
            message: "x".into(),
        })
        .unwrap();
        assert_eq!(
            json,
            json!({
                "state": "failed",
                "update": { "version": "0.2.0", "notes": "[critical] Fix", "critical": "Fix" },
                "message": "x"
            })
        );
    }

    #[test]
    fn release_url_points_at_the_tag() {
        assert_eq!(
            release_url("0.2.0"),
            "https://github.com/mrakiyaaa/shothop/releases/tag/v0.2.0"
        );
    }
}
