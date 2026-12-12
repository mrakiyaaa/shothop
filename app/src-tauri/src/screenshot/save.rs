//! Saving a local copy of each screenshot.

use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

/// The default save folder: `ShotHop` inside the user's Pictures folder
/// (which follows a OneDrive or other redirection of Pictures).
pub fn default_save_dir() -> Option<PathBuf> {
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .map(|pictures| pictures.join("ShotHop"))
}

/// Makes a phone file name safe for Windows: characters Windows forbids
/// become `_`, trailing dots and spaces go, and reserved device names get a
/// prefix.
pub fn sanitize_file_name(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    while clean.ends_with(['.', ' ']) {
        clean.pop();
    }
    if clean.is_empty() {
        return "screenshot.png".into();
    }
    let stem = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        clean.insert_str(0, "shot_");
    }
    clean
}

/// Copies `src` into `dir` as `name`, adding ` (2)`, ` (3)`... if a file with
/// that name already exists. Never overwrites. Returns the new file's path.
pub fn save_copy(src: &Path, dir: &Path, name: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = sanitize_file_name(name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem.to_owned(), format!(".{ext}")),
        _ => (name.clone(), String::new()),
    };
    for n in 1..=10_000u32 {
        let candidate = if n == 1 {
            dir.join(&name)
        } else {
            dir.join(format!("{stem} ({n}){ext}"))
        };
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let copied = std::fs::File::open(src).and_then(|mut s| io::copy(&mut s, &mut file));
                if let Err(e) = copied {
                    drop(file);
                    // Don't leave a half-written copy behind.
                    let _ = std::fs::remove_file(&candidate);
                    return Err(e);
                }
                return Ok(candidate);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many files with the same name",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_file_name("Screenshot_1.png"), "Screenshot_1.png");
        assert_eq!(sanitize_file_name("a:b?c*.png"), "a_b_c_.png");
        assert_eq!(sanitize_file_name("shot. . "), "shot");
        assert_eq!(sanitize_file_name("con.png"), "shot_con.png");
        assert_eq!(sanitize_file_name("COM1"), "shot_COM1");
        assert_eq!(sanitize_file_name("COMMON.png"), "COMMON.png");
        assert_eq!(sanitize_file_name(""), "screenshot.png");
        assert_eq!(sanitize_file_name("a\nb.png"), "a_b.png");
    }

    #[test]
    fn never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.png");
        std::fs::write(&src, b"one").unwrap();
        let dir = tmp.path().join("Pictures").join("ShotHop");

        let first = save_copy(&src, &dir, "Screenshot.png").unwrap();
        std::fs::write(&src, b"two").unwrap();
        let second = save_copy(&src, &dir, "Screenshot.png").unwrap();
        let third = save_copy(&src, &dir, "Screenshot.png").unwrap();

        assert_eq!(first, dir.join("Screenshot.png"));
        assert_eq!(second, dir.join("Screenshot (2).png"));
        assert_eq!(third, dir.join("Screenshot (3).png"));
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        assert_eq!(std::fs::read(&second).unwrap(), b"two");
    }

    #[test]
    fn missing_source_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("out");
        assert!(save_copy(&tmp.path().join("nope.png"), &dir, "x.png").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }

    #[test]
    fn default_dir_ends_in_shothop() {
        if let Some(dir) = default_save_dir() {
            assert!(dir.ends_with("ShotHop"));
        }
    }
}
