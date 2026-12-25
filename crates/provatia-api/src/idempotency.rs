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
///
/// # Examples
///
/// ```
/// use axum::http::{HeaderMap, HeaderValue};
///
/// let mut headers = HeaderMap::new();
/// assert_eq!(provatia_api::idempotency_key(&headers).unwrap(), None);
/// headers.insert("idempotency-key", HeaderValue::from_static("create-1"));
/// assert_eq!(
///     provatia_api::idempotency_key(&headers).unwrap().as_deref(),
///     Some("create-1")
/// );
/// for refused in ["a b", "a\tb", "", &"a".repeat(256)] {
///     headers.insert("idempotency-key", HeaderValue::from_str(refused)?);
///     assert!(provatia_api::idempotency_key(&headers).is_err());
/// }
/// # Ok::<(), axum::http::header::InvalidHeaderValue>(())
/// ```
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
///
/// # Examples
///
/// ```
/// let first = provatia_api::fingerprint("create record", &[b"ab", b"c"]);
/// assert_ne!(first, provatia_api::fingerprint("create record", &[b"a", b"bc"]));
/// assert_eq!(first, provatia_api::fingerprint("create record", &[b"ab", b"c"]));
/// ```
#[must_use]
pub fn fingerprint(operation: &str, parts: &[&[u8]]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    for part in std::iter::once(operation.as_bytes()).chain(parts.iter().copied()) {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    hasher.finalize().to_vec()
}
