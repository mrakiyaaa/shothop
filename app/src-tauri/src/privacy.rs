//! Keeps personal data out of logs: the Windows user name, the user's home
//! folder, the computer name and image data are replaced before a line is
//! written and again when logs are exported.

use std::path::Path;

/// Replaces the user's home folder in text.
pub const HOME_MARK: &str = "%USERPROFILE%";
/// Replaces the Windows user name in text.
pub const USER_MARK: &str = "<user>";
/// Replaces the computer name in text.
pub const COMPUTER_MARK: &str = "<computer>";
/// Replaces an inline image (`data:image/...`).
pub const IMAGE_MARK: &str = "<image removed>";

/// Names shorter than this are left alone: replacing every "a" or "jo" in a
/// log would garble it, and such short names can't identify anyone.
const MIN_NAME_CHARS: usize = 3;

/// Finds personal data in text and replaces it with fixed marks.
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// Lowercased paths (every slash style) that become [`HOME_MARK`].
    homes: Vec<Vec<char>>,
    /// Lowercased whole words and their marks.
    words: Vec<(Vec<char>, &'static str)>,
}

impl Redactor {
    /// A redactor for the given user name, home folder and computer name.
    pub fn new(user: Option<&str>, home: Option<&Path>, computer: Option<&str>) -> Self {
        let mut homes = Vec::new();
        if let Some(home) = home.map(|h| h.to_string_lossy().into_owned()) {
            let home = home.trim_end_matches(['\\', '/']).to_owned();
            if home.chars().count() >= MIN_NAME_CHARS {
                let back = home.replace('/', "\\");
                let forward = back.replace('\\', "/");
                // As it appears inside JSON or Rust debug output.
                let escaped = back.replace('\\', "\\\\");
                for variant in [escaped, back, forward] {
                    let lower = lower_chars(&variant);
                    if !homes.contains(&lower) {
                        homes.push(lower);
                    }
                }
            }
        }
        // Longest first, so a longer path wins over a shorter variant.
        homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
        let mut words = Vec::new();
        for (word, mark) in [(user, USER_MARK), (computer, COMPUTER_MARK)] {
            if let Some(word) = word.map(str::trim)
                && word.chars().count() >= MIN_NAME_CHARS
            {
                words.push((lower_chars(word), mark));
            }
        }
        Self { homes, words }
    }

    /// A redactor for the person running ShotHop, from the environment.
    pub fn from_env() -> Self {
        let user = std::env::var("USERNAME").ok();
        let home = dirs::home_dir().or_else(|| std::env::var_os("USERPROFILE").map(Into::into));
        let computer = std::env::var("COMPUTERNAME").ok();
        Self::new(user.as_deref(), home.as_deref(), computer.as_deref())
    }

    /// `text` with the home folder, user name, computer name and inline
    /// images replaced.
    pub fn scrub(&self, text: &str) -> String {
        let mut out = strip_images(text);
        for home in &self.homes {
            out = replace_ci(&out, home, HOME_MARK, false);
        }
        for (word, mark) in &self.words {
            out = replace_ci(&out, word, mark, true);
        }
        out
    }
}

fn lower_chars(s: &str) -> Vec<char> {
    s.chars().flat_map(char::to_lowercase).collect()
}

/// If `needle` (lowercased) starts at byte `start` of `hay`, ignoring case,
/// returns the byte where the match ends.
fn match_at(hay: &str, start: usize, needle: &[char]) -> Option<usize> {
    let mut want = needle.iter();
    let mut next = want.next();
    for (offset, c) in hay[start..].char_indices() {
        let Some(_) = next else {
            return Some(start + offset);
        };
        for lc in c.to_lowercase() {
            match next {
                Some(&w) if w == lc => next = want.next(),
                _ => return None,
            }
        }
    }
    next.is_none().then_some(hay.len())
}

fn is_word_char(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Replaces every case-insensitive match of `needle` with `mark`. With
/// `whole_word`, only matches not touching letters or digits count.
fn replace_ci(hay: &str, needle: &[char], mark: &str, whole_word: bool) -> String {
    if needle.is_empty() {
        return hay.to_owned();
    }
    let mut out = String::with_capacity(hay.len());
    let mut i = 0;
    while i < hay.len() {
        if let Some(end) = match_at(hay, i, needle) {
            let before = hay[..i].chars().next_back();
            let after = hay[end..].chars().next();
            if !whole_word || (!is_word_char(before) && !is_word_char(after)) {
                out.push_str(mark);
                i = end;
                continue;
            }
        }
        let Some(c) = hay[i..].chars().next() else {
            break;
        };
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// Replaces `data:image/...` URLs (up to the next space or quote) with
/// [`IMAGE_MARK`].
fn strip_images(text: &str) -> String {
    const START: &str = "data:image";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = find_ascii_ci(rest, START) {
        out.push_str(&rest[..pos]);
        out.push_str(IMAGE_MARK);
        let tail = &rest[pos..];
        let end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '<' | '>'))
            .unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn find_ascii_ci(hay: &str, needle: &str) -> Option<usize> {
    hay.as_bytes()
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jane() -> Redactor {
        Redactor::new(
            Some("Jane Doe"),
            Some(Path::new(r"C:\Users\Jane Doe")),
            Some("JANES-LAPTOP"),
        )
    }

    #[test]
    fn home_folder_in_any_slash_style_and_case() {
        let r = jane();
        assert_eq!(
            r.scrub(r"saved to C:\Users\Jane Doe\Pictures\ShotHop\a.png"),
            r"saved to %USERPROFILE%\Pictures\ShotHop\a.png"
        );
        assert_eq!(
            r.scrub("c:/users/jane doe/AppData"),
            "%USERPROFILE%/AppData"
        );
        assert_eq!(
            r.scrub(r#"{"path":"C:\\Users\\Jane Doe\\x"}"#),
            r#"{"path":"%USERPROFILE%\\x"}"#
        );
    }

    #[test]
    fn user_and_computer_names_as_whole_words() {
        let r = jane();
        assert_eq!(
            r.scrub("phone of JANE DOE on janes-laptop"),
            "phone of <user> on <computer>"
        );
        // Part of a longer word: left alone.
        assert_eq!(r.scrub("Jane Doexyz"), "Jane Doexyz");
    }

    #[test]
    fn non_english_names() {
        let r = Redactor::new(
            Some("Søren Åberg"),
            Some(Path::new(r"C:\Users\Søren Åberg")),
            None,
        );
        assert_eq!(
            r.scrub(r"C:\USERS\SØREN ÅBERG\Pictures by SØREN ÅBERG"),
            r"%USERPROFILE%\Pictures by <user>"
        );
        let r = Redactor::new(Some("Иван"), None, None);
        assert_eq!(r.scrub("от ИВАН."), "от <user>.");
    }

    #[test]
    fn short_names_are_left_alone() {
        let r = Redactor::new(Some("al"), Some(Path::new("C:")), None);
        assert_eq!(r.scrub("al is a word; C: drive"), "al is a word; C: drive");
    }

    #[test]
    fn images_are_removed() {
        let r = Redactor::default();
        assert_eq!(
            r.scrub(r#"thumb "data:image/jpeg;base64,/9j/4AAQ==" end"#),
            r#"thumb "<image removed>" end"#
        );
        assert_eq!(
            r.scrub("x DATA:IMAGE/png;base64,iVBOR"),
            "x <image removed>"
        );
    }

    #[test]
    fn plain_text_is_unchanged() {
        let r = jane();
        let line = "copied Screenshot_1.png in 512 ms (1080x2400)";
        assert_eq!(r.scrub(line), line);
        assert_eq!(r.scrub(""), "");
    }
}
