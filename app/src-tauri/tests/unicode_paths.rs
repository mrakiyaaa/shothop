//! Windows user names with spaces and non-English letters end up in every
//! folder ShotHop uses (the install folder under %LOCALAPPDATA%, %TEMP%,
//! Pictures, the app's cache). These tests run the bundled adb and the
//! screenshot pipeline from such folders.

#[cfg(test)]
mod unicode_paths {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use shothop_lib::adb::{Adb, Device, DeviceState, ProcessRunner, Transport};
    use shothop_lib::privacy::Redactor;
    use shothop_lib::screenshot::sim::{MemoryClipboard, SimulatedSource, tagged_png};
    use shothop_lib::screenshot::{DEFAULT_FOLDERS, Pipeline, PipelineConfig};

    /// A user folder like `C:\Users\Jörg Müller 张伟`.
    const USER: &str = "Jörg Müller 张伟";

    fn binaries() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries")
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn bundled_adb_runs_from_a_folder_with_spaces_and_non_english_letters() {
        let root = tempfile::tempdir().unwrap();
        let install = root.path().join(USER).join("AppData Local").join("ShotHop");
        std::fs::create_dir_all(&install).unwrap();
        let fetched = binaries().join("adb-x86_64-pc-windows-msvc.exe");
        assert!(fetched.is_file(), "run scripts/fetch-adb.ps1 first");
        std::fs::copy(&fetched, install.join("adb.exe")).unwrap();
        for dll in ["AdbWinApi.dll", "AdbWinUsbApi.dll"] {
            std::fs::copy(binaries().join(dll), install.join(dll)).unwrap();
        }

        // `adb version` runs without starting the adb server.
        let adb = Adb::new(ProcessRunner::new(install.join("adb.exe")));
        let version = adb.version().await.unwrap();
        assert!(version.adb.starts_with("1.0."), "{version:?}");
    }

    #[tokio::test]
    async fn screenshots_copy_and_save_under_a_user_folder_with_non_english_letters() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join(USER);
        let temp = home.join("AppData").join("Local").join("Temp");
        let save = home.join("Pictures").join("ShotHop");
        let history = home
            .join("AppData")
            .join("Local")
            .join("cache")
            .join("recent");
        std::fs::create_dir_all(&temp).unwrap();
        let config = PipelineConfig {
            stable_interval: Duration::from_millis(1),
            temp_root: Some(temp.clone()),
            history_dir: Some(history.clone()),
            ..PipelineConfig::new(Some(save.clone()))
        };
        let source = SimulatedSource::new();
        let clipboard = MemoryClipboard::new();
        let pipeline = Pipeline::new(source.clone(), clipboard.clone(), config, |_| {});
        let phone = Device {
            serial: "R5CT1".into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: None,
            product: None,
        };
        pipeline.tick(Some(&phone)).await;
        // Phone file names can have spaces and non-English letters too.
        let name = "Screenshot 2026-12-13 Ölçü 截图.png";
        source.add(
            &format!("{}/{name}", DEFAULT_FOLDERS[0]),
            tagged_png(6, 4, 3),
        );

        let copied = pipeline.tick(Some(&phone)).await;
        assert_eq!(copied.len(), 1);
        assert_eq!(clipboard.images().len(), 1);
        let saved = PathBuf::from(copied[0].local_path.clone().unwrap());
        assert_eq!(saved, save.join(name));
        assert!(saved.is_file());
        assert!(std::fs::read_dir(&temp).unwrap().next().is_none());
        assert!(pipeline.copy_again(copied[0].id).await.is_ok());
        assert_eq!(pipeline.file_to_show(copied[0].id).unwrap(), saved);
    }

    #[test]
    fn logs_hide_a_user_name_with_spaces_and_non_english_letters() {
        let home = PathBuf::from(format!("C:\\Users\\{USER}"));
        let redactor = Redactor::new(Some(USER), Some(&home), Some("DESKTOP-ÅSA"));
        let line = format!("saved to C:/Users/{USER}/Pictures/ShotHop on DESKTOP-ÅSA for {USER}");
        let scrubbed = redactor.scrub(&line);
        assert!(!scrubbed.contains("Jörg"), "{scrubbed}");
        assert!(!scrubbed.contains("张伟"), "{scrubbed}");
        assert!(!scrubbed.contains("ÅSA"), "{scrubbed}");
        assert!(scrubbed.contains("%USERPROFILE%"), "{scrubbed}");
    }
}
