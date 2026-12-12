//! Decoding a pulled screenshot into pixels for the clipboard.

use std::path::Path;

use image::RgbaImage;

/// Decodes a PNG, JPEG or WebP file (the type comes from its contents, not
/// its name) into 8-bit RGBA pixels.
pub fn decode_file(path: &Path) -> Result<RgbaImage, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| format!("couldn't open the screenshot: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("couldn't read the screenshot: {e}"))?;
    let image = reader
        .decode()
        .map_err(|e| format!("the screenshot isn't a readable image: {e}"))?;
    Ok(image.into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_png_and_jpeg_whatever_the_extension() {
        let dir = tempfile::tempdir().unwrap();
        let img = RgbaImage::from_pixel(3, 2, image::Rgba([10, 20, 30, 255]));

        let png = dir.path().join("a.png");
        img.save_with_format(&png, image::ImageFormat::Png).unwrap();
        let decoded = decode_file(&png).unwrap();
        assert_eq!(decoded.dimensions(), (3, 2));
        assert_eq!(decoded.get_pixel(0, 0).0, [10, 20, 30, 255]);

        // A JPEG saved with a .png name still decodes.
        let jpeg = dir.path().join("b.png");
        image::DynamicImage::ImageRgba8(img)
            .into_rgb8()
            .save_with_format(&jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        assert_eq!(decode_file(&jpeg).unwrap().dimensions(), (3, 2));
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.png");
        std::fs::write(&bad, b"\x89PNG\r\n\x1a\nnot really").unwrap();
        assert!(decode_file(&bad).is_err());
        assert!(decode_file(&dir.path().join("missing.png")).is_err());
    }
}
