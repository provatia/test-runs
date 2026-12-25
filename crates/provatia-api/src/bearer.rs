//! The bearer token a request carries in its `Authorization` header, the
//! one place either API reads a secret from.

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;

/// The bearer token of the `Authorization` header of `headers`, if it has
/// one. The scheme's name is matched without regard to case (RFC 9110,
/// section 11.1), and one or more spaces follow it (RFC 6750, section 2.1).
///
/// # Examples
///
/// ```
/// use axum::http::{HeaderMap, HeaderValue, header::AUTHORIZATION};
///
/// let mut headers = HeaderMap::new();
/// headers.insert(AUTHORIZATION, HeaderValue::from_static("bearer  abc"));
/// assert_eq!(provatia_api::bearer_token(&headers), Some("abc"));
/// headers.insert(AUTHORIZATION, HeaderValue::from_static("Basic abc"));
/// assert_eq!(provatia_api::bearer_token(&headers), None);
/// ```
#[must_use]
pub fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(token.trim_start_matches(' '))
}
