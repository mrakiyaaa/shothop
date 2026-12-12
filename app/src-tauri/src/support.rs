//! Export logs for bug reports (FR-22): a zip with ShotHop's log files and an
//! `about.txt` (app, Windows and adb versions, and settings without paths).
//! Everything goes through [`Redactor`] on the way in, so the zip holds no
//! user name, home folder, computer name or image data.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::privacy::Redactor;

/// Name of the summary file in the zip.
pub const ABOUT_FILE: &str = "about.txt";
/// Folder in the zip that holds the log files.
pub const LOGS_FOLDER: &str = "logs";
/// Most bytes taken from one log file (its end, where the latest lines are).
pub const MAX_LOG_BYTES: u64 = 5_000_000;
/// Most log files put in the zip (newest kept).
pub const MAX_LOG_FILES: usize = 20;

/// What `about.txt` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutInfo {
    pub app_version: String,
    pub windows: String,
    pub adb: String,
    /// When the export was made, local time.
    pub exported: String,
    /// Extra `name: value` lines (settings without paths).
    pub details: Vec<(String, String)>,
}

impl AboutInfo {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "ShotHop logs for a bug report\n\
             No screenshots, file contents, user names or folder paths are included.\n\n\
             ShotHop: {}\nWindows: {}\nadb: {}\nExported: {}\n",
            self.app_version, self.windows, self.adb, self.exported
        );
        if !self.details.is_empty() {
            text.push('\n');
            for (name, value) in &self.details {
                text.push_str(&format!("{name}: {value}\n"));
            }
        }
        text
    }
}

/// The Windows edition and version, for example `Windows 11 Pro 10.0.26100 (64-bit)`.
pub fn windows_version() -> String {
    let info = os_info::get();
    let edition = info.edition().map(|e| format!(" {e}")).unwrap_or_default();
    format!(
        "{}{} {} ({})",
        info.os_type(),
        edition,
        info.version(),
        info.bitness()
    )
}

/// Why an export failed, in plain English.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ExportError {
    #[error("Couldn't write the zip file. Pick another folder and try again.")]
    Write,
    #[error("Couldn't read ShotHop's log files.")]
    ReadLogs,
}

/// ShotHop's log files in `dir` (`*.log`), oldest first, at most
/// [`MAX_LOG_FILES`] (the newest).
pub fn log_files(dir: &Path) -> Result<Vec<PathBuf>, ExportError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // No log folder yet: nothing has been logged.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(ExportError::ReadLogs),
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("log")))
        .map(|p| {
            let modified = p
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (modified, p)
        })
        .collect();
    files.sort();
    let skip = files.len().saturating_sub(MAX_LOG_FILES);
    Ok(files.into_iter().skip(skip).map(|(_, p)| p).collect())
}

/// The last [`MAX_LOG_BYTES`] of a file, as text.
fn read_tail(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if len > MAX_LOG_BYTES {
        file.seek(std::io::SeekFrom::Start(len - MAX_LOG_BYTES))?;
    }
    let mut bytes = Vec::new();
    file.take(MAX_LOG_BYTES).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes the zip: `about.txt` and `logs/<file>.log` for each log file in
/// `log_dir`, all scrubbed by `redactor`. Returns the names in the zip.
pub fn write_bundle<W: Write + Seek>(
    out: W,
    log_dir: Option<&Path>,
    about: &AboutInfo,
    redactor: &Redactor,
) -> Result<Vec<String>, ExportError> {
    let files = match log_dir {
        Some(dir) => log_files(dir)?,
        None => Vec::new(),
    };
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(out);
    let mut names = Vec::new();

    zip.start_file(ABOUT_FILE, options)
        .map_err(|_| ExportError::Write)?;
    zip.write_all(redactor.scrub(&about.to_text()).as_bytes())
        .map_err(|_| ExportError::Write)?;
    names.push(ABOUT_FILE.to_owned());

    for path in files {
        let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        // A log being rotated right now may vanish: skip it.
        let Ok(text) = read_tail(&path) else {
            continue;
        };
        let name = format!("{LOGS_FOLDER}/{}", redactor.scrub(&file_name));
        zip.start_file(name.as_str(), options)
            .map_err(|_| ExportError::Write)?;
        zip.write_all(redactor.scrub(&text).as_bytes())
            .map_err(|_| ExportError::Write)?;
        names.push(name);
    }
    zip.finish().map_err(|_| ExportError::Write)?;
    Ok(names)
}

/// Writes the zip to `path`. A half-written file is removed on failure.
pub fn export_to_file(
    path: &Path,
    log_dir: Option<&Path>,
    about: &AboutInfo,
    redactor: &Redactor,
) -> Result<Vec<String>, ExportError> {
    let file = File::create(path).map_err(|_| ExportError::Write)?;
    let mut writer = BufWriter::new(file);
    let result = write_bundle(&mut writer, log_dir, about, redactor).and_then(|names| {
        writer.flush().map_err(|_| ExportError::Write)?;
        Ok(names)
    });
    if result.is_err() {
        drop(writer);
        let _ = std::fs::remove_file(path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::ZipArchive;

    fn about() -> AboutInfo {
        AboutInfo {
            app_version: "0.1.0".into(),
            windows: "Windows 11 Pro 10.0.26100 (64-bit)".into(),
            adb: "1.0.41 (Platform-Tools 37.0.3)".into(),
            exported: "2026-12-12 10:10:11".into(),
            details: vec![("Image size".into(), "100%".into())],
        }
    }

    fn unzip(bytes: Vec<u8>) -> Vec<(String, String)> {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut f = zip.by_index(i).unwrap();
                let mut text = String::new();
                f.read_to_string(&mut text).unwrap();
                (f.name().unwrap().into_owned(), text)
            })
            .collect()
    }

    #[test]
    fn about_text_lists_versions() {
        let text = about().to_text();
        assert!(text.contains("ShotHop: 0.1.0"));
        assert!(text.contains("Windows: Windows 11 Pro"));
        assert!(text.contains("adb: 1.0.41"));
        assert!(text.contains("Image size: 100%"));
    }

    #[test]
    fn windows_version_names_windows() {
        let v = windows_version();
        assert!(v.contains("Windows"), "{v}");
        assert!(v.contains("bit"), "{v}");
    }

    #[test]
    fn zip_holds_about_and_logs_scrubbed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("shothop.log"),
            "2026-12-12 10:00:00 [INFO] saved in C:\\Users\\Jane Doe\\Pictures\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("shothop_2026-12-11_09-00-00.log"),
            "older by Jane Doe data:image/png;base64,iVBORw0KGgo=\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        let redactor = Redactor::new(
            Some("Jane Doe"),
            Some(Path::new(r"C:\Users\Jane Doe")),
            None,
        );
        let mut out = Cursor::new(Vec::new());
        let names = write_bundle(&mut out, Some(dir.path()), &about(), &redactor).unwrap();
        assert_eq!(names.len(), 3, "{names:?}");
        let files = unzip(out.into_inner());
        let mut got: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        got.sort();
        assert_eq!(
            got,
            [
                "about.txt",
                "logs/shothop.log",
                "logs/shothop_2026-12-11_09-00-00.log"
            ]
        );
        let all: String = files.iter().map(|(_, t)| t.as_str()).collect();
        assert!(!all.contains("Jane"), "{all}");
        assert!(!all.contains("iVBOR"), "{all}");
        assert!(all.contains(r"%USERPROFILE%\Pictures"));
    }

    #[test]
    fn missing_log_folder_gives_just_about() {
        let dir = tempfile::tempdir().unwrap();
        let mut out = Cursor::new(Vec::new());
        let names = write_bundle(
            &mut out,
            Some(&dir.path().join("logs")),
            &about(),
            &Redactor::default(),
        )
        .unwrap();
        assert_eq!(names, ["about.txt"]);
        let mut out = Cursor::new(Vec::new());
        let names = write_bundle(&mut out, None, &about(), &Redactor::default()).unwrap();
        assert_eq!(names, ["about.txt"]);
    }

    #[test]
    fn only_the_end_of_a_huge_log_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let mut big = "x".repeat(MAX_LOG_BYTES as usize + 100);
        big.push_str("LAST LINE");
        std::fs::write(dir.path().join("shothop.log"), big).unwrap();
        let mut out = Cursor::new(Vec::new());
        write_bundle(&mut out, Some(dir.path()), &about(), &Redactor::default()).unwrap();
        let files = unzip(out.into_inner());
        let log = &files
            .iter()
            .find(|(n, _)| n == "logs/shothop.log")
            .unwrap()
            .1;
        assert_eq!(log.len() as u64, MAX_LOG_BYTES);
        assert!(log.ends_with("LAST LINE"));
    }

    #[test]
    fn failed_export_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the zip should go: creating the file fails.
        let target = dir.path().join("taken");
        std::fs::create_dir(&target).unwrap();
        assert_eq!(
            export_to_file(&target, None, &about(), &Redactor::default()),
            Err(ExportError::Write)
        );
        let path = dir.path().join("logs.zip");
        export_to_file(&path, None, &about(), &Redactor::default()).unwrap();
        assert!(path.is_file());
    }
}
