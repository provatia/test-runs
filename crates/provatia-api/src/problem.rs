//! Errors as RFC 9457 problem details documents: how a service answers with
//! the document of its own API, with its media type and headers, and how the
//! lists a problem carries are capped.

use std::fmt::Write;
use std::time::Duration;

use axum::Json;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// The maximum number of entries a list of a problem holds, so that its
/// body stays short whatever the request; the problem's detail counts the
/// rest.
pub const MAX_ERRORS_LISTED: usize = 100;
/// The media type of a problem details document (RFC 9457, section 3).
pub(crate) const PROBLEM_MEDIA_TYPE: &str = "application/problem+json";
/// The header naming the patch formats an endpoint takes (RFC 5789, section
/// 3.1), which `http` defines no constant for.
const ACCEPT_PATCH: HeaderName = HeaderName::from_static("accept-patch");

/// A header a problem response carries besides its media type.
#[derive(Debug, Clone)]
pub enum ProblemHeader {
    /// `Accept-Patch`, naming the patch media type the endpoint takes.
    AcceptPatch(&'static str),
    /// `WWW-Authenticate`, which a 401 response must carry (RFC 9110,
    /// section 15.5.2), and so must every response to a request whose bearer
    /// token does not enable access to the resource (RFC 6750, section 3):
    /// the `Bearer` challenge of `realm`, with `error` when there is one to
    /// report.
    Challenge {
        /// The realm, which names the credential the endpoint takes.
        realm: &'static str,
        /// The error the challenge reports.
        error: Option<BearerError>,
    },
    /// `WWW-Authenticate` of an endpoint that takes the cookie of a session:
    /// the `Cookie` challenge of `realm`, which names the session. No scheme
    /// is registered for a cookie (RFC 9110, section 16.4.1). A browser that
    /// does not know a scheme passes the answer on and opens no dialog.
    CookieChallenge {
        /// The realm, which names the session.
        realm: &'static str,
    },
    /// `Retry-After`, the time to wait before the request is repeated, in
    /// whole seconds (RFC 9110, section 10.2.3).
    RetryAfter(Duration),
}

/// The `Retry-After` of a 503 whose cause states no wait of its own. A
/// service cannot foresee when its database answers again, or the kernel when
/// it next reads the suspended tenants, which it tries every second, so it
/// asks for the least wait in whole seconds (RFC 9110, section 10.2.3); a
/// client lengthens its own pauses as repeats fail.
pub const UNAVAILABLE_RETRY_AFTER: Duration = Duration::from_secs(1);

/// An error a `Bearer` challenge reports (RFC 6750, section 3.1).
#[derive(Debug, Clone)]
pub enum BearerError {
    /// The bearer token is unknown, revoked, or expired.
    InvalidToken,
    /// The bearer token lacks the scope, which the challenge names, that the
    /// operation needs.
    InsufficientScope(&'static str),
}

/// The first [`MAX_ERRORS_LISTED`] of `entries`, and the number of the rest.
///
/// # Examples
///
/// ```
/// let (listed, omitted) = provatia_api::capped(0..105);
/// assert_eq!((listed.len(), omitted), (100, 5));
/// ```
pub fn capped<T>(entries: impl IntoIterator<Item = T>) -> (Vec<T>, usize) {
    let mut entries = entries.into_iter();
    let listed = entries.by_ref().take(MAX_ERRORS_LISTED).collect();
    (listed, entries.count())
}

/// Adds to `detail`, a problem's, that `count` further problems were found
/// and are not listed, when there are any.
///
/// # Examples
///
/// ```
/// let mut detail = "the package is invalid".to_owned();
/// provatia_api::note_omitted(&mut detail, 5);
/// assert_eq!(detail, "the package is invalid; 5 more problems were found and are not listed");
/// ```
pub fn note_omitted(detail: &mut String, count: usize) {
    if count > 0 {
        // Writing to a string does not fail.
        let _ = write!(
            detail,
            "; {count} more problems were found and are not listed"
        );
    }
}

/// The response with `status` whose body is `document`, a problem details
/// document, served as `application/problem+json` with `header`.
///
/// # Panics
///
/// Panics if the realm or the scope of a challenge holds a character a
/// header value cannot.
///
/// # Examples
///
/// ```
/// use axum::http::{StatusCode, header};
/// use provatia_api::{BearerError, ProblemHeader};
/// use serde_json::json;
///
/// let response = provatia_api::problem_response(
///     StatusCode::UNAUTHORIZED,
///     json!({ "code": "unauthenticated" }),
///     Some(ProblemHeader::Challenge { realm: "api_credential", error: Some(BearerError::InvalidToken) }),
/// );
/// assert_eq!(response.headers()[header::CONTENT_TYPE], "application/problem+json");
/// assert_eq!(
///     response.headers()[header::WWW_AUTHENTICATE],
///     r#"Bearer realm="api_credential", error="invalid_token""#
/// );
/// ```
#[must_use]
pub fn problem_response(
    status: StatusCode,
    document: impl Serialize,
    header: Option<ProblemHeader>,
) -> Response {
    let mut response = (status, Json(document)).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(PROBLEM_MEDIA_TYPE),
    );
    match header {
        Some(ProblemHeader::AcceptPatch(media_type)) => {
            headers.insert(ACCEPT_PATCH, HeaderValue::from_static(media_type));
        }
        Some(ProblemHeader::Challenge { realm, error }) => {
            let error = match error {
                None => String::new(),
                Some(BearerError::InvalidToken) => r#", error="invalid_token""#.to_owned(),
                Some(BearerError::InsufficientScope(scope)) => {
                    format!(r#", error="insufficient_scope", scope="{scope}""#)
                }
            };
            let challenge = HeaderValue::try_from(format!(r#"Bearer realm="{realm}"{error}"#))
                .expect("a realm and a scope are valid header values");
            headers.insert(header::WWW_AUTHENTICATE, challenge);
        }
        Some(ProblemHeader::CookieChallenge { realm }) => {
            let challenge = HeaderValue::try_from(format!(r#"Cookie realm="{realm}""#))
                .expect("a realm is a valid header value");
            headers.insert(header::WWW_AUTHENTICATE, challenge);
        }
        Some(ProblemHeader::RetryAfter(wait)) => {
            headers.insert(header::RETRY_AFTER, HeaderValue::from(wait.as_secs()));
        }
        None => {}
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_challenge_names_the_scope_missing() {
        let response = problem_response(
            StatusCode::FORBIDDEN,
            serde_json::json!({}),
            Some(ProblemHeader::Challenge {
                realm: "api_credential",
                error: Some(BearerError::InsufficientScope("content:read")),
            }),
        );
        assert_eq!(
            response.headers()[header::WWW_AUTHENTICATE],
            r#"Bearer realm="api_credential", error="insufficient_scope", scope="content:read""#
        );
    }

    #[test]
    fn a_patch_endpoint_names_its_format() {
        let response = problem_response(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            serde_json::json!({}),
            Some(ProblemHeader::AcceptPatch(crate::MERGE_PATCH)),
        );
        assert_eq!(
            response.headers()[ACCEPT_PATCH],
            "application/merge-patch+json"
        );
    }

    #[test]
    fn nothing_is_noted_when_nothing_is_omitted() {
        let mut detail = "the request is invalid".to_owned();
        note_omitted(&mut detail, 0);
        assert_eq!(detail, "the request is invalid");
        assert_eq!(capped(0..3), (vec![0, 1, 2], 0));
    }
}
