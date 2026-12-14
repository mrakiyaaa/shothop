//! The user's settings (save folder, keep copies, sound, notifications,
//! start with Windows, image size, extra screenshot folders, the Wireless
//! debugging reminder, whether the setup wizard was done, automatic update
//! checks, receiving from an iPhone), kept in
//! `tauri-plugin-store` as `settings.json`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::iphone::{DEFAULT_PORT, valid_port};
use crate::screenshot::PipelineConfig;
use crate::screenshot::listing::normalize_folder;
use crate::screenshot::resize::{SCALES, valid_scale};

/// File (in the app's data folder) that holds the settings.
pub const SETTINGS_FILE: &str = "settings.json";
/// Key of the settings inside [`SETTINGS_FILE`].
pub const SETTINGS_KEY: &str = "settings";
/// Most extra screenshot folders a user can add.
pub const MAX_CUSTOM_FOLDERS: usize = 10;

/// Everything the Settings screen changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// Save a copy of each screenshot on this PC.
    pub keep_copies: bool,
    /// Where copies go; `None` means the default (Pictures\ShotHop).
    pub save_folder: Option<String>,
    /// Play a short sound for each copied screenshot.
    pub sound: bool,
    /// Show a notification for each copied screenshot.
    pub notifications: bool,
    /// Start ShotHop (in the tray) when Windows starts.
    pub start_with_windows: bool,
    /// Size of the image put on the clipboard: 100, 75 or 50 percent.
    pub image_scale: u8,
    /// Extra phone folders to watch, as full paths.
    pub custom_folders: Vec<String>,
    /// Remind the user to turn off Wireless debugging when a Wi-Fi session
    /// ends ("Don't remind me again" turns it off).
    pub wifi_reminder: bool,
    /// The first-run wizard was finished or skipped.
    pub setup_done: bool,
    /// Check GitHub for a newer ShotHop on start and once a day (FR-21).
    /// Updates are only installed when the user agrees.
    pub check_updates: bool,
    /// Listen for screenshots from an iPhone on the local network (FR-24).
    /// Off by default: nothing listens until the user turns it on.
    pub iphone_receiver: bool,
    /// Port the iPhone receiver listens on (the next free one if it's busy).
    pub iphone_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            keep_copies: true,
            save_folder: None,
            sound: true,
            notifications: true,
            start_with_windows: false,
            image_scale: 100,
            custom_folders: Vec::new(),
            wifi_reminder: true,
            setup_done: false,
            check_updates: true,
            iphone_receiver: false,
            iphone_port: DEFAULT_PORT,
        }
    }
}

impl AppSettings {
    /// Reads settings from stored JSON. A missing or damaged file, or a
    /// value that no longer makes sense, gives the default for that value,
    /// so a bad file never stops the app.
    pub fn from_json(value: Option<Value>) -> Self {
        let mut settings: Self = value
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        settings.image_scale = valid_scale(settings.image_scale);
        settings.custom_folders = dedupe(
            settings
                .custom_folders
                .iter()
                .filter_map(|f| normalize_folder(f).ok())
                .take(MAX_CUSTOM_FOLDERS),
        );
        settings.save_folder = settings.save_folder.filter(|f| is_absolute(f));
        if !valid_port(settings.iphone_port) {
            settings.iphone_port = DEFAULT_PORT;
        }
        settings
    }

    /// Checks settings the user changed and normalises them, or explains
    /// what's wrong in plain English.
    pub fn validated(mut self) -> Result<Self, String> {
        if !SCALES.contains(&self.image_scale) {
            return Err("Pick an image size of 100%, 75% or 50%.".into());
        }
        if !valid_port(self.iphone_port) {
            return Err("Pick an iPhone port from 1024 to 65535.".into());
        }
        let folders = self
            .custom_folders
            .iter()
            .map(|f| normalize_folder(f).map_err(|e| format!("Can't watch that folder: {e}.")))
            .collect::<Result<Vec<_>, _>>()?;
        if folders.len() > MAX_CUSTOM_FOLDERS {
            return Err(format!(
                "ShotHop can watch up to {MAX_CUSTOM_FOLDERS} extra folders."
            ));
        }
        self.custom_folders = dedupe(folders.into_iter());
        self.save_folder = match self.save_folder.map(|f| f.trim().to_owned()) {
            None => None,
            Some(f) if f.is_empty() => None,
            Some(f) if is_absolute(&f) => Some(f),
            Some(_) => {
                return Err("The save folder must be a full path, like C:\\Pictures.".into());
            }
        };
        Ok(self)
    }

    /// The folder copies go to, or `None` when keeping copies is off (or
    /// there's no folder to use).
    pub fn save_dir(&self, default: Option<&Path>) -> Option<PathBuf> {
        if !self.keep_copies {
            return None;
        }
        self.save_folder
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| default.map(Path::to_path_buf))
    }

    /// `base` with the folders, save folder and image size from these settings.
    pub fn apply_to(&self, base: PipelineConfig, default_save: Option<&Path>) -> PipelineConfig {
        PipelineConfig {
            custom_folders: self.custom_folders.clone(),
            save_dir: self.save_dir(default_save),
            scale_percent: self.image_scale,
            ..base
        }
    }
}

fn is_absolute(path: &str) -> bool {
    Path::new(path).is_absolute()
}

fn dedupe(folders: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in folders {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// What the Settings screen shows: the settings plus the default save folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: AppSettings,
    /// Where copies go when no folder is chosen.
    pub default_save_folder: Option<String>,
}

/// Where settings are stored as JSON. The app uses `tauri-plugin-store`;
/// tests use [`MemoryJsonStore`].
pub trait JsonStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<Value>, String>;
    fn save(&self, value: Value) -> Result<(), String>;
}

/// A [`JsonStore`] in memory. Clones share the same value, like two runs of
/// the app sharing one file.
#[derive(Debug, Clone, Default)]
pub struct MemoryJsonStore {
    value: std::sync::Arc<Mutex<Option<Value>>>,
    fail_save: std::sync::Arc<Mutex<bool>>,
}

impl MemoryJsonStore {
    pub fn new(value: Option<Value>) -> Self {
        let store = Self::default();
        *store.value.lock().unwrap_or_else(|e| e.into_inner()) = value;
        store
    }

    /// The stored value.
    pub fn value(&self) -> Option<Value> {
        self.value.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Makes saving fail, like a full disk.
    pub fn fail_saves(&self, fail: bool) {
        *self.fail_save.lock().unwrap_or_else(|e| e.into_inner()) = fail;
    }
}

impl JsonStore for MemoryJsonStore {
    fn load(&self) -> Result<Option<Value>, String> {
        Ok(self.value())
    }

    fn save(&self, value: Value) -> Result<(), String> {
        if *self.fail_save.lock().unwrap_or_else(|e| e.into_inner()) {
            return Err("the disk is full".into());
        }
        *self.value.lock().unwrap_or_else(|e| e.into_inner()) = Some(value);
        Ok(())
    }
}

/// Loads, checks and saves the settings.
pub struct SettingsManager<S> {
    store: S,
    settings: Mutex<AppSettings>,
}

impl<S: JsonStore> SettingsManager<S> {
    /// Loads the stored settings (defaults if there are none or they can't be read).
    pub fn load(store: S) -> Self {
        let settings = match store.load() {
            Ok(value) => AppSettings::from_json(value),
            Err(_) => {
                log::warn!("couldn't read the settings; using the defaults");
                AppSettings::default()
            }
        };
        Self {
            store,
            settings: Mutex::new(settings),
        }
    }

    pub fn get(&self) -> AppSettings {
        self.settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Checks and saves `settings`. Nothing changes if they're invalid or
    /// can't be saved.
    pub fn update(&self, settings: AppSettings) -> Result<AppSettings, String> {
        let settings = settings.validated()?;
        let value = serde_json::to_value(&settings)
            .map_err(|_| "Couldn't save the settings.".to_owned())?;
        self.store.save(value).map_err(|_| {
            log::warn!("couldn't save the settings");
            "Couldn't save the settings. Check there's free space on the disk.".to_owned()
        })?;
        *self.settings.lock().unwrap_or_else(|e| e.into_inner()) = settings.clone();
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults() {
        let s = AppSettings::default();
        assert!(s.keep_copies && s.sound && s.notifications);
        assert!(!s.start_with_windows);
        assert_eq!(s.image_scale, 100);
        // The wizard runs on first start; reminders are on.
        assert!(s.wifi_reminder && !s.setup_done);
        assert!(s.check_updates);
        assert_eq!(AppSettings::from_json(None), s);
    }

    #[test]
    fn serializes_in_camel_case() {
        let json = serde_json::to_value(AppSettings::default()).unwrap();
        assert_eq!(
            json,
            json!({
                "keepCopies": true, "saveFolder": null, "sound": true, "notifications": true,
                "startWithWindows": false, "imageScale": 100, "customFolders": [],
                "wifiReminder": true, "setupDone": false, "checkUpdates": true,
                "iphoneReceiver": false, "iphonePort": 47800
            })
        );
    }

    #[test]
    fn damaged_or_partial_files_fall_back_to_defaults() {
        assert_eq!(
            AppSettings::from_json(Some(json!("garbage"))),
            AppSettings::default()
        );
        // Missing keys take their default; bad values are dropped.
        let s = AppSettings::from_json(Some(json!({
            "sound": false,
            "imageScale": 33,
            "saveFolder": "relative\\path",
            "customFolders": ["/sdcard/Shots/", "not/absolute", "/sdcard/Shots"],
            "somethingNew": 1
        })));
        assert!(!s.sound);
        assert!(s.notifications);
        assert_eq!(s.image_scale, 100);
        assert_eq!(s.save_folder, None);
        assert_eq!(s.custom_folders, ["/sdcard/Shots"]);
        // A file from before the wizard: reminders on, the wizard runs once.
        assert!(s.wifi_reminder && !s.setup_done);
        let s = AppSettings::from_json(Some(json!({ "setupDone": true, "wifiReminder": false })));
        assert!(s.setup_done && !s.wifi_reminder);
        // A file from before updates: automatic checks are on.
        assert!(s.check_updates);
        let s = AppSettings::from_json(Some(json!({ "checkUpdates": false })));
        assert!(!s.check_updates);
        // A file from before iPhone support: the receiver stays off.
        assert!(!s.iphone_receiver);
        assert_eq!(s.iphone_port, 47800);
        let s = AppSettings::from_json(Some(json!({ "iphoneReceiver": true, "iphonePort": 80 })));
        assert!(s.iphone_receiver);
        assert_eq!(s.iphone_port, 47800);
        let s = AppSettings::from_json(Some(json!({ "iphonePort": 50000 })));
        assert_eq!(s.iphone_port, 50000);
    }

    #[test]
    fn validation() {
        let base = AppSettings::default();
        let bad_port = AppSettings {
            iphone_port: 443,
            ..base.clone()
        };
        assert!(bad_port.validated().unwrap_err().contains("1024"));
        let bad_scale = AppSettings {
            image_scale: 60,
            ..base.clone()
        };
        assert!(bad_scale.validated().is_err());

        let bad_folder = AppSettings {
            custom_folders: vec!["Pictures".into()],
            ..base.clone()
        };
        assert!(
            bad_folder
                .validated()
                .unwrap_err()
                .contains("full phone path")
        );

        let too_many = AppSettings {
            custom_folders: (0..11).map(|i| format!("/sdcard/f{i}")).collect(),
            ..base.clone()
        };
        assert!(too_many.validated().is_err());

        let relative_save = AppSettings {
            save_folder: Some("Pictures".into()),
            ..base.clone()
        };
        assert!(relative_save.validated().is_err());

        let ok = AppSettings {
            save_folder: Some("  ".into()),
            custom_folders: vec![
                "/sdcard/A/".into(),
                "/sdcard/A".into(),
                " /sdcard/B ".into(),
            ],
            image_scale: 75,
            ..base
        }
        .validated()
        .unwrap();
        assert_eq!(ok.save_folder, None);
        assert_eq!(ok.custom_folders, ["/sdcard/A", "/sdcard/B"]);
    }

    #[test]
    fn applies_to_the_pipeline() {
        let default = PathBuf::from(r"C:\Users\Me\Pictures\ShotHop");
        let mut s = AppSettings {
            image_scale: 50,
            custom_folders: vec!["/sdcard/X".into()],
            ..AppSettings::default()
        };
        let config = s.apply_to(PipelineConfig::new(None), Some(&default));
        assert_eq!(config.save_dir.as_deref(), Some(default.as_path()));
        assert_eq!(config.scale_percent, 50);
        assert!(config.folders().contains(&"/sdcard/X".to_owned()));

        s.save_folder = Some(r"D:\Shots".into());
        let config = s.apply_to(PipelineConfig::new(None), Some(&default));
        assert_eq!(config.save_dir, Some(PathBuf::from(r"D:\Shots")));

        s.keep_copies = false;
        assert_eq!(
            s.apply_to(PipelineConfig::new(None), Some(&default))
                .save_dir,
            None
        );
    }

    #[test]
    fn settings_persist_across_restarts() {
        let file = MemoryJsonStore::default();
        let first = SettingsManager::load(file.clone());
        let changed = AppSettings {
            keep_copies: false,
            sound: false,
            notifications: false,
            start_with_windows: true,
            image_scale: 75,
            save_folder: Some(r"D:\Shots".into()),
            custom_folders: vec!["/sdcard/Custom".into()],
            wifi_reminder: false,
            setup_done: true,
            check_updates: false,
            iphone_receiver: true,
            iphone_port: 47900,
        };
        assert_eq!(first.update(changed.clone()).unwrap(), changed);

        // A new run reads the same file.
        let second = SettingsManager::load(file.clone());
        assert_eq!(second.get(), changed);
        assert_eq!(file.value().unwrap()["imageScale"], 75);
    }

    #[test]
    fn failed_saves_change_nothing() {
        let file = MemoryJsonStore::default();
        let manager = SettingsManager::load(file.clone());
        file.fail_saves(true);
        let changed = AppSettings {
            sound: false,
            ..AppSettings::default()
        };
        assert!(
            manager
                .update(changed)
                .unwrap_err()
                .contains("Couldn't save")
        );
        assert!(manager.get().sound);
        assert_eq!(file.value(), None);

        // Invalid settings aren't saved either.
        file.fail_saves(false);
        let invalid = AppSettings {
            image_scale: 10,
            ..AppSettings::default()
        };
        assert!(manager.update(invalid).is_err());
        assert_eq!(file.value(), None);
    }

    #[test]
    fn unreadable_store_gives_defaults() {
        struct Broken;
        impl JsonStore for Broken {
            fn load(&self) -> Result<Option<Value>, String> {
                Err("locked".into())
            }
            fn save(&self, _: Value) -> Result<(), String> {
                Err("locked".into())
            }
        }
        assert_eq!(SettingsManager::load(Broken).get(), AppSettings::default());
    }
}
