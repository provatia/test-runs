//! The parts of idempotency both APIs share: the `Idempotency-Key` header a
//! request that creates a resource or acts on one carries, and the digest
//! that identifies the request, which a repeat with the key must match.
//! Each service keeps its keys in its own tables.

use axum::http::HeaderMap;
use sha2::{Digest, Sha256};

use crate::error::{InvalidField, RequestError};

/// The header that carries the key.
const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";

/// The length of a key at most, in bytes.
const MAX_KEY_BYTES: usize = 255;

/// The idempotency key `headers` carry, `None` when they carry none.
///
/// # Errors
///
/// Refuses a key that is not 1 to 255 visible ASCII characters, naming the
/// header.
pub fn idempotency_key(headers: &HeaderMap) -> Result<Option<String>, RequestError> {
    let Some(value) = headers.get(IDEMPOTENCY_KEY_HEADER) else {
        return Ok(None);
    };
    // `to_str` also accepts the space and the tab, which are not visible.
    value
        .to_str()
        .ok()
        .filter(|key| {
            (1..=MAX_KEY_BYTES).contains(&key.len())
                && key.bytes().all(|byte| byte.is_ascii_graphic())
        })
        .map(|key| Some(key.to_owned()))
        .ok_or_else(|| {
            RequestError::Invalid(vec![InvalidField::new(
                IDEMPOTENCY_KEY_HEADER,
                format!("must be 1 to {MAX_KEY_BYTES} visible ASCII characters"),
            )])
        })
}

/// A digest that identifies a request: the operation and each part of its
/// validated input, each part's length before it, so that no two requests
/// share one.
#[must_use]
pub fn fingerprint(operation: &str, parts: &[&[u8]]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    for part in std::iter::once(operation.as_bytes()).chain(parts.iter().copied()) {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    hasher.finalize().to_vec()
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn a_key_is_1_to_255_visible_characters() {
        let longest = "a".repeat(255);
        let read = |key: &str| {
            let value = HeaderValue::from_bytes(key.as_bytes()).expect("a header's value");
            let mut headers = HeaderMap::new();
            headers.insert(IDEMPOTENCY_KEY_HEADER, value);
            idempotency_key(&headers)
        };
        assert!(matches!(idempotency_key(&HeaderMap::new()), Ok(None)));
        assert_eq!(read(&longest).ok().flatten(), Some(longest.clone()));
        for refused in ["", "a b", "a\tb", "\u{e9}", &format!("{longest}a")] {
            assert!(read(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn parts_that_end_elsewhere_are_another_request() {
        let digest = fingerprint("create record", &[b"ab", b"c"]);
        assert_eq!(digest, fingerprint("create record", &[b"ab", b"c"]));
        for (operation, parts) in [
            ("create record", [&b"a"[..], b"bc"]),
            ("create group", [b"ab", b"c"]),
        ] {
            assert_ne!(digest, fingerprint(operation, &parts));
        }
    }
}
