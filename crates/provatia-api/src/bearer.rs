//! The bearer token a request carries in its `Authorization` header, the
//! one place either API reads a secret from.

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;

/// The bearer token of the `Authorization` header of `headers`, if it has
/// one. The scheme's name is matched without regard to case (RFC 9110,
/// section 11.1), and one or more spaces follow it (RFC 6750, section 2.1).
#[must_use]
pub fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(token.trim_start_matches(' '))
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn a_token_follows_its_scheme_in_any_case_and_no_other_scheme() {
        let mut headers = HeaderMap::new();
        assert_eq!(bearer_token(&headers), None);
        for (value, token) in [("bearer  abc", Some("abc")), ("Basic abc", None)] {
            headers.insert(AUTHORIZATION, HeaderValue::from_static(value));
            assert_eq!(bearer_token(&headers), token, "{value}");
        }
    }
}
