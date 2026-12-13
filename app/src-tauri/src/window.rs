//! The main window's life cycle, without Tauri (tested here; `shell.rs`
//! does the Tauri side).
//!
//! The window isn't kept hidden in the tray: closing it destroys it, and
//! opening ShotHop again creates it. A hidden WebView2 still keeps its
//! browser, GPU and renderer processes (about 100 MB of private memory), so
//! destroying it brings an idle ShotHop in the tray down to its own process.
//!
//! A newly created window can't hear events until its page has loaded and
//! subscribed. So a request for the window (open a screen, show an error,
//! show the Wireless debugging reminder) made before then is kept here, and
//! the page collects it with the `take_shell_requests` command once it
//! listens. After that, requests go out as events.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;

/// What the window should do with a request now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The page is listening: send the event.
    Emit,
    /// The page isn't listening yet (or there's no window): kept for
    /// [`WindowRequests::take`].
    Kept,
}

/// Requests the page collects when it starts listening.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRequests {
    /// The screen to open: `"main"`, `"settings"`, `"about"` or `"pair"`.
    pub action: Option<String>,
    /// A plain-English error from a tray action.
    pub error: Option<String>,
    /// Show the Wireless debugging reminder.
    pub wifi_reminder: bool,
}

/// Where the window was and how big it was, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A monitor's work area, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// How much of the window's title bar must be on a screen to reuse its place.
const VISIBLE_MIN: f64 = 48.0;

impl Place {
    /// True if enough of the window's top edge is on one of `screens` to grab
    /// it (a monitor may have been unplugged since).
    pub fn is_reachable(&self, screens: &[Screen]) -> bool {
        screens.iter().any(|s| {
            let left = self.x.max(s.x);
            let right = (self.x + self.width).min(s.x + s.width);
            right - left >= VISIBLE_MIN && self.y >= s.y && self.y + VISIBLE_MIN <= s.y + s.height
        })
    }
}

#[derive(Debug, Default)]
struct Inner {
    /// The page of the current window has collected its requests and listens.
    listening: bool,
    /// A window is being created.
    creating: bool,
    pending: PendingRequests,
    /// Where the last window was when it closed, this session.
    place: Option<Place>,
}

/// Requests for the main window and its last place. Shared by the tray,
/// the commands and the window events.
#[derive(Debug, Default)]
pub struct WindowRequests {
    inner: Mutex<Inner>,
}

impl WindowRequests {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Every change leaves the state consistent.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Open `screen`. A newer screen request replaces a kept one.
    pub fn open(&self, screen: &str) -> Delivery {
        let mut inner = self.lock();
        if inner.listening {
            return Delivery::Emit;
        }
        inner.pending.action = Some(screen.to_owned());
        Delivery::Kept
    }

    /// Show a tray error.
    pub fn error(&self, message: &str) -> Delivery {
        let mut inner = self.lock();
        if inner.listening {
            return Delivery::Emit;
        }
        inner.pending.error = Some(message.to_owned());
        Delivery::Kept
    }

    /// Show the Wireless debugging reminder in the window.
    pub fn wifi_reminder(&self) -> Delivery {
        let mut inner = self.lock();
        if inner.listening {
            return Delivery::Emit;
        }
        inner.pending.wifi_reminder = true;
        Delivery::Kept
    }

    /// The page listens now: hands over what was kept and sends the rest as events.
    pub fn take(&self) -> PendingRequests {
        let mut inner = self.lock();
        inner.listening = true;
        std::mem::take(&mut inner.pending)
    }

    /// True once the current window's page listens.
    pub fn is_listening(&self) -> bool {
        self.lock().listening
    }

    /// Call before creating a window. False if one is already being
    /// created (two quick clicks on the tray icon make one window).
    pub fn start_creating(&self) -> bool {
        let mut inner = self.lock();
        if inner.creating {
            return false;
        }
        inner.creating = true;
        // The new window's page isn't listening yet.
        inner.listening = false;
        true
    }

    /// The window was created, or creating it failed.
    pub fn finish_creating(&self) {
        self.lock().creating = false;
    }

    /// The window closed (and was destroyed) at `place`. What was kept for
    /// it stays for the next window, except the reminder: a notification
    /// shows it while there's no window.
    pub fn window_closed(&self, place: Option<Place>) {
        let mut inner = self.lock();
        inner.listening = false;
        inner.pending.wifi_reminder = false;
        if place.is_some() {
            inner.place = place;
        }
    }

    /// Where to put the next window: the last place, if it's still on a screen.
    pub fn place_for(&self, screens: &[Screen]) -> Option<Place> {
        self.lock().place.filter(|p| p.is_reachable(screens))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_before_the_page_listens_are_kept_then_handed_over_once() {
        let r = WindowRequests::new();
        assert_eq!(r.open("settings"), Delivery::Kept);
        assert_eq!(r.error("No phone to switch to Wi-Fi."), Delivery::Kept);
        assert_eq!(r.wifi_reminder(), Delivery::Kept);
        assert!(!r.is_listening());

        let taken = r.take();
        assert_eq!(
            taken,
            PendingRequests {
                action: Some("settings".into()),
                error: Some("No phone to switch to Wi-Fi.".into()),
                wifi_reminder: true,
            }
        );
        assert!(r.is_listening());
        // Handed over once only.
        assert_eq!(r.take(), PendingRequests::default());
    }

    #[test]
    fn requests_go_out_as_events_while_the_page_listens() {
        let r = WindowRequests::new();
        r.take();
        assert_eq!(r.open("pair"), Delivery::Emit);
        assert_eq!(r.error("x"), Delivery::Emit);
        assert_eq!(r.wifi_reminder(), Delivery::Emit);
        assert_eq!(r.take(), PendingRequests::default());
    }

    #[test]
    fn the_newest_screen_wins() {
        let r = WindowRequests::new();
        r.open("settings");
        r.open("pair");
        assert_eq!(r.take().action.as_deref(), Some("pair"));
    }

    #[test]
    fn a_new_window_waits_for_its_page_again() {
        let r = WindowRequests::new();
        r.take();
        r.window_closed(None);
        assert_eq!(r.open("about"), Delivery::Kept);
        assert!(r.start_creating());
        assert_eq!(r.open("settings"), Delivery::Kept);
        r.finish_creating();
        assert_eq!(r.take().action.as_deref(), Some("settings"));
        // A window created while the old page listened (it can't, but be safe).
        assert!(r.start_creating());
        assert_eq!(r.open("main"), Delivery::Kept);
    }

    #[test]
    fn one_window_is_created_at_a_time() {
        let r = WindowRequests::new();
        assert!(r.start_creating());
        assert!(!r.start_creating(), "a second click made a second window");
        r.finish_creating();
        assert!(r.start_creating());
    }

    #[test]
    fn closing_the_window_drops_a_kept_reminder_but_not_a_screen() {
        let r = WindowRequests::new();
        r.wifi_reminder();
        r.open("pair");
        r.window_closed(None);
        let taken = r.take();
        assert!(!taken.wifi_reminder, "the notification already reminded");
        assert_eq!(taken.action.as_deref(), Some("pair"));
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(PendingRequests {
            action: Some("main".into()),
            error: None,
            wifi_reminder: true,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"action": "main", "error": null, "wifiReminder": true})
        );
    }

    const FULL_HD: Screen = Screen {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    };
    const LEFT: Screen = Screen {
        x: -1280.0,
        y: 0.0,
        width: 1280.0,
        height: 984.0,
    };

    fn place(x: f64, y: f64) -> Place {
        Place {
            x,
            y,
            width: 400.0,
            height: 560.0,
        }
    }

    #[test]
    fn the_last_place_is_reused_while_it_is_on_a_screen() {
        let r = WindowRequests::new();
        assert_eq!(r.place_for(&[FULL_HD]), None, "nothing saved yet");
        r.window_closed(Some(place(100.0, 80.0)));
        assert_eq!(r.place_for(&[FULL_HD]), Some(place(100.0, 80.0)));
        // Closing without a known place keeps the last one.
        r.window_closed(None);
        assert_eq!(r.place_for(&[FULL_HD]), Some(place(100.0, 80.0)));
    }

    #[test]
    fn a_place_on_an_unplugged_monitor_is_dropped() {
        let on_left = place(-900.0, 100.0);
        assert!(on_left.is_reachable(&[FULL_HD, LEFT]));
        assert!(!on_left.is_reachable(&[FULL_HD]));
        let r = WindowRequests::new();
        r.window_closed(Some(on_left));
        assert_eq!(r.place_for(&[FULL_HD]), None);
    }

    #[test]
    fn the_title_bar_must_be_reachable() {
        // Mostly off the right edge: only 20 px of the top edge on screen.
        assert!(!place(1900.0, 100.0).is_reachable(&[FULL_HD]));
        // Above the top of the screen.
        assert!(!place(100.0, -30.0).is_reachable(&[FULL_HD]));
        // Below the bottom.
        assert!(!place(100.0, 1020.0).is_reachable(&[FULL_HD]));
        // Partly off the left edge but the title bar is grabbable.
        assert!(place(-300.0, 0.0).is_reachable(&[FULL_HD]));
    }
}
