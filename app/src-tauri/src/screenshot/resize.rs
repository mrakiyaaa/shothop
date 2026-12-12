//! Shrinking screenshots before they go on the clipboard (FR-17), and the
//! small previews shown in the window and in notifications.

use std::io::Cursor;
use std::path::Path;

use base64::Engine;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};

/// Image sizes the user can pick, in percent of the original.
pub const SCALES: [u8; 3] = [100, 75, 50];

/// Returns `percent` if it's one of [`SCALES`], else 100.
pub fn valid_scale(percent: u8) -> u8 {
    if SCALES.contains(&percent) {
        percent
    } else {
        100
    }
}

/// Width and height after scaling to `percent`, rounded, never below 1.
pub fn scaled_size(width: u32, height: u32, percent: u8) -> (u32, u32) {
    let scale = |v: u32| -> u32 {
        let scaled = (u64::from(v) * u64::from(percent) + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
    };
    (scale(width), scale(height))
}

/// Shrinks `image` to `percent` of its size. 100 (or any value not in
/// [`SCALES`]) returns it unchanged. Uses a Catmull-Rom filter, which keeps
/// text in screenshots sharp without the ringing of Lanczos.
pub fn scale_image(image: RgbaImage, percent: u8) -> RgbaImage {
    let percent = valid_scale(percent);
    if percent == 100 {
        return image;
    }
    let (width, height) = scaled_size(image.width(), image.height(), percent);
    image::imageops::resize(&image, width, height, FilterType::CatmullRom)
}

/// Longest side of the preview shown in the window's grid.
pub const GRID_THUMB_SIZE: u32 = 200;
/// Longest side of the preview shown in notifications.
pub const TOAST_THUMB_SIZE: u32 = 360;

/// A preview of `image` fitting in a `max` x `max` box (never enlarged).
pub fn thumbnail(image: &RgbaImage, max: u32) -> RgbaImage {
    let (w, h) = image.dimensions();
    let longest = w.max(h).max(1);
    if longest <= max {
        return image.clone();
    }
    let fit = |v: u32| -> u32 {
        let scaled = u64::from(v) * u64::from(max) / u64::from(longest);
        u32::try_from(scaled).unwrap_or(max).max(1)
    };
    image::imageops::thumbnail(image, fit(w), fit(h))
}

/// Encodes `image` as a JPEG (transparent parts become white).
fn jpeg_bytes(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut flat = image::RgbImage::new(image.width(), image.height());
    for (out, px) in flat.pixels_mut().zip(image.pixels()) {
        let [r, g, b, a] = px.0;
        let blend = |c: u8| -> u8 {
            let c = u16::from(c) * u16::from(a) + 255 * (255 - u16::from(a));
            u8::try_from(c / 255).unwrap_or(u8::MAX)
        };
        out.0 = [blend(r), blend(g), blend(b)];
    }
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(flat)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)
        .map_err(|e| format!("couldn't make a preview: {e}"))?;
    Ok(bytes)
}

/// A JPEG preview of `image` as a `data:` URL, for the window's grid.
pub fn thumbnail_data_url(image: &RgbaImage) -> Result<String, String> {
    let bytes = jpeg_bytes(&thumbnail(image, GRID_THUMB_SIZE))?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Writes a JPEG preview of `image` to `path`, for notifications.
pub fn write_thumbnail(image: &RgbaImage, path: &Path) -> Result<(), String> {
    let bytes = jpeg_bytes(&thumbnail(image, TOAST_THUMB_SIZE))?;
    std::fs::write(path, bytes).map_err(|e| format!("couldn't save a preview: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn only_known_scales() {
        assert_eq!(valid_scale(100), 100);
        assert_eq!(valid_scale(75), 75);
        assert_eq!(valid_scale(50), 50);
        assert_eq!(valid_scale(0), 100);
        assert_eq!(valid_scale(60), 100);
        assert_eq!(valid_scale(200), 100);
    }

    #[test]
    fn output_sizes() {
        assert_eq!(scaled_size(1080, 2400, 100), (1080, 2400));
        assert_eq!(scaled_size(1080, 2400, 75), (810, 1800));
        assert_eq!(scaled_size(1080, 2400, 50), (540, 1200));
        // Odd sizes round to the nearest pixel.
        assert_eq!(scaled_size(1081, 2341, 50), (541, 1171));
        assert_eq!(scaled_size(1, 1, 50), (1, 1));

        let img = RgbaImage::new(1080, 2400);
        assert_eq!(scale_image(img.clone(), 75).dimensions(), (810, 1800));
        assert_eq!(scale_image(img.clone(), 50).dimensions(), (540, 1200));
        assert_eq!(scale_image(img.clone(), 100).dimensions(), (1080, 2400));
        assert_eq!(scale_image(img, 33).dimensions(), (1080, 2400));
    }

    /// Mean absolute difference between two images of the same size, per channel.
    fn mean_error(a: &RgbaImage, b: &RgbaImage) -> f64 {
        assert_eq!(a.dimensions(), b.dimensions());
        let total: u64 = a
            .as_raw()
            .iter()
            .zip(b.as_raw())
            .map(|(x, y)| u64::from(x.abs_diff(*y)))
            .sum();
        total as f64 / a.as_raw().len() as f64
    }

    #[test]
    fn smooth_images_keep_their_colours() {
        // A horizontal gradient: after shrinking, each pixel should match
        // the gradient at the same relative position.
        let (w, h) = (400u32, 200u32);
        let gradient = |w: u32, h: u32| {
            RgbaImage::from_fn(w, h, |x, _| {
                let v = ((f64::from(x) + 0.5) / f64::from(w) * 255.0).round() as u8;
                Rgba([v, 255 - v, 128, 255])
            })
        };
        for percent in [75, 50] {
            let out = scale_image(gradient(w, h), percent);
            let expected = gradient(out.width(), out.height());
            let err = mean_error(&out, &expected);
            assert!(err < 1.5, "{percent}%: mean error {err}");
        }
    }

    #[test]
    fn fine_detail_averages_instead_of_aliasing() {
        // One-pixel black and white stripes shrunk by half should turn into
        // mid grey, not into solid black or white.
        let stripes = RgbaImage::from_fn(200, 100, |x, _| {
            if x % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let out = scale_image(stripes, 50);
        let mean: f64 = out.pixels().map(|p| f64::from(p.0[0])).sum::<f64>()
            / f64::from(out.width() * out.height());
        assert!((mean - 127.5).abs() < 20.0, "mean {mean}");
    }

    #[test]
    fn text_edges_stay_sharp() {
        // A hard black/white edge stays within about two pixels after shrinking.
        let edge = RgbaImage::from_fn(400, 10, |x, _| {
            if x < 200 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let out = scale_image(edge, 50);
        let row: Vec<u8> = (0..out.width()).map(|x| out.get_pixel(x, 2).0[0]).collect();
        let blurred = row.iter().filter(|v| **v > 20 && **v < 235).count();
        assert!(blurred <= 3, "{blurred} grey pixels at the edge");
        assert!(row[..95].iter().all(|v| *v <= 20));
        assert!(row[105..].iter().all(|v| *v >= 235));
    }

    #[test]
    fn thumbnails_fit_the_box() {
        let tall = RgbaImage::from_pixel(1080, 2400, Rgba([10, 20, 30, 255]));
        assert_eq!(thumbnail(&tall, 200).dimensions(), (90, 200));
        let wide = RgbaImage::from_pixel(2400, 1080, Rgba([10, 20, 30, 255]));
        assert_eq!(thumbnail(&wide, 360).dimensions(), (360, 162));
        let small = RgbaImage::from_pixel(50, 80, Rgba([10, 20, 30, 255]));
        assert_eq!(thumbnail(&small, 200).dimensions(), (50, 80));
    }

    #[test]
    fn previews_are_jpegs() {
        let img = RgbaImage::from_pixel(1080, 2400, Rgba([200, 100, 50, 128]));
        let url = thumbnail_data_url(&img).unwrap();
        let data = url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap();
        let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (90, 200));
        // Small enough to send to the window with every screenshot.
        assert!(bytes.len() < 20_000, "{} bytes", bytes.len());

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.jpg");
        write_thumbnail(&img, &path).unwrap();
        let decoded = image::open(&path).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (162, 360));
    }
}
