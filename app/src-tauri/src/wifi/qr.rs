//! QR pairing credentials and the QR code itself, the way Android Studio
//! does it: the phone scans `WIFI:T:ADB;S:<name>;P:<password>;;`, then
//! advertises `<name>` as an `_adb-tls-pairing._tcp` service.

use qrcode::QrCode;
use qrcode::render::svg;

/// Letters and digits used for the name and password: no characters the
/// QR `WIFI:` format would need to escape (`\ ; , : "`).
const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The service name and password one QR pairing uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrCredentials {
    /// `shothop-` plus 10 random characters.
    pub name: String,
    /// 12 random characters.
    pub password: String,
}

impl QrCredentials {
    /// New random credentials.
    pub fn generate() -> Result<Self, String> {
        Ok(Self {
            name: format!("shothop-{}", random_string(10)?),
            password: random_string(12)?,
        })
    }

    /// The text the QR code holds.
    pub fn payload(&self) -> String {
        format!("WIFI:T:ADB;S:{};P:{};;", self.name, self.password)
    }
}

/// `len` characters from [`ALPHABET`], from the operating system's random source.
fn random_string(len: usize) -> Result<String, String> {
    let mut bytes = vec![0u8; len];
    getrandom::fill(&mut bytes).map_err(|e| format!("couldn't make a random password: {e}"))?;
    // 62 doesn't divide 256, so skip the top values to avoid bias.
    let limit = 256 - (256 % ALPHABET.len());
    let mut out = String::with_capacity(len);
    let mut pool = bytes;
    while out.len() < len {
        for b in pool.iter().copied() {
            if usize::from(b) < limit && out.len() < len {
                out.push(char::from(ALPHABET[usize::from(b) % ALPHABET.len()]));
            }
        }
        if out.len() < len {
            pool = vec![0u8; len];
            getrandom::fill(&mut pool)
                .map_err(|e| format!("couldn't make a random password: {e}"))?;
        }
    }
    Ok(out)
}

/// The QR code for `payload` as an SVG document (dark modules on white, with
/// a quiet zone, so phones read it in light and dark themes).
pub fn qr_svg(payload: &str) -> Result<String, String> {
    let code =
        QrCode::new(payload.as_bytes()).map_err(|e| format!("couldn't make the QR code: {e}"))?;
    Ok(code
        .render::<svg::Color<'_>>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .quiet_zone(true)
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_format() {
        let creds = QrCredentials {
            name: "shothop-abc".into(),
            password: "secret123".into(),
        };
        assert_eq!(creds.payload(), "WIFI:T:ADB;S:shothop-abc;P:secret123;;");
    }

    #[test]
    fn generated_credentials_are_random_and_safe() {
        let a = QrCredentials::generate().unwrap();
        let b = QrCredentials::generate().unwrap();
        assert_ne!(a, b);
        assert!(a.name.starts_with("shothop-"));
        assert_eq!(a.name.len(), "shothop-".len() + 10);
        assert_eq!(a.password.len(), 12);
        for s in [&a.name["shothop-".len()..], &a.password] {
            assert!(s.bytes().all(|c| c.is_ascii_alphanumeric()), "{s}");
        }
    }

    #[test]
    fn svg_is_a_qr_code() {
        let svg = qr_svg("WIFI:T:ADB;S:shothop-abc;P:secret123;;").unwrap();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        assert!(svg.contains("#000000"));
    }
}
