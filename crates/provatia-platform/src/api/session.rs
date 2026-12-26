//! The staff session a request carries in its cookie, the only means by
//! which a staff session is accepted, and the refusal of a changing
//! request with one from another origin than the assessment platform's, and
//! of a request that comes from another staff member's screen.

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::header::{COOKIE, ORIGIN};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use provatia_service::telemetry::RequestContext;
use sqlx::PgConnection;

use super::problem::{ApiError, Code};
use crate::id::StaffSessionId;
use crate::staff::device_cookies;
use crate::staff::sessions::{self, CONFIRMATION_VALIDITY, IDLE_TIMEOUT, LIFETIME, SignedIn};
use crate::state::ApiState;

/// The name of the staff session cookie. A cookie named with the prefix
/// `__Host-` is set with `Secure`, `Path=/`, and no `Domain`, which binds it
/// to the assessment platform's host (OWASP Session Management Cheat Sheet,
/// "Cookie Name Prefixes", after RFC 6265bis, section 4.1.3).
pub(crate) const COOKIE_NAME: &str = "__Host-provatia-staff-session";

/// The name of the device cookie, set with the staff session cookie's
/// attributes.
const DEVICE_COOKIE_NAME: &str = "__Host-provatia-device";

/// The header in which a page names the staff member whose screen it shows.
/// The tabs of a browser share the staff session cookie, so that a request of
/// one may carry the session of whoever has signed in in another since.
const STAFF_MEMBER: &str = "provatia-staff-member";

/// The staff session of a request.
pub(crate) struct StaffSession {
    /// Its identifier.
    pub(crate) id: StaffSessionId,
    /// Its staff member.
    pub(crate) signed_in: SignedIn,
    /// Its secret, with which it is ended.
    pub(crate) secret: String,
}

impl FromRequestParts<ApiState> for StaffSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &ApiState) -> Result<Self, ApiError> {
        let secret = session_cookie(&parts.headers)
            .ok_or_else(unauthenticated)?
            .to_owned();
        let changes = !matches!(parts.method, Method::GET | Method::HEAD);
        if changes && parts.headers.get(ORIGIN) != Some(&state.origin) {
            return Err(ApiError::new(
                Code::CrossOriginRequest,
                "a request with a staff session that is not GET or HEAD comes from the \
                 assessment platform's own origin, which its Origin header names",
            ));
        }
        let (id, signed_in) = sessions::authenticate(state.pool(), &secret)
            .await?
            .ok_or_else(unauthenticated)?;
        let shown_to = parts.headers.get(STAFF_MEMBER);
        if shown_to.is_some_and(|named| *named != signed_in.staff_member.to_string()) {
            return Err(ApiError::new(
                Code::Unauthenticated,
                "the staff member whom the Provatia-Staff-Member header names is not the one \
                 signed in",
            )
            .with_session_challenge());
        }
        if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
            context.set_actor(signed_in.staff_member);
        }
        Ok(Self {
            id,
            signed_in,
            secret,
        })
    }
}

/// Refuses a request of the staff session `session`, of the organisation
/// `transaction` acts for, unless its staff member confirmed who they are
/// within [`CONFIRMATION_VALIDITY`].
///
/// # Errors
///
/// Returns 403 and `confirmation_required`, or the database's error.
pub(crate) async fn require_confirmation(
    transaction: &mut PgConnection,
    session: StaffSessionId,
) -> Result<(), ApiError> {
    if sessions::is_confirmed(transaction, session).await? {
        return Ok(());
    }
    Err(ApiError::new(
        Code::ConfirmationRequired,
        format!(
            "the request needs the staff member's password and a one-time password within the \
             last {} minutes, which POST /v1/me/confirmation takes",
            CONFIRMATION_VALIDITY.as_secs() / 60
        ),
    ))
}

/// The `Set-Cookie` value that gives the browser the staff session of
/// `secret`, for as long as the session can last.
pub(crate) fn set_cookie(secret: &str) -> String {
    format!(
        "{COOKIE_NAME}={secret}; Max-Age={}; Path=/; Secure; HttpOnly; SameSite=Strict",
        LIFETIME.as_secs()
    )
}

/// The `Set-Cookie` value that gives the browser the device cookies `held`,
/// for as long as the last of them is valid.
pub(crate) fn set_device_cookie(held: &str) -> String {
    format!(
        "{DEVICE_COOKIE_NAME}={held}; Max-Age={}; Path=/; Secure; HttpOnly; SameSite=Strict",
        device_cookies::LIFETIME.as_secs()
    )
}

/// The secret of the staff session a request presents, if any.
pub(crate) fn session_cookie(headers: &HeaderMap) -> Option<&str> {
    cookie(headers, COOKIE_NAME)
}

/// The device cookie a request presents, if any.
pub(crate) fn device_cookie(headers: &HeaderMap) -> Option<&str> {
    cookie(headers, DEVICE_COOKIE_NAME)
}

/// The `Set-Cookie` value that removes the staff session cookie.
pub(crate) fn removed_cookie() -> String {
    format!("{COOKIE_NAME}=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict")
}

/// The value of the cookie `wanted` among the `Cookie` headers of
/// `headers`, if it is there.
fn cookie<'a>(headers: &'a HeaderMap, wanted: &str) -> Option<&'a str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == wanted).then_some(value))
}

/// The refusal of a request without a staff session that has not ended.
fn unauthenticated() -> ApiError {
    ApiError::new(
        Code::Unauthenticated,
        format!(
            "the request needs the cookie {COOKIE_NAME} of a staff session, which ends {} \
             minutes after its last request and {} hours after its sign-in",
            IDLE_TIMEOUT.as_secs() / 60,
            LIFETIME.as_secs() / 3600
        ),
    )
    .with_session_challenge()
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::http::HeaderValue;

    #[test]
    fn each_cookie_is_found_among_the_cookies_of_a_request() {
        let mut headers = HeaderMap::new();
        headers.append(COOKIE, HeaderValue::from_static("theme=dark"));
        headers.append(
            COOKIE,
            HeaderValue::from_static(
                "a=1; __Host-provatia-staff-session=org_x_abc; __Host-provatia-device=org_x_def",
            ),
        );
        assert_eq!(session_cookie(&headers), Some("org_x_abc"));
        assert_eq!(device_cookie(&headers), Some("org_x_def"));
        assert_eq!(session_cookie(&HeaderMap::new()), None);
        assert_eq!(device_cookie(&HeaderMap::new()), None);
    }
}
