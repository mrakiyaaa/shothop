//! Logging. The app writes rotating log files with `tauri-plugin-log`
//! ([`plugin`]); dev tools use the stderr logger ([`init`]). Only ShotHop's
//! own messages are kept, and every line goes through [`Redactor`], so logs
//! never contain the user name, the home folder, the computer name or image
//! data, even if a message slips one in.

use std::sync::OnceLock;

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::privacy::Redactor;

/// Name of the log file in the app's log folder (`shothop.log`; older files
/// are renamed `shothop_<date>.log`).
pub const LOG_FILE_NAME: &str = "shothop";
/// A log file is rotated when it reaches this size.
pub const MAX_LOG_BYTES: u128 = 1_000_000;
/// Rotated log files kept besides the current one.
pub const KEEP_LOG_FILES: usize = 4;

fn redactor() -> &'static Redactor {
    static REDACTOR: OnceLock<Redactor> = OnceLock::new();
    REDACTOR.get_or_init(Redactor::from_env)
}

/// Whether a message is ShotHop's own (other crates' messages can hold paths).
pub fn is_own(metadata: &Metadata) -> bool {
    metadata.target().starts_with("shothop")
}

/// One log line: `level message`, with personal data replaced.
pub fn format_line(redactor: &Redactor, level: Level, message: &str) -> String {
    format!("[{level}] {}", redactor.scrub(message))
}

/// The `tauri-plugin-log` plugin: ShotHop's `info` and more serious messages
/// go to `shothop.log` in the app's log folder (rotated at 1 MB, 4 old files
/// kept) and to stdout.
pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
    let timezone = TimezoneStrategy::UseLocal;
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::LogDir {
                file_name: Some(LOG_FILE_NAME.into()),
            }),
            Target::new(TargetKind::Stdout),
        ])
        .level(LevelFilter::Info)
        .filter(is_own)
        .max_file_size(MAX_LOG_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_LOG_FILES))
        .timezone_strategy(timezone.clone())
        .format(move |out, message, record| {
            let now = timezone.get_now();
            out.finish(format_args!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}",
                now.year(),
                u8::from(now.month()),
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
                format_line(redactor(), record.level(), &message.to_string())
            ))
        })
        .build()
}

struct StderrLogger;

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) && is_own(record.metadata()) {
            eprintln!(
                "{}",
                format_line(redactor(), record.level(), &record.args().to_string())
            );
        }
    }

    fn flush(&self) {}
}

static LOGGER: StderrLogger = StderrLogger;

/// Sends ShotHop's `info` and more serious messages to stderr (dev tools).
/// Calling it again does nothing.
pub fn init() {
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn lines_are_scrubbed() {
        let r = Redactor::new(
            Some("Jane Doe"),
            Some(Path::new(r"C:\Users\Jane Doe")),
            None,
        );
        assert_eq!(
            format_line(
                &r,
                Level::Warn,
                r"couldn't save to C:\Users\Jane Doe\Pictures"
            ),
            r"[WARN] couldn't save to %USERPROFILE%\Pictures"
        );
    }

    #[test]
    fn only_own_messages() {
        let own = Metadata::builder().target("shothop_lib::wifi").build();
        let other = Metadata::builder().target("tauri::app").build();
        assert!(is_own(&own));
        assert!(!is_own(&other));
    }
}
