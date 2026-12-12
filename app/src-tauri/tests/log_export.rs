//! Log export (FR-22): the zip has the expected files and nothing sensitive.
//!
//! The scan uses the real Windows user name, home folder and computer name of
//! whoever runs the test, read from the environment at run time, so no real
//! name is ever written into the repo, the fixtures or the logs.

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};
    use std::path::PathBuf;

    use log::Level;
    use shothop_lib::logging::format_line;
    use shothop_lib::privacy::Redactor;
    use shothop_lib::support::{AboutInfo, windows_version, write_bundle};
    use zip::ZipArchive;

    /// The real personal values to look for, lowercased, in every form they
    /// could appear in (both slash styles, JSON-escaped).
    fn personal_values() -> Vec<String> {
        let mut values = Vec::new();
        let home: Option<PathBuf> =
            dirs::home_dir().or_else(|| std::env::var_os("USERPROFILE").map(Into::into));
        if let Some(home) = home {
            let back = home.to_string_lossy().replace('/', "\\");
            values.push(back.replace('\\', "/"));
            values.push(back.replace('\\', "\\\\"));
            values.push(back);
        }
        for var in ["USERNAME", "COMPUTERNAME"] {
            if let Ok(v) = std::env::var(var)
                && v.trim().chars().count() >= 3
            {
                values.push(v.trim().to_owned());
            }
        }
        values.into_iter().map(|v| v.to_lowercase()).collect()
    }

    /// Writes log files the way the app does (through `format_line`), from
    /// messages that would leak if nothing scrubbed them: paths under the
    /// real home folder and a preview image. Only the scrubbed lines reach
    /// the files.
    fn write_logs(dir: &std::path::Path, redactor: &Redactor) {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"));
        let save = home.join("Pictures").join("ShotHop");
        let data = home
            .join("AppData")
            .join("Local")
            .join("com.lakshitha.shothop");
        let user = std::env::var("USERNAME").unwrap_or_default();
        let messages = [
            (Level::Info, "ShotHop 0.1.0 started".to_owned()),
            (
                Level::Info,
                "copied Screenshot_20261212-101010.png in 512 ms".to_owned(),
            ),
            (
                Level::Warn,
                format!("couldn't save a copy in {}", save.display()),
            ),
            (
                Level::Warn,
                format!(
                    "store error at {}",
                    data.join("settings.json")
                        .display()
                        .to_string()
                        .replace('\\', "/")
                ),
            ),
            (
                Level::Warn,
                format!("{{\"path\":{:?}}}", data.to_string_lossy()),
            ),
            (Level::Info, format!("started by {user}")),
            (
                Level::Info,
                "preview data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ== ready".to_owned(),
            ),
        ];
        let lines: Vec<String> = messages
            .iter()
            .map(|(level, m)| format_line(redactor, *level, m))
            .collect();
        std::fs::write(dir.join("shothop.log"), lines.join("\n")).unwrap();
        std::fs::write(
            dir.join("shothop_2026-12-11_09-00-00.log"),
            format_line(redactor, Level::Info, "switched to USB"),
        )
        .unwrap();
        // Not a log: left out of the zip.
        std::fs::write(dir.join("notes.txt"), "not a log").unwrap();
    }

    #[test]
    fn export_holds_logs_and_versions_but_nothing_personal() {
        let redactor = Redactor::from_env();
        let dir = tempfile::tempdir().unwrap();
        write_logs(dir.path(), &redactor);

        let about = AboutInfo {
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            windows: windows_version(),
            adb: "1.0.41 (Platform-Tools 37.0.3-16887417)".to_owned(),
            exported: "2026-12-12 10:10:11".to_owned(),
            details: vec![("Image size".to_owned(), "100%".to_owned())],
        };
        let mut out = Cursor::new(Vec::new());
        write_bundle(&mut out, Some(dir.path()), &about, &redactor).unwrap();
        let bytes = out.into_inner();

        let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut names = Vec::new();
        let mut contents = Vec::new();
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            names.push(file.name().unwrap().into_owned());
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            contents.push(data);
        }
        names.sort();
        assert_eq!(
            names,
            [
                "about.txt",
                "logs/shothop.log",
                "logs/shothop_2026-12-11_09-00-00.log"
            ]
        );

        let all: Vec<u8> = contents.concat();
        let text = String::from_utf8(all.clone()).expect("the zip holds text only");
        // The expected information is there.
        assert!(text.contains(&format!("ShotHop: {}", env!("CARGO_PKG_VERSION"))));
        assert!(text.contains("Windows: Windows"), "{text}");
        assert!(text.contains("adb: 1.0.41"));
        assert!(text.contains("copied Screenshot_20261212-101010.png in 512 ms"));
        assert!(text.contains("switched to USB"));

        // Nothing personal, whatever the case.
        let lower = text.to_lowercase();
        let personal = personal_values();
        assert!(
            !personal.is_empty(),
            "no user name or home folder to look for"
        );
        for value in &personal {
            assert!(
                !lower.contains(value.as_str()),
                "the export holds a personal value (user name, home folder or computer name)"
            );
        }
        // No image data: no inline images, no PNG/JPEG/WebP signatures.
        assert!(!lower.contains("data:image"));
        assert!(!lower.contains("base64,"));
        for signature in [&b"\x89PNG"[..], &[0xFF, 0xD8, 0xFF], b"RIFF"] {
            assert!(
                !all.windows(signature.len()).any(|w| w == signature),
                "the export holds image data"
            );
        }
    }
}
