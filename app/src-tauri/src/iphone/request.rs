//! Reading an upload: content type, multipart bodies, the image inside,
//! the phone's name, and how often uploads may come.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Largest upload accepted: a full-resolution PNG screenshot of an iPhone
/// Pro Max is about 5 MB, so this leaves room without letting one request
/// use much memory.
pub const MAX_BODY_BYTES: usize = 25 * 1024 * 1024;

/// At most this many uploads per [`RATE_WINDOW`].
pub const MAX_UPLOADS_PER_WINDOW: usize = 2;
pub const RATE_WINDOW: Duration = Duration::from_secs(1);

/// Longest phone name kept from the `X-ShotHop-Device` header.
pub const MAX_DEVICE_NAME: usize = 40;

/// The name shown when the phone doesn't send one.
pub const DEFAULT_DEVICE_NAME: &str = "iPhone";

/// Image formats the receiver takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
}

impl ImageKind {
    pub fn extension(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Jpeg => "jpg",
        }
    }
}

/// Why an upload was refused, with the JSON error code and a message the
/// shortcut shows as is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

impl Rejection {
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    fn heic() -> Self {
        Self::new(
            415,
            "heic",
            "HEIC photos aren't supported. Convert the image to PNG first (the shortcut's Convert Image action).",
        )
    }

    fn unsupported() -> Self {
        Self::new(
            415,
            "unsupported_type",
            "Send a PNG or JPEG image (Content-Type image/png or image/jpeg, or multipart/form-data with one image).",
        )
    }

    fn not_an_image() -> Self {
        Self::new(
            415,
            "not_an_image",
            "That isn't a PNG or JPEG image. Convert it to PNG first.",
        )
    }

    pub fn too_large() -> Self {
        Self::new(
            413,
            "too_large",
            format!(
                "The image is larger than {} MB.",
                MAX_BODY_BYTES / (1024 * 1024)
            ),
        )
    }
}

/// What the `Content-Type` header says the body is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyType {
    Image(ImageKind),
    Multipart { boundary: String },
}

/// The media type of a `Content-Type` value, lowercase, without parameters.
fn media_type(value: &str) -> String {
    value
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn is_heic_type(media: &str) -> bool {
    matches!(
        media,
        "image/heic" | "image/heif" | "image/heic-sequence" | "image/heif-sequence"
    )
}

fn image_type(media: &str) -> Option<ImageKind> {
    match media {
        "image/png" => Some(ImageKind::Png),
        "image/jpeg" | "image/jpg" | "image/pjpeg" => Some(ImageKind::Jpeg),
        _ => None,
    }
}

/// Reads the `Content-Type` header of an upload.
pub fn body_type(content_type: Option<&str>) -> Result<BodyType, Rejection> {
    let value = content_type.ok_or_else(Rejection::unsupported)?;
    let media = media_type(value);
    if let Some(kind) = image_type(&media) {
        return Ok(BodyType::Image(kind));
    }
    if is_heic_type(&media) {
        return Err(Rejection::heic());
    }
    if media == "multipart/form-data" {
        let boundary = parameter(value, "boundary").ok_or_else(|| {
            Rejection::new(400, "bad_request", "The multipart body has no boundary.")
        })?;
        return Ok(BodyType::Multipart { boundary });
    }
    Err(Rejection::unsupported())
}

/// A parameter of a header value (`name=value` or `name="value"`).
fn parameter(value: &str, name: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|part| {
        let (key, val) = part.split_once('=')?;
        if !key.trim().eq_ignore_ascii_case(name) {
            return None;
        }
        let val = val.trim().trim_matches('"');
        (!val.is_empty() && val.len() <= 200).then(|| val.to_owned())
    })
}

/// What the bytes are: PNG and JPEG by their signatures, HEIC by its
/// `ftyp` box.
pub fn sniff(bytes: &[u8]) -> Result<ImageKind, Rejection> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(ImageKind::Png);
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Ok(ImageKind::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if [
            b"heic", b"heix", b"hevc", b"heim", b"heis", b"mif1", b"msf1",
        ]
        .iter()
        .any(|b| brand == *b)
        {
            return Err(Rejection::heic());
        }
    }
    Err(Rejection::not_an_image())
}

/// The image in an upload body: the body itself, or the one image part of
/// a multipart body. The bytes must really be the image type sent.
pub fn extract_image(body_type: &BodyType, body: &[u8]) -> Result<(ImageKind, Vec<u8>), Rejection> {
    match body_type {
        BodyType::Image(_) => {
            // The bytes decide; a PNG sent as image/jpeg is still a PNG.
            let kind = sniff(body)?;
            Ok((kind, body.to_vec()))
        }
        BodyType::Multipart { boundary } => {
            let parts = multipart_parts(body, boundary)?;
            let mut images = parts
                .into_iter()
                .filter(|p| p.is_file_or_image())
                .collect::<Vec<_>>();
            match images.len() {
                0 => Err(Rejection::new(
                    400,
                    "no_image",
                    "The upload has no image in it.",
                )),
                1 => {
                    let part = images.remove(0);
                    if part.content_type.as_deref().is_some_and(is_heic_type) {
                        return Err(Rejection::heic());
                    }
                    let kind = sniff(&part.body)?;
                    Ok((kind, part.body))
                }
                _ => Err(Rejection::new(
                    400,
                    "too_many_images",
                    "Send one image at a time.",
                )),
            }
        }
    }
}

/// One part of a multipart body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    /// Its `Content-Type`, lowercase, without parameters.
    content_type: Option<String>,
    /// Has a `filename` in `Content-Disposition`.
    has_filename: bool,
    body: Vec<u8>,
}

impl Part {
    fn is_file_or_image(&self) -> bool {
        self.has_filename
            || self
                .content_type
                .as_deref()
                .is_some_and(|t| t.starts_with("image/"))
    }
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// Splits a `multipart/form-data` body (RFC 7578) into its parts.
fn multipart_parts(body: &[u8], boundary: &str) -> Result<Vec<Part>, Rejection> {
    let bad = || Rejection::new(400, "bad_request", "The multipart body is damaged.");
    let delimiter = format!("--{boundary}");
    let delimiter = delimiter.as_bytes();
    let mut pos = find(body, delimiter, 0).ok_or_else(bad)? + delimiter.len();
    let mut parts = Vec::new();
    loop {
        // After a delimiter: "--" ends the body, else CRLF and a part.
        if body[pos..].starts_with(b"--") {
            return Ok(parts);
        }
        if !body[pos..].starts_with(b"\r\n") {
            return Err(bad());
        }
        pos += 2;
        let headers_end = find(body, b"\r\n\r\n", pos).ok_or_else(bad)?;
        let headers = std::str::from_utf8(&body[pos..headers_end]).map_err(|_| bad())?;
        let content_start = headers_end + 4;
        let mut next_delimiter = Vec::with_capacity(delimiter.len() + 2);
        next_delimiter.extend_from_slice(b"\r\n");
        next_delimiter.extend_from_slice(delimiter);
        let content_end = find(body, &next_delimiter, content_start).ok_or_else(bad)?;

        let mut content_type = None;
        let mut has_filename = false;
        for line in headers.split("\r\n") {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let name = name.trim();
            if name.eq_ignore_ascii_case("content-type") {
                content_type = Some(media_type(value));
            } else if name.eq_ignore_ascii_case("content-disposition") {
                has_filename = value
                    .split(';')
                    .any(|p| p.trim().to_ascii_lowercase().starts_with("filename"));
            }
        }
        parts.push(Part {
            content_type,
            has_filename,
            body: body[content_start..content_end].to_vec(),
        });
        if parts.len() > 8 {
            return Err(Rejection::new(
                400,
                "too_many_parts",
                "The upload has too many parts.",
            ));
        }
        pos = content_end + next_delimiter.len();
    }
}

/// The phone's name from the `X-ShotHop-Device` header: printable
/// characters only, at most [`MAX_DEVICE_NAME`], or "iPhone".
pub fn device_name(header: Option<&str>) -> String {
    let name: String = header
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_DEVICE_NAME)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        DEFAULT_DEVICE_NAME.to_owned()
    } else {
        name.to_owned()
    }
}

/// Allows at most [`MAX_UPLOADS_PER_WINDOW`] uploads in any [`RATE_WINDOW`].
#[derive(Debug, Default)]
pub struct RateLimiter {
    recent: VecDeque<Instant>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts an upload at `now` if it's allowed; returns false (and counts
    /// nothing) when the limit is reached.
    pub fn allow(&mut self, now: Instant) -> bool {
        while self
            .recent
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= RATE_WINDOW)
        {
            self.recent.pop_front();
        }
        if self.recent.len() >= MAX_UPLOADS_PER_WINDOW {
            return false;
        }
        self.recent.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2];
    const HEIC: &[u8] = b"\0\0\0\x18ftypheic\0\0\0\0";

    #[test]
    fn content_types() {
        assert_eq!(
            body_type(Some("image/png")),
            Ok(BodyType::Image(ImageKind::Png))
        );
        assert_eq!(
            body_type(Some("IMAGE/JPEG; charset=binary")),
            Ok(BodyType::Image(ImageKind::Jpeg))
        );
        assert_eq!(
            body_type(Some("image/jpg")),
            Ok(BodyType::Image(ImageKind::Jpeg))
        );
        assert_eq!(
            body_type(Some("multipart/form-data; boundary=\"abc123\"")),
            Ok(BodyType::Multipart {
                boundary: "abc123".into()
            })
        );
        assert_eq!(
            body_type(Some("multipart/form-data")).unwrap_err().code,
            "bad_request"
        );
    }

    #[test]
    fn other_content_types_are_refused_clearly() {
        for t in [
            None,
            Some("text/plain"),
            Some("application/json"),
            Some("application/octet-stream"),
            Some("image/gif"),
            Some("application/x-www-form-urlencoded"),
        ] {
            let r = body_type(t).unwrap_err();
            assert_eq!((r.status, r.code), (415, "unsupported_type"), "{t:?}");
            assert!(r.message.contains("PNG or JPEG"));
        }
    }

    #[test]
    fn heic_senders_are_told_to_convert_to_png() {
        for t in ["image/heic", "image/heif"] {
            let r = body_type(Some(t)).unwrap_err();
            assert_eq!((r.status, r.code), (415, "heic"));
            assert!(r.message.contains("Convert the image to PNG"));
        }
        // HEIC bytes sent as image/png.
        let r = extract_image(&BodyType::Image(ImageKind::Png), HEIC).unwrap_err();
        assert_eq!(r.code, "heic");
    }

    #[test]
    fn the_bytes_must_be_an_image() {
        assert_eq!(sniff(PNG), Ok(ImageKind::Png));
        assert_eq!(sniff(JPEG), Ok(ImageKind::Jpeg));
        assert_eq!(sniff(b"GIF89a").unwrap_err().code, "not_an_image");
        assert_eq!(sniff(b"").unwrap_err().code, "not_an_image");
        // A PNG labelled JPEG is taken as the PNG it is.
        let (kind, bytes) = extract_image(&BodyType::Image(ImageKind::Jpeg), PNG).unwrap();
        assert_eq!(kind, ImageKind::Png);
        assert_eq!(bytes, PNG);
    }

    fn multipart(parts: &[(&str, &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (headers, content) in parts {
            body.extend_from_slice(b"--XyZ\r\n");
            body.extend_from_slice(headers.as_bytes());
            body.extend_from_slice(b"\r\n\r\n");
            body.extend_from_slice(content);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(b"--XyZ--\r\n");
        body
    }

    fn mp() -> BodyType {
        BodyType::Multipart {
            boundary: "XyZ".into(),
        }
    }

    #[test]
    fn multipart_with_one_image() {
        let body = multipart(&[
            (
                "Content-Disposition: form-data; name=\"note\"",
                b"hello".as_slice(),
            ),
            (
                "Content-Disposition: form-data; name=\"file\"; filename=\"shot.png\"\r\nContent-Type: image/png",
                PNG,
            ),
        ]);
        let (kind, bytes) = extract_image(&mp(), &body).unwrap();
        assert_eq!(kind, ImageKind::Png);
        assert_eq!(bytes, PNG);
    }

    #[test]
    fn multipart_image_may_contain_crlf() {
        let content = b"\x89PNG\r\n\x1a\n\r\n--Xy\r\nmore".as_slice();
        let body = multipart(&[(
            "Content-Disposition: form-data; name=\"f\"; filename=\"a.png\"",
            content,
        )]);
        assert_eq!(extract_image(&mp(), &body).unwrap().1, content);
    }

    #[test]
    fn multipart_needs_exactly_one_image() {
        let none = multipart(&[(
            "Content-Disposition: form-data; name=\"a\"",
            b"x".as_slice(),
        )]);
        assert_eq!(extract_image(&mp(), &none).unwrap_err().code, "no_image");
        let two = multipart(&[
            (
                "Content-Disposition: form-data; name=\"a\"; filename=\"1.png\"",
                PNG,
            ),
            (
                "Content-Disposition: form-data; name=\"b\"; filename=\"2.png\"",
                PNG,
            ),
        ]);
        assert_eq!(
            extract_image(&mp(), &two).unwrap_err().code,
            "too_many_images"
        );
        let heic = multipart(&[(
            "Content-Disposition: form-data; name=\"a\"; filename=\"1.heic\"\r\nContent-Type: image/heic",
            HEIC,
        )]);
        assert_eq!(extract_image(&mp(), &heic).unwrap_err().code, "heic");
    }

    #[test]
    fn damaged_multipart_is_refused() {
        for body in [
            b"no boundary here".as_slice(),
            b"--XyZ\r\nContent-Type: image/png\r\n\r\nunterminated".as_slice(),
            b"--XyZ garbage".as_slice(),
        ] {
            assert_eq!(extract_image(&mp(), body).unwrap_err().code, "bad_request");
        }
    }

    #[test]
    fn device_names() {
        assert_eq!(device_name(None), "iPhone");
        assert_eq!(device_name(Some("  ")), "iPhone");
        assert_eq!(device_name(Some("Akila’s iPhone")), "Akila’s iPhone");
        assert_eq!(device_name(Some("a\r\nb\0c")), "abc");
        assert_eq!(device_name(Some(&"x".repeat(100))).chars().count(), 40);
    }

    #[test]
    fn at_most_two_uploads_per_second() {
        let start = Instant::now();
        let mut limit = RateLimiter::new();
        assert!(limit.allow(start));
        assert!(limit.allow(start + Duration::from_millis(100)));
        assert!(!limit.allow(start + Duration::from_millis(200)));
        assert!(!limit.allow(start + Duration::from_millis(999)));
        // One second after the first, one slot is free again.
        assert!(limit.allow(start + Duration::from_millis(1000)));
        assert!(!limit.allow(start + Duration::from_millis(1050)));
        assert!(limit.allow(start + Duration::from_millis(1100)));
        // A refused upload doesn't use a slot.
        assert!(limit.allow(start + Duration::from_secs(5)));
        assert!(limit.allow(start + Duration::from_secs(5)));
    }

    #[test]
    fn too_large_message() {
        let r = Rejection::too_large();
        assert_eq!((r.status, r.code), (413, "too_large"));
        assert!(r.message.contains("25 MB"));
    }
}
