//! The real Windows clipboard. This file holds a single test so it never
//! races another clipboard test (Cargo runs test binaries one at a time);
//! every other test uses `MemoryClipboard`.

#[cfg(windows)]
#[test]
fn system_clipboard_holds_the_image_as_png_and_bitmap() {
    use shothop_lib::screenshot::{ClipboardSink, SystemClipboard};

    let mut clipboard = arboard::Clipboard::new().unwrap();
    let previous_text = clipboard.get_text().ok();

    let image = image::RgbaImage::from_fn(5, 3, |x, y| {
        image::Rgba([x as u8 * 40, y as u8 * 80, 7, 255])
    });
    SystemClipboard.set_image(&image).unwrap();

    let back = clipboard.get_image().unwrap();
    assert_eq!((back.width, back.height), (5, 3));
    assert_eq!(back.bytes.len(), 5 * 3 * 4);
    // Top-left and bottom-right pixels survive the round trip.
    assert_eq!(&back.bytes[..4], &[0, 0, 7, 255]);
    assert_eq!(&back.bytes[back.bytes.len() - 4..], &[160, 160, 7, 255]);

    if let Some(text) = previous_text {
        let _ = clipboard.set_text(text);
    }
}
