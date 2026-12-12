//! Shell scripts the watcher runs on the phone, and parsers for their output.
//!
//! Every script ends by printing [`END_MARKER`]. Output without it means the
//! call failed part-way (phone unplugged, adb error), so it's never mistaken
//! for an empty folder.

use super::{FileInfo, Listing, SourceError};

/// The last line of every script's output.
pub const END_MARKER: &str = "__SHOTHOP_END__";

/// Starts a folder section in the listing output.
const FOLDER_PREFIX: char = '>';
/// Says a folder exists but couldn't be read.
const UNREADABLE_PREFIX: char = '!';
/// Starts the first line of the listing: the phone's hardware serial.
const PHONE_ID_PREFIX: char = '@';

/// Hardware serials that many phones share, so they can't tell phones apart.
const SHARED_SERIALS: [&str; 4] = ["unknown", "0123456789abcdef", "0123456789", "1234567890"];

/// Checks a hardware serial (`ro.serialno`) is usable as a phone's identity:
/// not empty, not a placeholder many phones share, printable ASCII only.
pub fn valid_phone_id(id: &str) -> Option<String> {
    let id = id.trim();
    let usable = id.len() >= 4
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_graphic())
        && !SHARED_SERIALS.contains(&id.to_ascii_lowercase().as_str());
    usable.then(|| id.to_owned())
}

/// Checks a screenshot folder path and normalises it (no trailing `/`).
/// Folders must be absolute phone paths without line breaks or NUL bytes.
pub fn normalize_folder(folder: &str) -> Result<String, String> {
    let trimmed = folder.trim();
    if !trimmed.starts_with('/') {
        return Err(format!(
            "\"{trimmed}\" isn't a full phone path (it should start with /)"
        ));
    }
    if trimmed.contains(['\n', '\r', '\0']) {
        return Err("folder paths can't contain line breaks".into());
    }
    let normalized = trimmed.trim_end_matches('/');
    if normalized.is_empty() {
        return Err("the phone's root folder can't be watched".into());
    }
    Ok(normalized.to_owned())
}

/// Quotes `s` for the phone's `sh`.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// One script that prints the phone's hardware serial (`@serial`), then
/// lists every folder: a `>folder` line, then one file name per line.
/// Missing folders print nothing; unreadable ones print `!folder`.
///
/// The hardware serial identifies the phone whatever its adb serial is
/// (USB serial, `ip:port` that changes when Wi-Fi reconnects on a new port,
/// or an mDNS name), so the screenshot baseline follows the phone.
pub fn list_script(folders: &[String]) -> String {
    let quoted: Vec<String> = folders.iter().map(|f| shell_quote(f)).collect();
    format!(
        "echo \"{PHONE_ID_PREFIX}$(getprop ro.serialno 2>/dev/null)\"; for d in {}; do if [ -d \"$d\" ]; then echo \"{FOLDER_PREFIX}$d\"; \
         ls -1 \"$d\" || echo \"{UNREADABLE_PREFIX}$d\"; fi; done; echo {END_MARKER}",
        quoted.join(" ")
    )
}

/// Parses [`list_script`] output into the phone's identity and full file paths.
pub fn parse_list(output: &str) -> Result<Listing, SourceError> {
    let body = strip_marker(output)?;
    let mut folder: Option<&str> = None;
    let mut paths = Vec::new();
    let mut folders = Vec::new();
    let mut phone_id = None;
    for line in body.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if folder.is_none()
            && let Some(id) = line.strip_prefix(PHONE_ID_PREFIX)
        {
            // Only before the first folder: a file name may start with `@`.
            phone_id = valid_phone_id(id);
        } else if let Some(dir) = line.strip_prefix(FOLDER_PREFIX) {
            folder = Some(dir);
            folders.push(dir.to_owned());
        } else if let Some(dir) = line.strip_prefix(UNREADABLE_PREFIX) {
            return Err(SourceError::Failed(format!(
                "the phone wouldn't list the folder {dir}"
            )));
        } else if line.is_empty() {
            continue;
        } else {
            let dir = folder.ok_or_else(|| {
                SourceError::Parse(format!("file name before any folder: {line:?}"))
            })?;
            paths.push(format!("{dir}/{line}"));
        }
    }
    Ok(Listing {
        phone_id,
        paths,
        folders,
    })
}

/// One script that prints `size mtime path` for each existing path.
pub fn stat_script(paths: &[String]) -> String {
    let quoted: Vec<String> = paths.iter().map(|p| shell_quote(p)).collect();
    format!(
        "stat -c '%s %Y %n' {} 2>/dev/null; echo {END_MARKER}",
        quoted.join(" ")
    )
}

/// Parses [`stat_script`] output. Lines that don't parse are skipped.
pub fn parse_stat(output: &str) -> Result<Vec<FileInfo>, SourceError> {
    let body = strip_marker(output)?;
    Ok(body
        .lines()
        .filter_map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let (size, rest) = line.split_once(' ')?;
            let (mtime, path) = rest.split_once(' ')?;
            Some(FileInfo {
                path: path.to_owned(),
                size: size.parse().ok()?,
                mtime: mtime.parse().ok()?,
            })
        })
        .collect())
}

/// Returns the output before the end marker, or an error if it's missing.
fn strip_marker(output: &str) -> Result<&str, SourceError> {
    let trimmed = output.trim_end();
    let body = trimmed
        .strip_suffix(END_MARKER)
        .filter(|before| before.is_empty() || before.ends_with('\n'))
        .ok_or_else(|| {
            let last = trimmed.lines().last().unwrap_or("").trim();
            SourceError::Failed(format!(
                "the phone's answer was cut off (last line: {last:?})"
            ))
        })?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn list_script_quotes_every_folder_and_ends_with_the_marker() {
        let script = list_script(&folders(&[
            "/sdcard/Pictures/Screenshots",
            "/sdcard/It's mine",
        ]));
        assert!(script.starts_with(
            "echo \"@$(getprop ro.serialno 2>/dev/null)\"; \
             for d in '/sdcard/Pictures/Screenshots' '/sdcard/It'\\''s mine'; do"
        ));
        assert!(script.ends_with("echo __SHOTHOP_END__"));
    }

    #[test]
    fn parses_folders_and_files() {
        let out = "@R5CT1234ABC\r\n\
                   >/sdcard/Pictures/Screenshots\r\n\
                   Screenshot_20261212-101010.png\r\n\
                   Screenshot 2.png\r\n\
                   >/sdcard/DCIM/Screenshots\r\n\
                   Screenshot_20261212_101011_com.app.jpg\r\n\
                   __SHOTHOP_END__\r\n";
        let listing = parse_list(out).unwrap();
        assert_eq!(listing.phone_id.as_deref(), Some("R5CT1234ABC"));
        assert_eq!(
            listing.paths,
            [
                "/sdcard/Pictures/Screenshots/Screenshot_20261212-101010.png",
                "/sdcard/Pictures/Screenshots/Screenshot 2.png",
                "/sdcard/DCIM/Screenshots/Screenshot_20261212_101011_com.app.jpg",
            ]
        );
        assert_eq!(
            listing.folders,
            ["/sdcard/Pictures/Screenshots", "/sdcard/DCIM/Screenshots"]
        );
    }

    #[test]
    fn missing_or_empty_folders_are_empty() {
        let missing = parse_list("__SHOTHOP_END__\n").unwrap();
        assert!(missing.paths.is_empty());
        assert!(missing.folders.is_empty(), "a missing folder isn't listed");
        let empty = parse_list(">/sdcard/Screenshots\n__SHOTHOP_END__").unwrap();
        assert!(empty.paths.is_empty());
        assert_eq!(empty.folders, ["/sdcard/Screenshots"]);
    }

    #[test]
    fn phone_id_is_read_only_before_the_first_folder() {
        let out = "@\n>/sdcard/Screenshots\n@odd name.png\n__SHOTHOP_END__\n";
        let listing = parse_list(out).unwrap();
        assert_eq!(listing.phone_id, None);
        assert_eq!(listing.paths, ["/sdcard/Screenshots/@odd name.png"]);
    }

    #[test]
    fn shared_or_odd_serials_are_not_identities() {
        assert_eq!(valid_phone_id(" HW1234 \r").as_deref(), Some("HW1234"));
        for bad in [
            "",
            "unknown",
            "0123456789ABCDEF",
            "abc",
            "has space",
            "\u{e9}t\u{e9}12",
        ] {
            assert_eq!(valid_phone_id(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn output_without_the_marker_is_an_error() {
        for out in [
            "",
            "error: device 'R5CT' not found\n",
            ">/sdcard/Screenshots\nScreenshot_1.png\n",
            ">/sdcard/Screenshots\nScreenshot_1.png__SHOTHOP_END__\n",
        ] {
            assert!(
                matches!(parse_list(out), Err(SourceError::Failed(_))),
                "{out:?} should fail"
            );
        }
    }

    #[test]
    fn unreadable_folder_is_an_error() {
        let out = ">/sdcard/Screenshots\n!/sdcard/Screenshots\n__SHOTHOP_END__\n";
        assert!(matches!(parse_list(out), Err(SourceError::Failed(_))));
    }

    #[test]
    fn file_before_folder_is_a_parse_error() {
        assert!(matches!(
            parse_list("stray\n__SHOTHOP_END__\n"),
            Err(SourceError::Parse(_))
        ));
    }

    #[test]
    fn stat_script_and_parser() {
        let script = stat_script(&folders(&["/sdcard/Screenshots/a b.png"]));
        assert_eq!(
            script,
            "stat -c '%s %Y %n' '/sdcard/Screenshots/a b.png' 2>/dev/null; echo __SHOTHOP_END__"
        );
        let out = "1234 1765500000 /sdcard/Screenshots/a b.png\r\n\
                   garbage\r\n\
                   0 1765500001 /sdcard/Screenshots/c.png\r\n\
                   __SHOTHOP_END__\r\n";
        assert_eq!(
            parse_stat(out).unwrap(),
            [
                FileInfo {
                    path: "/sdcard/Screenshots/a b.png".into(),
                    size: 1234,
                    mtime: 1_765_500_000
                },
                FileInfo {
                    path: "/sdcard/Screenshots/c.png".into(),
                    size: 0,
                    mtime: 1_765_500_001
                },
            ]
        );
        assert!(parse_stat("1 2 /x.png\n").is_err());
    }

    #[test]
    fn folder_normalisation() {
        assert_eq!(
            normalize_folder(" /sdcard/My Shots/ ").unwrap(),
            "/sdcard/My Shots"
        );
        assert!(normalize_folder("sdcard/Shots").is_err());
        assert!(normalize_folder("/").is_err());
        assert!(normalize_folder("/sdcard/a\nb").is_err());
    }
}
