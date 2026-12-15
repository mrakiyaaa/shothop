//! The app shell around the core: the tray icon and its menu, showing and
//! hiding the window, the settings store, and applying settings.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, Runtime, Wry};
use tauri_plugin_store::StoreExt;

use crate::commands::{AppIphone, AppPipeline, AppUpdates, AppWifi};
use crate::notify::Notifier;
use crate::reminder::{WIFI_REMINDER_EVENT, WifiReminder};
use crate::screenshot::save::default_save_dir;
use crate::settings::{AppSettings, JsonStore, SETTINGS_FILE, SETTINGS_KEY, SettingsManager};
use crate::tray::{TrayIconKind, TrayInputs, TrayView, ids, render_icon, tray_view};
use crate::updater::{UPDATES_FILE, UPDATES_KEY};
use crate::window::{Delivery, Place, Screen, WindowRequests};

/// Event telling the window to show a screen: `"main"`, `"settings"`, `"about"` or `"pair"`.
pub const SHELL_ACTION_EVENT: &str = "shell-action";
/// Event carrying a plain-English error from a tray action.
pub const SHELL_ERROR_EVENT: &str = "shell-error";

/// The window's label in `tauri.conf.json`.
pub const MAIN_WINDOW: &str = "main";
/// Command-line flag the autostart entry passes: start in the tray.
pub const MINIMIZED_FLAG: &str = "--minimized";

/// The settings manager the app runs.
pub type AppSettingsManager = Arc<SettingsManager<TauriJsonStore<Wry>>>;

/// A JSON value under one key of a `tauri-plugin-store` file.
pub struct TauriJsonStore<R: Runtime> {
    app: AppHandle<R>,
    file: &'static str,
    key: &'static str,
}

impl<R: Runtime> TauriJsonStore<R> {
    pub fn settings(app: AppHandle<R>) -> Self {
        Self {
            app,
            file: SETTINGS_FILE,
            key: SETTINGS_KEY,
        }
    }

    /// The iPhone pairing token (`iphone.json`).
    pub fn iphone(app: AppHandle<R>) -> Self {
        Self {
            app,
            file: crate::iphone::IPHONE_STORE_FILE,
            key: crate::iphone::IPHONE_STORE_KEY,
        }
    }

    /// What the user chose about updates (`updates.json`).
    pub fn updates(app: AppHandle<R>) -> Self {
        Self {
            app,
            file: UPDATES_FILE,
            key: UPDATES_KEY,
        }
    }
}

impl<R: Runtime> JsonStore for TauriJsonStore<R> {
    fn load(&self) -> Result<Option<Value>, String> {
        let store = self.app.store(self.file).map_err(|e| e.to_string())?;
        Ok(store.get(self.key))
    }

    fn save(&self, value: Value) -> Result<(), String> {
        let store = self.app.store(self.file).map_err(|e| e.to_string())?;
        store.set(self.key, value);
        store.save().map_err(|e| e.to_string())
    }
}

/// Applies settings to the running pipeline and the notifier.
pub fn apply_settings(app: &AppHandle, settings: &AppSettings) {
    if let Some(pipeline) = app.try_state::<AppPipeline>() {
        let default = default_save_dir();
        pipeline.set_config(settings.apply_to(pipeline.config(), default.as_deref()));
    }
    if let Some(notifier) = app.try_state::<Arc<Notifier>>() {
        notifier.set_enabled(settings.notifications, settings.sound);
    }
    if let Some(reminder) = app.try_state::<Arc<WifiReminder>>() {
        reminder.set_enabled(settings.wifi_reminder);
    }
    if let Some(updates) = app.try_state::<AppUpdates>() {
        updates.set_auto_check(settings.check_updates);
    }
    if let Some(iphone) = app.try_state::<AppIphone>() {
        let iphone = iphone.inner().clone();
        iphone.want(settings.iphone_receiver, settings.iphone_port);
        tauri::async_runtime::spawn(async move { iphone.sync().await });
    }
}

/// Shows the Wireless debugging reminder: in the window, and as a
/// notification when the window is hidden (a tray action ended Wi-Fi).
pub fn show_wifi_reminder(app: &AppHandle) {
    // With no window, the notification below is the reminder; nothing is
    // kept for a window opened later.
    let delivery = match app.try_state::<Arc<WindowRequests>>() {
        Some(r) if app.get_webview_window(MAIN_WINDOW).is_some() => r.wifi_reminder(),
        Some(_) => Delivery::Kept,
        None => Delivery::Emit,
    };
    if delivery == Delivery::Emit
        && let Err(e) = app.emit(WIFI_REMINDER_EVENT, ())
    {
        log::warn!("couldn't send the Wireless debugging reminder to the window: {e}");
    }
    // Checked on the main thread: asking from a core thread would block
    // until the main thread is free, which it isn't while quitting.
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        // No window (it's closed to the tray), or one still loading: notify.
        let hidden = delivery == Delivery::Kept
            || handle
                .get_webview_window(MAIN_WINDOW)
                .is_none_or(|w| !w.is_visible().unwrap_or(false));
        if hidden && let Some(notifier) = handle.try_state::<Arc<Notifier>>() {
            notifier.wifi_reminder(false);
        }
    });
    if posted.is_err() {
        log::warn!("couldn't show the Wireless debugging reminder");
    }
}

/// Removes the tray icon before an update's installer ends the process
/// (which skips the normal clean-up and would leave a dead icon in the
/// tray). Waits up to 2 s for the main thread to do it.
pub async fn hide_tray(app: &AppHandle) {
    let Some(tray) = app.try_state::<AppTray>() else {
        return;
    };
    tray.close();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        if let Some(tray) = handle.try_state::<AppTray>() {
            let _ = tray.tray.set_visible(false);
        }
        let _ = tx.send(());
    });
    if posted.is_ok() {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), rx).await;
    }
}

/// Shows, restores and focuses the main window, creating it if it's closed
/// (see `window.rs`: closing the window destroys it to free WebView2's memory).
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let Some(requests) = app
        .try_state::<Arc<WindowRequests>>()
        .map(|r| r.inner().clone())
    else {
        return;
    };
    if !requests.start_creating() {
        return;
    }
    // Created off the main thread, as Tauri recommends on Windows (WebView2
    // can deadlock when a webview is created inside some event handlers).
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = create_main_window(&app, &requests) {
            log::warn!("couldn't open the window: {e}");
        }
        requests.finish_creating();
    });
}

/// Builds the main window from its `tauri.conf.json` entry (which has
/// `create: false`), at its last place this session. It's shown once its
/// page has loaded, so it never flashes empty.
fn create_main_window(app: &AppHandle, requests: &WindowRequests) -> tauri::Result<()> {
    let Some(mut config) = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN_WINDOW)
        .cloned()
    else {
        return Err(tauri::Error::WindowNotFound);
    };
    let screens = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let scale = m.scale_factor();
            let area = m.work_area();
            Screen {
                x: f64::from(area.position.x) / scale,
                y: f64::from(area.position.y) / scale,
                width: f64::from(area.size.width) / scale,
                height: f64::from(area.size.height) / scale,
            }
        })
        .collect::<Vec<_>>();
    if let Some(place) = requests.place_for(&screens) {
        config.center = false;
        config.x = Some(place.x);
        config.y = Some(place.y);
        config.width = place.width;
        config.height = place.height;
    }
    config.visible = false;
    let started = Instant::now();
    let shown = Arc::new(AtomicBool::new(false));
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)?
        .on_page_load(move |window, payload| {
            if payload.event() == PageLoadEvent::Finished && !shown.swap(true, Ordering::SeqCst) {
                log::info!("main window ready in {} ms", started.elapsed().as_millis());
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;
    // If the page never reports that it loaded, show the window anyway.
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_ANYWAY_AFTER).await;
        if !window.is_visible().unwrap_or(true) {
            log::warn!("the window's page didn't finish loading in time");
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
    Ok(())
}

/// How long a new window waits for its page before it's shown anyway.
const SHOW_ANYWAY_AFTER: Duration = Duration::from_secs(3);

/// Where the window is now, to open the next one in the same place.
pub fn window_place(window: &tauri::Window) -> Option<Place> {
    if window.is_minimized().unwrap_or(false) || window.is_maximized().unwrap_or(false) {
        return None;
    }
    let scale = window.scale_factor().ok()?;
    let position = window.outer_position().ok()?.to_logical::<f64>(scale);
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    Some(Place {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

/// The window was destroyed: its page no longer listens, and a QR code
/// being shown for pairing is gone with it.
pub fn main_window_destroyed(app: &AppHandle) {
    if let Some(requests) = app.try_state::<Arc<WindowRequests>>() {
        requests.window_closed(None);
    }
    if let Some(wifi) = app.try_state::<AppWifi>() {
        wifi.cancel_pairing();
    }
}

/// Shows the window on the given screen (`"settings"`, `"about"`, `"pair"` or `"main"`).
pub fn open_screen(app: &AppHandle, screen: &str) {
    let delivery = app
        .try_state::<Arc<WindowRequests>>()
        .map_or(Delivery::Emit, |r| r.open(screen));
    show_main_window(app);
    if delivery == Delivery::Emit
        && let Err(e) = app.emit(SHELL_ACTION_EVENT, screen)
    {
        log::warn!("couldn't tell the window to open a screen: {e}");
    }
}

/// Shows the window with an error from a tray action.
pub fn show_error(app: &AppHandle, message: &str) {
    let delivery = app
        .try_state::<Arc<WindowRequests>>()
        .map_or(Delivery::Emit, |r| r.error(message));
    show_main_window(app);
    if delivery == Delivery::Emit
        && let Err(e) = app.emit(SHELL_ERROR_EVENT, message)
    {
        log::warn!("couldn't send a tray error to the window: {e}");
    }
}

/// The tray icon, its changing menu items, and the status it shows.
pub struct AppTray {
    tray: TrayIcon,
    status: MenuItem<Wry>,
    pause: MenuItem<Wry>,
    mode: MenuItem<Wry>,
    update: MenuItem<Wry>,
    icons: HashMap<TrayIconKind, Image<'static>>,
    inputs: Mutex<TrayInputs>,
    /// What's on screen now.
    shown: Mutex<Option<TrayView>>,
    /// Set when the app quits: no more updates.
    closed: AtomicBool,
}

impl AppTray {
    /// Builds the tray icon and menu. Runs on the main thread (in `setup`).
    pub fn build(app: &AppHandle) -> tauri::Result<Self> {
        let view = tray_view(&TrayInputs::default());
        let status = MenuItem::with_id(app, ids::STATUS, &view.status_line, false, None::<&str>)?;
        let pause = MenuItem::with_id(app, ids::PAUSE, view.pause_label, true, None::<&str>)?;
        let mode = MenuItem::with_id(app, ids::MODE, view.mode_label, true, None::<&str>)?;
        let pair = MenuItem::with_id(app, ids::PAIR, "Pair new phone...", true, None::<&str>)?;
        let open = MenuItem::with_id(app, ids::OPEN, "Open ShotHop", true, None::<&str>)?;
        let settings = MenuItem::with_id(app, ids::SETTINGS, "Settings", true, None::<&str>)?;
        let update = MenuItem::with_id(app, ids::UPDATE, &view.update_label, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, ids::QUIT, "Quit ShotHop", true, None::<&str>)?;
        let menu = Menu::with_items(
            app,
            &[
                &status,
                &PredefinedMenuItem::separator(app)?,
                &pause,
                &mode,
                &pair,
                &PredefinedMenuItem::separator(app)?,
                &open,
                &settings,
                &update,
                &PredefinedMenuItem::separator(app)?,
                &quit,
            ],
        )?;

        let mut icons = HashMap::new();
        for kind in [
            TrayIconKind::Connected,
            TrayIconKind::Waiting,
            TrayIconKind::Paused,
            TrayIconKind::Error,
        ] {
            if let Some(img) = render_icon(kind) {
                let (w, h) = img.dimensions();
                icons.insert(kind, Image::new_owned(img.into_raw(), w, h));
            }
        }

        let mut builder = TrayIconBuilder::with_id("main")
            .tooltip(&view.tooltip)
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main_window(tray.app_handle());
                }
            });
        if let Some(icon) = icons.get(&view.icon) {
            builder = builder.icon(icon.clone());
        }
        let tray = builder.build(app)?;
        Ok(Self {
            tray,
            status,
            pause,
            mode,
            update,
            icons,
            inputs: Mutex::new(TrayInputs::default()),
            shown: Mutex::new(Some(view)),
            closed: AtomicBool::new(false),
        })
    }

    /// The latest status the tray shows.
    pub fn inputs(&self) -> TrayInputs {
        self.inputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Changes the status and redraws what changed. Never blocks: the
    /// redraw is posted to the main thread, so it's safe from any thread,
    /// even while the main thread waits for the core to stop.
    pub fn update(&self, app: &AppHandle, change: impl FnOnce(&mut TrayInputs)) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let view = {
            let mut inputs = self.inputs.lock().unwrap_or_else(|e| e.into_inner());
            let before = tray_view(&inputs);
            change(&mut inputs);
            let after = tray_view(&inputs);
            if after == before {
                // The device list is sent every poll; most change nothing here.
                return;
            }
            after
        };
        let handle = app.clone();
        let posted = app.run_on_main_thread(move || {
            if let Some(tray) = handle.try_state::<AppTray>() {
                tray.redraw(view);
            }
        });
        if posted.is_err() {
            log::warn!("couldn't update the tray icon");
        }
    }

    /// Applies `view`, touching only what changed. Main thread only.
    fn redraw(&self, view: TrayView) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let mut shown = self.shown.lock().unwrap_or_else(|e| e.into_inner());
        let old = shown.as_ref();
        if old.map(|o| o.icon) != Some(view.icon)
            && let Some(icon) = self.icons.get(&view.icon)
        {
            let _ = self.tray.set_icon(Some(icon.clone()));
        }
        if old.map(|o| &o.tooltip) != Some(&view.tooltip) {
            let _ = self.tray.set_tooltip(Some(&view.tooltip));
        }
        if old.map(|o| &o.status_line) != Some(&view.status_line) {
            let _ = self.status.set_text(&view.status_line);
        }
        if old.map(|o| o.pause_label) != Some(view.pause_label) {
            let _ = self.pause.set_text(view.pause_label);
        }
        if old.map(|o| o.mode_label) != Some(view.mode_label) {
            let _ = self.mode.set_text(view.mode_label);
        }
        if old.map(|o| &o.update_label) != Some(&view.update_label) {
            let _ = self.update.set_text(&view.update_label);
        }
        *shown = Some(view);
    }

    /// Stops updates when the app quits.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        ids::PAUSE => {
            if let Some(pipeline) = app.try_state::<AppPipeline>() {
                let paused = pipeline.is_paused();
                pipeline.set_paused(!paused);
            }
        }
        ids::MODE => {
            let Some(tray) = app.try_state::<AppTray>() else {
                return;
            };
            let target = tray_view(&tray.inputs()).switch_to;
            let Some(wifi) = app.try_state::<AppWifi>().map(|w| w.inner().clone()) else {
                return;
            };
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = wifi.set_mode(target).await {
                    show_error(&app, &e.to_string());
                }
            });
        }
        ids::PAIR => open_screen(app, "pair"),
        ids::OPEN => open_screen(app, "main"),
        ids::SETTINGS => open_screen(app, "settings"),
        ids::UPDATE => {
            let waiting = app
                .try_state::<AppTray>()
                .is_some_and(|t| t.inputs().update.is_some());
            if waiting {
                // The banner on the main screen offers it.
                open_screen(app, "main");
            } else {
                // Settings > About shows "Checking...", then the result.
                open_screen(app, "about");
                if let Some(updates) = app.try_state::<AppUpdates>().map(|u| u.inner().clone()) {
                    tauri::async_runtime::spawn(async move {
                        updates.check(true).await;
                    });
                }
            }
        }
        ids::QUIT => app.exit(0),
        _ => {}
    }
}
