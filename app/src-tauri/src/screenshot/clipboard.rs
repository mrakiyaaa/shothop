//! Putting an image on the Windows clipboard.

use std::borrow::Cow;
use std::time::Duration;

use image::RgbaImage;

/// Where copied screenshots go. The app uses [`SystemClipboard`]; tests use a fake.
///
/// `set_image` blocks, so the pipeline calls it on a blocking thread.
pub trait ClipboardSink: Send + Sync + 'static {
    fn set_image(&self, image: &RgbaImage) -> Result<(), String>;
}

/// How many times to try when another app holds the clipboard open.
const ATTEMPTS: u32 = 5;
const RETRY_DELAY: Duration = Duration::from_millis(60);

/// The real Windows clipboard, through `arboard`. It stores the image both as
/// a PNG and as a `CF_DIBV5` bitmap, so it pastes as a picture in Excel, Word,
/// Teams, Outlook and browsers.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClipboard;

impl ClipboardSink for SystemClipboard {
    fn set_image(&self, image: &RgbaImage) -> Result<(), String> {
        let data = arboard::ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: Cow::Borrowed(image.as_raw()),
        };
        let mut last_error = String::new();
        for attempt in 0..ATTEMPTS {
            if attempt > 0 {
                // Another app (a clipboard manager, Office) may have the clipboard open for a moment.
                std::thread::sleep(RETRY_DELAY);
            }
            match arboard::Clipboard::new().and_then(|mut c| c.set_image(data.clone())) {
                Ok(()) => return Ok(()),
                Err(e) => last_error = clipboard_problem(&e),
            }
        }
        Err(last_error)
    }
}

/// What went wrong with the clipboard, in plain English.
fn clipboard_problem(e: &arboard::Error) -> String {
    match e {
        arboard::Error::ClipboardOccupied => {
            "the clipboard is in use by another app. ShotHop will try again.".into()
        }
        other => format!("couldn't put the screenshot on the clipboard ({other})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_clipboard_is_explained() {
        let busy = clipboard_problem(&arboard::Error::ClipboardOccupied);
        assert_eq!(
            busy,
            "the clipboard is in use by another app. ShotHop will try again."
        );
        let other = clipboard_problem(&arboard::Error::ClipboardNotSupported);
        assert!(
            other.starts_with("couldn't put the screenshot on the clipboard ("),
            "{other}"
        );
    }
}
