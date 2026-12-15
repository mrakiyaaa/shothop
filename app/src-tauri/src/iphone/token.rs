//! The pairing token: 32 random bytes, shared with the iPhone through the
//! pairing QR code and sent back as `Authorization: Bearer <token>`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Random bytes in a token.
pub const TOKEN_BYTES: usize = 32;

/// A new token: 32 bytes from the operating system's random source, as
/// URL-safe base64 without padding (43 characters, no `+ / =`, so it
/// survives JSON, QR codes and HTTP headers untouched).
pub fn generate() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| "Couldn't make a pairing code.".to_owned())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Whether `token` looks like one [`generate`] made. A stored value that
/// doesn't is replaced.
pub fn is_valid(token: &str) -> bool {
    URL_SAFE_NO_PAD
        .decode(token)
        .is_ok_and(|b| b.len() == TOKEN_BYTES)
}

/// Compares two byte strings in time that depends only on their lengths,
/// never on where they first differ, so timing can't reveal the token a
/// byte at a time.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

/// The token in an `Authorization` header value (`Bearer <token>`; the
/// scheme's case doesn't matter, as in RFC 7235).
pub fn bearer(header: &str) -> Option<&str> {
    let (scheme, token) = header.trim().split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// Whether the `Authorization` header value carries `expected`.
pub fn authorized(header: Option<&str>, expected: &str) -> bool {
    header
        .and_then(bearer)
        .is_some_and(|t| constant_time_eq(t.as_bytes(), expected.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tokens_are_32_random_bytes() {
        let a = generate().unwrap();
        let b = generate().unwrap();
        assert_eq!(a.len(), 43);
        assert!(is_valid(&a) && is_valid(&b));
        assert_ne!(a, b);
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
    }

    #[test]
    fn validity() {
        assert!(!is_valid(""));
        assert!(!is_valid("short"));
        assert!(!is_valid(&"A".repeat(44)));
        assert!(!is_valid(
            "not base64 at all, with spaces and more than 43 chars"
        ));
    }

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(constant_time_eq(b"", b""));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"xbc"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(!constant_time_eq(b"abc", b""));
    }

    #[test]
    fn constant_time_compare_looks_at_every_byte() {
        // A difference at the first or the last byte is caught the same way.
        let token = generate().unwrap();
        let mut first = token.clone().into_bytes();
        first[0] ^= 1;
        let mut last = token.clone().into_bytes();
        let end = last.len() - 1;
        last[end] ^= 1;
        assert!(!constant_time_eq(token.as_bytes(), &first));
        assert!(!constant_time_eq(token.as_bytes(), &last));
    }

    #[test]
    fn bearer_headers() {
        assert_eq!(bearer("Bearer abc"), Some("abc"));
        assert_eq!(bearer("bearer  abc "), Some("abc"));
        assert_eq!(bearer("BEARER abc"), Some("abc"));
        assert_eq!(bearer("Basic abc"), None);
        assert_eq!(bearer("Bearer"), None);
        assert_eq!(bearer("Bearer "), None);
        assert_eq!(bearer("abc"), None);
    }

    #[test]
    fn authorization() {
        let token = generate().unwrap();
        assert!(authorized(Some(&format!("Bearer {token}")), &token));
        assert!(!authorized(Some("Bearer wrong"), &token));
        assert!(!authorized(Some(&token), &token));
        assert!(!authorized(None, &token));
    }
}
