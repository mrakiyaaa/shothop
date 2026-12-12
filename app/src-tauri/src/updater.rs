//! Update checks against GitHub Releases (FR-21): check shortly after
//! launch and then once a day, tell the window when a newer ShotHop is
//! out, and install only after the user agrees.
//!
//! [`UpdateManager`] holds the logic and talks to an [`UpdateSource`];
//! the app uses [`TauriUpdates`] (`tauri-plugin-updater`, `latest.json` on
//! GitHub Releases, signature checked against the public key in
//! `tauri.conf.json`), tests use a fake.

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde::Serialize;

/// Event carrying the [`UpdateStatus`] whenever it changes.
pub const UPDATE_STATUS_EVENT: &str = "update-status";
/// Time between automatic checks.
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// Wait after launch before the first automatic check, so starting
/// ShotHop stays quick and quiet.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// How often the background task looks at the clock. The wall clock is
/// used (not a 24-hour timer) so a PC that sleeps overnight still checks
/// once a day.
pub const CLOCK_TICK: Duration = Duration::from_secs(15 * 60);
/// Where the release notes for a version are.
pub const RELEASES_URL: &str = "https://github.com/mrakiyaaa/shothop/releases/tag/v";

/// A newer version found by a check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
}

/// What the updater is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateState {
    /// No check has finished yet (or the last automatic one failed quietly).
    Idle,
    Checking,
    UpToDate,
    /// A newer version can be installed; waits for the user.
    Available {
        update: UpdateInfo,
    },
    /// Downloading; `percent` is `None` when the size isn't known.
    Downloading {
        update: UpdateInfo,
        percent: Option<u8>,
    },
    /// The installer is starting; ShotHop closes and reopens.
    Installing {
        update: UpdateInfo,
    },
    /// A plain-English message for the user.
    Error {
        message: String,
    },
}

/// Sent to the window as the `update-status` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    #[serde(flatten)]
    pub state: UpdateState,
    /// The user chose "Later" for the version that's available: don't show
    /// the banner again this session (Settings still offers it).
    pub dismissed: bool,
    /// Automatic checks are on (Settings).
    pub auto_check: bool,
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
                "The update's signature didn't match, so ShotHop didn't install it. Try again later."
                    .into()
            }
            (_, Step::Check) => "Couldn't check for updates. Try again later.".into(),
            _ => {
                "Couldn't install the update. Try again, or download ShotHop again from its website."
                    .into()
            }
        }
    }
}

/// Which step failed, for the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Check,
    Install,
}

/// Where updates come from.
pub trait UpdateSource: Send + Sync + 'static {
    /// The found update, kept until the user agrees to install it.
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

/// The result of [`UpdateManager::install`] when it returns.
#[derive(Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    /// Nothing to install, or another install is running.
    NothingToDo,
    /// The step before installing failed; ShotHop is still running normally.
    Failed,
    /// The installer couldn't start after ShotHop had stopped its work
    /// (adb, Wi-Fi): ShotHop should restart.
    FailedAfterShutdown,
    /// The installer was started (only seen where it doesn't end the process).
    Started,
}

struct Inner<P> {
    state: UpdateState,
    pending: Option<P>,
    dismissed: Option<String>,
    last_check: Option<SystemTime>,
}

/// Checks for updates, remembers what was found and installs it on request.
pub struct UpdateManager<S: UpdateSource> {
    source: S,
    current_version: String,
    inner: Mutex<Inner<S::Pending>>,
    auto_check: AtomicBool,
    busy: tokio::sync::Mutex<()>,
    on_status: Box<dyn Fn(&UpdateStatus) + Send + Sync>,
}

impl<S: UpdateSource> UpdateManager<S> {
    pub fn new(
        source: S,
        current_version: impl Into<String>,
        auto_check: bool,
        on_status: impl Fn(&UpdateStatus) + Send + Sync + 'static,
    ) -> Self {
        Self {
            source,
            current_version: current_version.into(),
            inner: Mutex::new(Inner {
                state: UpdateState::Idle,
                pending: None,
                dismissed: None,
                last_check: None,
            }),
            auto_check: AtomicBool::new(auto_check),
            busy: tokio::sync::Mutex::new(()),
            on_status: Box::new(on_status),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<S::Pending>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn view(&self, inner: &Inner<S::Pending>) -> UpdateStatus {
        let dismissed = match &inner.state {
            UpdateState::Available { update } => inner.dismissed.as_ref() == Some(&update.version),
            _ => false,
        };
        UpdateStatus {
            current_version: self.current_version.clone(),
            state: inner.state.clone(),
            dismissed,
            auto_check: self.auto_check.load(Ordering::SeqCst),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.view(&self.lock())
    }

    fn set_state(&self, state: UpdateState) -> UpdateStatus {
        let status = {
            let mut inner = self.lock();
            if inner.state == state {
                return self.view(&inner);
            }
            inner.state = state;
            self.view(&inner)
        };
        (self.on_status)(&status);
        status
    }

    /// Turns automatic checks on or off.
    pub fn set_auto_check(&self, enabled: bool) {
        if self.auto_check.swap(enabled, Ordering::SeqCst) != enabled {
            let status = self.status();
            (self.on_status)(&status);
        }
    }

    /// Hides the banner for the version on offer, for this session.
    pub fn dismiss(&self) -> UpdateStatus {
        let status = {
            let mut inner = self.lock();
            if let UpdateState::Available { update } = &inner.state {
                inner.dismissed = Some(update.version.clone());
            }
            self.view(&inner)
        };
        (self.on_status)(&status);
        status
    }

    /// Checks for an update. `manual` checks (the user pressed the button)
    /// show errors; automatic ones fail quietly, since being offline is normal.
    pub async fn check(&self, manual: bool) -> UpdateStatus {
        let Ok(_busy) = self.busy.try_lock() else {
            // A check or install is already running; its result will be sent.
            return self.status();
        };
        let before = self.lock().state.clone();
        self.set_state(UpdateState::Checking);
        let result = self.source.check().await;
        self.lock().last_check = Some(SystemTime::now());
        match result {
            Ok(Some((update, pending))) => {
                log::info!("ShotHop {} is available", update.version);
                self.lock().pending = Some(pending);
                self.set_state(UpdateState::Available { update })
            }
            Ok(None) => {
                self.lock().pending = None;
                self.set_state(UpdateState::UpToDate)
            }
            Err(e) => {
                log::warn!("couldn't check for updates: {e}");
                if manual {
                    self.set_state(UpdateState::Error {
                        message: e.message(Step::Check),
                    })
                } else {
                    // Keep showing an update found earlier.
                    let keep = match before {
                        UpdateState::Available { .. } | UpdateState::UpToDate => before,
                        _ => UpdateState::Idle,
                    };
                    self.set_state(keep)
                }
            }
        }
    }

    /// Downloads and installs the update the user agreed to. `before_install`
    /// runs after the download is verified and before the installer starts:
    /// it must stop everything that holds files in the install folder (the
    /// adb server).
    pub async fn install<F: Future<Output = ()> + Send>(
        &self,
        before_install: F,
    ) -> InstallOutcome {
        let Ok(_busy) = self.busy.try_lock() else {
            return InstallOutcome::NothingToDo;
        };
        let (update, pending) = {
            let mut inner = self.lock();
            let UpdateState::Available { update } = inner.state.clone() else {
                return InstallOutcome::NothingToDo;
            };
            let Some(pending) = inner.pending.take() else {
                return InstallOutcome::NothingToDo;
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
        let bytes = match result {
            Ok(bytes) => bytes,
            Err(e) => {
                log::warn!("couldn't download the update: {e}");
                self.set_state(UpdateState::Error {
                    message: e.message(Step::Install),
                });
                return InstallOutcome::Failed;
            }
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
                self.set_state(UpdateState::Error {
                    message: e.message(Step::Install),
                });
                InstallOutcome::FailedAfterShutdown
            }
        }
    }

    /// Checks after [`FIRST_CHECK_DELAY`], then whenever a day has passed
    /// since the last check, while automatic checks are on. Never returns.
    pub async fn run(&self, first_delay: Duration, tick: Duration) {
        tokio::time::sleep(first_delay).await;
        loop {
            let last = self.lock().last_check;
            if self.auto_check.load(Ordering::SeqCst) && check_due(last, SystemTime::now()) {
                self.check(false).await;
            }
            tokio::time::sleep(tick).await;
        }
    }
}

/// Whether an automatic check is due: never checked, a day has passed, or
/// the clock went backwards.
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
        let updater = self.app.updater().map_err(|e| plugin_error(&e))?;
        let found = updater.check().await.map_err(|e| plugin_error(&e))?;
        Ok(found.map(|update| {
            let info = UpdateInfo {
                version: update.version.clone(),
            };
            (info, update)
        }))
    }

    async fn download(
        &self,
        pending: &Self::Pending,
        mut progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> Result<Vec<u8>, UpdateError> {
        let mut done: u64 = 0;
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
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[derive(Default)]
    struct Fake {
        /// What each check returns, in order; then "up to date".
        checks: Mutex<Vec<Result<Option<&'static str>, UpdateError>>>,
        download: Mutex<Option<Result<Vec<u8>, UpdateError>>>,
        install: Mutex<Option<Result<(), UpdateError>>>,
        installed: Mutex<Vec<(String, Vec<u8>)>>,
        check_calls: AtomicUsize,
    }

    impl UpdateSource for Arc<Fake> {
        type Pending = String;

        async fn check(&self) -> Result<Option<(UpdateInfo, String)>, UpdateError> {
            self.check_calls.fetch_add(1, Ordering::SeqCst);
            let mut checks = self.checks.lock().unwrap();
            let next = if checks.is_empty() {
                Ok(None)
            } else {
                checks.remove(0)
            };
            next.map(|found| found.map(|v| (UpdateInfo { version: v.into() }, v.to_string())))
        }

        async fn download(
            &self,
            _pending: &String,
            mut progress: impl FnMut(u64, Option<u64>) + Send,
        ) -> Result<Vec<u8>, UpdateError> {
            for done in [0, 25, 50, 50, 100] {
                progress(done, Some(100));
            }
            self.download
                .lock()
                .unwrap()
                .take()
                .unwrap_or(Ok(vec![1, 2, 3]))
        }

        fn install(&self, pending: String, bytes: Vec<u8>) -> Result<(), UpdateError> {
            self.installed.lock().unwrap().push((pending, bytes));
            self.install.lock().unwrap().take().unwrap_or(Ok(()))
        }
    }

    type Events = Arc<Mutex<Vec<UpdateStatus>>>;

    fn manager(fake: &Arc<Fake>) -> (UpdateManager<Arc<Fake>>, Events) {
        let events: Events = Arc::default();
        let sink = events.clone();
        let m = UpdateManager::new(fake.clone(), "0.1.0", true, move |s| {
            sink.lock().unwrap().push(s.clone())
        });
        (m, events)
    }

    fn fake_with(checks: Vec<Result<Option<&'static str>, UpdateError>>) -> Arc<Fake> {
        let fake = Arc::new(Fake::default());
        *fake.checks.lock().unwrap() = checks;
        fake
    }

    fn available(v: &str) -> UpdateState {
        UpdateState::Available {
            update: UpdateInfo { version: v.into() },
        }
    }

    #[tokio::test]
    async fn a_newer_version_is_offered_and_not_installed_without_asking() {
        let fake = fake_with(vec![Ok(Some("0.2.0"))]);
        let (m, events) = manager(&fake);
        let status = m.check(false).await;
        assert_eq!(status.state, available("0.2.0"));
        assert_eq!(status.current_version, "0.1.0");
        assert!(!status.dismissed);
        assert!(fake.installed.lock().unwrap().is_empty());
        let states: Vec<_> = events
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.state.clone())
            .collect();
        assert_eq!(states, vec![UpdateState::Checking, available("0.2.0")]);
    }

    #[tokio::test]
    async fn no_update_means_up_to_date() {
        let fake = fake_with(vec![Ok(None)]);
        let (m, _) = manager(&fake);
        assert_eq!(m.check(true).await.state, UpdateState::UpToDate);
    }

    #[tokio::test]
    async fn a_failed_manual_check_explains_and_an_automatic_one_stays_quiet() {
        let fake = fake_with(vec![Err(UpdateError::Network), Err(UpdateError::Network)]);
        let (m, _) = manager(&fake);
        assert_eq!(m.check(false).await.state, UpdateState::Idle);
        let UpdateState::Error { message } = m.check(true).await.state else {
            panic!("expected an error");
        };
        assert!(message.contains("internet connection"), "{message}");
    }

    #[tokio::test]
    async fn a_failed_automatic_check_keeps_an_update_found_earlier() {
        let fake = fake_with(vec![Ok(Some("0.2.0")), Err(UpdateError::Network)]);
        let (m, _) = manager(&fake);
        m.check(false).await;
        assert_eq!(m.check(false).await.state, available("0.2.0"));
        // ...and it can still be installed.
        assert_eq!(m.install(async {}).await, InstallOutcome::Started);
    }

    #[tokio::test]
    async fn install_downloads_shuts_down_then_runs_the_installer() {
        let fake = fake_with(vec![Ok(Some("0.2.0"))]);
        let (m, events) = manager(&fake);
        m.check(true).await;
        let shut_down = Arc::new(AtomicBool::new(false));
        let flag = shut_down.clone();
        let fake_for_hook = fake.clone();
        let outcome = m
            .install(async move {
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
        let percents: Vec<_> = events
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
        assert!(matches!(m.status().state, UpdateState::Installing { .. }));
    }

    #[tokio::test]
    async fn a_failed_download_keeps_shothop_running_and_explains() {
        let fake = fake_with(vec![Ok(Some("0.2.0"))]);
        *fake.download.lock().unwrap() = Some(Err(UpdateError::Signature));
        let (m, _) = manager(&fake);
        m.check(true).await;
        let ran = Arc::new(AtomicBool::new(false));
        let flag = ran.clone();
        let outcome = m
            .install(async move { flag.store(true, Ordering::SeqCst) })
            .await;
        assert_eq!(outcome, InstallOutcome::Failed);
        assert!(
            !ran.load(Ordering::SeqCst),
            "shut down without an installer"
        );
        assert!(fake.installed.lock().unwrap().is_empty());
        let UpdateState::Error { message } = m.status().state else {
            panic!("expected an error");
        };
        assert!(message.contains("signature"), "{message}");
    }

    #[tokio::test]
    async fn an_installer_that_fails_to_start_asks_for_a_restart() {
        let fake = fake_with(vec![Ok(Some("0.2.0"))]);
        *fake.install.lock().unwrap() = Some(Err(UpdateError::Install));
        let (m, _) = manager(&fake);
        m.check(true).await;
        assert_eq!(
            m.install(async {}).await,
            InstallOutcome::FailedAfterShutdown
        );
        assert!(matches!(m.status().state, UpdateState::Error { .. }));
    }

    #[tokio::test]
    async fn install_without_an_update_does_nothing() {
        let fake = fake_with(vec![Ok(None)]);
        let (m, _) = manager(&fake);
        assert_eq!(m.install(async {}).await, InstallOutcome::NothingToDo);
        m.check(true).await;
        assert_eq!(m.install(async {}).await, InstallOutcome::NothingToDo);
        assert!(fake.installed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn later_hides_the_banner_for_that_version_only() {
        let fake = fake_with(vec![
            Ok(Some("0.2.0")),
            Ok(Some("0.2.0")),
            Ok(Some("0.3.0")),
        ]);
        let (m, _) = manager(&fake);
        m.check(false).await;
        assert!(m.dismiss().dismissed);
        assert!(m.check(false).await.dismissed, "same version stays hidden");
        let status = m.check(false).await;
        assert_eq!(status.state, available("0.3.0"));
        assert!(!status.dismissed, "a newer version is shown again");
    }

    #[tokio::test]
    async fn auto_check_switch_is_reported() {
        let fake = fake_with(vec![]);
        let (m, events) = manager(&fake);
        m.set_auto_check(false);
        m.set_auto_check(false);
        assert!(!m.status().auto_check);
        assert_eq!(events.lock().unwrap().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn run_checks_after_the_delay_and_not_again_within_a_day() {
        let fake = fake_with(vec![]);
        let (m, _) = manager(&fake);
        let m = Arc::new(m);
        let runner = m.clone();
        let task = tokio::spawn(async move {
            runner
                .run(Duration::from_secs(10), Duration::from_secs(60))
                .await
        });
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 0);
        tokio::time::sleep(Duration::from_secs(10)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1);
        // Paused tokio time moves, the wall clock barely does: no new check.
        tokio::time::sleep(Duration::from_secs(600)).await;
        assert_eq!(fake.check_calls.load(Ordering::SeqCst), 1);
        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn run_skips_checks_while_automatic_checks_are_off() {
        let fake = fake_with(vec![]);
        let (m, _) = manager(&fake);
        m.set_auto_check(false);
        let m = Arc::new(m);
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
    fn a_check_is_due_daily_or_when_the_clock_goes_back() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000);
        assert!(check_due(None, now));
        assert!(!check_due(Some(now - Duration::from_secs(3600)), now));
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
        let (m, _) = manager(&fake);
        let json = serde_json::to_value(m.status()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "currentVersion": "0.1.0",
                "state": "idle",
                "dismissed": false,
                "autoCheck": true
            })
        );
        let json = serde_json::to_value(UpdateState::Downloading {
            update: UpdateInfo {
                version: "0.2.0".into(),
            },
            percent: Some(5),
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "state": "downloading",
                "update": { "version": "0.2.0" },
                "percent": 5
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
