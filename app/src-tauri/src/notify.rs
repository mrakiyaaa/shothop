//! Telling the user a screenshot was copied (FR-14): a Windows notification
//! with a preview, and a short sound. Each can be turned off.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::screenshot::ScreenshotCopied;

/// Title and text of the "copied" notification.
pub fn notification_text(copied: &ScreenshotCopied) -> (String, String) {
    (
        "Screenshot copied".to_owned(),
        format!(
            "Press Ctrl+V to paste. {} from {}",
            copied.file, copied.device
        ),
    )
}

/// Sample rate of the chime.
pub const CHIME_RATE: u32 = 44_100;
/// Loudest sample of the chime (out of 1.0): soft, not startling.
pub const CHIME_PEAK: f32 = 0.25;

/// A short, soft two-note chime (E6 then A6, about 0.25 s), as mono samples.
/// Made in code, so there's no sound file to ship.
pub fn chime_samples(rate: u32) -> Vec<f32> {
    let rate_f = rate as f32;
    let note = |freq: f32, start: f32, length: f32, out: &mut Vec<f32>| {
        let first = (start * rate_f) as usize;
        let count = (length * rate_f) as usize;
        for i in 0..count {
            let t = i as f32 / rate_f;
            // Quick fade in (no click), then an exponential decay like a bell.
            let attack = (t / 0.005).min(1.0);
            let decay = (-t * 14.0).exp();
            let tail = 1.0 - (i as f32 / count as f32).powi(4);
            let v = (std::f32::consts::TAU * freq * t).sin() * attack * decay * tail;
            if let Some(slot) = out.get_mut(first + i) {
                *slot += v * CHIME_PEAK * 0.8;
            }
        }
    };
    let total = (0.28 * rate_f) as usize;
    let mut samples = vec![0.0; total];
    note(1318.5, 0.0, 0.16, &mut samples);
    note(1760.0, 0.07, 0.21, &mut samples);
    for s in &mut samples {
        *s = s.clamp(-CHIME_PEAK, CHIME_PEAK);
    }
    samples
}

/// Shortest time between two announcements. A burst of screenshots (taken
/// while the phone was away) gets one notification and one chime, not one
/// per screenshot.
pub const MIN_GAP: Duration = Duration::from_millis(1500);

/// Lets an announcement through at most once per `gap`.
#[derive(Debug)]
pub struct RateLimit {
    gap: Duration,
    last: Mutex<Option<Instant>>,
}

impl RateLimit {
    pub fn new(gap: Duration) -> Self {
        Self {
            gap,
            last: Mutex::new(None),
        }
    }

    /// Whether an announcement at `now` may go ahead (and records it if so).
    pub fn allow(&self, now: Instant) -> bool {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| now.saturating_duration_since(t) < self.gap) {
            return false;
        }
        *last = Some(now);
        true
    }
}

/// Shows notifications and plays the sound, as the settings say.
#[derive(Debug)]
pub struct Notifier {
    notifications: AtomicBool,
    sound: AtomicBool,
    /// The app's identifier, used as the notification's sender once installed.
    app_id: String,
    limit: RateLimit,
}

impl Notifier {
    pub fn new(app_id: impl Into<String>) -> Self {
        Self {
            notifications: AtomicBool::new(true),
            sound: AtomicBool::new(true),
            app_id: app_id.into(),
            limit: RateLimit::new(MIN_GAP),
        }
    }

    /// Turns the notification and the sound on or off.
    pub fn set_enabled(&self, notifications: bool, sound: bool) {
        self.notifications.store(notifications, Ordering::SeqCst);
        self.sound.store(sound, Ordering::SeqCst);
    }

    pub fn enabled(&self) -> (bool, bool) {
        (
            self.notifications.load(Ordering::SeqCst),
            self.sound.load(Ordering::SeqCst),
        )
    }

    /// Announces a copied screenshot. Returns at once; the work runs on
    /// background threads, and failures are only logged.
    pub fn copied(&self, copied: &ScreenshotCopied, preview: Option<PathBuf>) {
        let (notifications, sound) = self.enabled();
        if !(notifications || sound) || !self.limit.allow(Instant::now()) {
            return;
        }
        if notifications {
            let (title, body) = notification_text(copied);
            let app_id = self.app_id.clone();
            spawn("notification", move || {
                show_toast(&app_id, &title, &body, preview.as_deref())
            });
        }
        if sound {
            spawn("sound", play_chime);
        }
    }
}

impl Notifier {
    /// Shows the Wireless debugging reminder as a notification (whatever the
    /// screenshot notification setting; the reminder has its own). With
    /// `wait`, returns once Windows has it, so it can be shown while quitting.
    pub fn wifi_reminder(&self, wait: bool) {
        use crate::reminder::{REMINDER_TEXT, REMINDER_TITLE};
        let app_id = self.app_id.clone();
        let show = move || show_toast(&app_id, REMINDER_TITLE, REMINDER_TEXT, None);
        if wait {
            if show().is_err() {
                log::warn!("couldn't show the Wireless debugging reminder");
            }
        } else {
            spawn("reminder", show);
        }
    }
}

impl Notifier {
    /// Announces a newer ShotHop, once per version (the update manager
    /// makes sure of that). Shown whatever the screenshot notification
    /// setting; automatic update checks have their own switch.
    pub fn update_available(&self, version: &str) {
        let (title, body) = update_text(version);
        let app_id = self.app_id.clone();
        spawn("update notification", move || {
            show_toast(&app_id, &title, &body, None)
        });
    }
}

/// Title and text of the "update available" notification.
pub fn update_text(version: &str) -> (String, String) {
    (
        format!("ShotHop {version} is available"),
        "Open ShotHop and choose Update now. Nothing is installed until you agree.".to_owned(),
    )
}

fn spawn(name: &'static str, work: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let started = std::thread::Builder::new()
        .name(format!("shothop-{name}"))
        .spawn(move || {
            if work().is_err() {
                log::warn!("couldn't play the {name}");
            }
        });
    if started.is_err() {
        log::warn!("couldn't start the {name}");
    }
}

/// Plays [`chime_samples`] on the default sound device and waits for it to
/// end. The device is opened only for the chime, so nothing runs while idle.
fn play_chime() -> Result<(), String> {
    use std::num::NonZero;
    let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?;
    sink.log_on_drop(false);
    let channels = NonZero::new(1u16).ok_or("no channels")?;
    let rate = NonZero::new(CHIME_RATE).ok_or("no sample rate")?;
    let player = rodio::Player::connect_new(sink.mixer());
    player.append(rodio::buffer::SamplesBuffer::new(
        channels,
        rate,
        chime_samples(CHIME_RATE),
    ));
    player.sleep_until_end();
    // Let the device play out its buffer before closing it.
    std::thread::sleep(std::time::Duration::from_millis(80));
    Ok(())
}

/// Whether the app runs from a Cargo build folder rather than an install.
fn running_from_build_folder(exe: &Path) -> bool {
    exe.parent().is_some_and(|dir| {
        let dir = dir
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        dir.ends_with("\\target\\debug") || dir.ends_with("\\target\\release")
    })
}

#[cfg(windows)]
fn show_toast(app_id: &str, title: &str, body: &str, preview: Option<&Path>) -> Result<(), String> {
    use tauri_winrt_notification::{Duration, Toast};
    // Windows shows a notification only for a sender it knows: the installed
    // app's Start menu shortcut carries the identifier; builds fall back to
    // PowerShell's, like tauri-plugin-notification does.
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let sender = if running_from_build_folder(&exe) {
        Toast::POWERSHELL_APP_ID
    } else {
        app_id
    };
    let mut toast = Toast::new(sender)
        .title(title)
        .text1(body)
        .sound(None)
        .duration(Duration::Short);
    if let Some(preview) = preview.filter(|p| p.is_file()) {
        toast = toast.image(preview, "Screenshot preview");
    }
    toast.show().map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn show_toast(
    _app_id: &str,
    _title: &str,
    _body: &str,
    _preview: Option<&Path>,
) -> Result<(), String> {
    Err("notifications are only shown on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copied() -> ScreenshotCopied {
        ScreenshotCopied {
            id: 1,
            file: "Screenshot_1.png".into(),
            local_path: None,
            time: 0,
            device: "SM S918B".into(),
            serial: "R5CT".into(),
            width: 1080,
            height: 2400,
            latency_ms: 500,
            thumbnail: None,
        }
    }

    #[test]
    fn update_text_names_the_version() {
        let (title, body) = update_text("1.2.0");
        assert_eq!(title, "ShotHop 1.2.0 is available");
        assert!(body.contains("Update now"));
    }

    #[test]
    fn text_says_how_to_paste() {
        let (title, body) = notification_text(&copied());
        assert_eq!(title, "Screenshot copied");
        assert!(body.starts_with("Press Ctrl+V to paste."));
        assert!(body.contains("Screenshot_1.png from SM S918B"));
    }

    #[test]
    fn chime_is_short_soft_and_click_free() {
        let samples = chime_samples(CHIME_RATE);
        let seconds = samples.len() as f32 / CHIME_RATE as f32;
        assert!((0.2..=0.4).contains(&seconds), "{seconds} s");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.05 && peak <= CHIME_PEAK, "peak {peak}");
        // Starts and ends near silence, so the speaker doesn't click.
        assert!(samples[0].abs() < 0.01);
        assert!(samples.last().unwrap().abs() < 0.01);
    }

    #[test]
    fn switches() {
        let n = Notifier::new("com.example");
        assert_eq!(n.enabled(), (true, true));
        n.set_enabled(false, true);
        assert_eq!(n.enabled(), (false, true));
        n.set_enabled(true, false);
        assert_eq!(n.enabled(), (true, false));
        // Both off: nothing is started (and nothing to fail).
        n.set_enabled(false, false);
        n.copied(&copied(), None);
    }

    #[test]
    fn bursts_are_announced_once() {
        let limit = RateLimit::new(Duration::from_millis(1500));
        let t0 = Instant::now();
        assert!(limit.allow(t0));
        assert!(!limit.allow(t0 + Duration::from_millis(10)));
        assert!(!limit.allow(t0 + Duration::from_millis(1499)));
        assert!(limit.allow(t0 + Duration::from_millis(1500)));
        // A clock that seems to go backwards doesn't let one through.
        assert!(!limit.allow(t0));
    }

    #[test]
    fn build_folders_are_recognised() {
        assert!(running_from_build_folder(Path::new(
            r"C:\src\shothop\app\src-tauri\target\debug\shothop.exe"
        )));
        assert!(running_from_build_folder(Path::new(
            r"C:\src\shothop\app\src-tauri\target\release\shothop.exe"
        )));
        assert!(!running_from_build_folder(Path::new(
            r"C:\Users\Me\AppData\Local\ShotHop\shothop.exe"
        )));
    }
}
