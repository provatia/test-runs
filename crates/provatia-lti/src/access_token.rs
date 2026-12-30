//! Access tokens for a learning platform's services: the OAuth 2.0 client
//! credentials grant with a JSON Web Token client assertion, 1EdTech
//! Security Framework, section 4.1.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;

use crate::body;
use crate::platform::Platform;
use crate::random::random_hex;
use crate::signing::{MESSAGE_LIFETIME, SigningError, SigningKey};
use crate::trace::trace_headers;

/// The client assertion type of the Security Framework, section 4.1.1,
/// which RFC 7523, section 2.2, defines.
pub const JWT_BEARER_ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";

/// The maximum size of a response read, in bytes: a learning platform may
/// issue a JSON Web Token of a few kilobytes as its access token.
const MAX_RESPONSE_BYTES: usize = 16 * 1024;

/// How long before its stated expiry a kept access token is no longer
/// used, for the clock skew between the tool and the learning platform that
/// section 4.1.1 tells a consumer to allow for, as the 60 seconds of leeway
/// of an ID token's `exp`.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// The access tokens granted to a tool, each kept for its token endpoint,
/// client identifier, deployment, and scope until 60 seconds before the `expires_in`
/// of its response, so that a token is requested once in its lifetime: the
/// Security Framework, section 4.1, lets a consumer "freely re-use the
/// access token up until the token's expiry time". One request for a token
/// is under way at a time, and whoever needs the token meanwhile shares its
/// answer, a failure too. The token of a response that states no
/// `expires_in`, or one past the range of the clock, serves nobody else. What
/// serves nobody is dropped when a token is needed for something new, so that
/// a learning platform of thousands of deployments leaves no answer of each.
#[derive(Debug, Default)]
pub struct AccessTokenCache {
    answers: Mutex<HashMap<TokenKey, Arc<tokio::sync::Mutex<Option<Answer>>>>>,
}

/// What a token is granted for: the token endpoint, the client
/// identifier, the deployment, and the scope.
type TokenKey = (Url, String, String, String);

/// The answer to the last request for a token.
#[derive(Debug)]
struct Answer {
    came_at: Instant,
    granted: Result<GrantedToken, AccessTokenError>,
}

/// An access token, and when it stops being used by those who need it after
/// it came, unless that is at once.
#[derive(Clone)]
struct GrantedToken {
    value: String,
    until: Option<Instant>,
}

impl fmt::Debug for GrantedToken {
    /// Writes when the token stops being used, and not the token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GrantedToken")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl AccessTokenCache {
    /// Creates an empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An access token for `scope` in `deployment_id` of `platform`, other than
    /// `refused`, which the learning platform took no more, and whether it was
    /// kept from before: otherwise it was requested now, with a client
    /// assertion signed with `key`.
    pub(crate) async fn token(
        &self,
        http: &reqwest::Client,
        platform: &Platform,
        deployment_id: &str,
        key: &SigningKey,
        scope: &str,
        refused: Option<&str>,
    ) -> Result<(String, bool), AccessTokenError> {
        let needed_at = Instant::now();
        let key_of_token = token_key(platform, deployment_id, scope);
        let answer = {
            let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
            if !answers.contains_key(&key_of_token) {
                // One that somebody holds, or waits for, is about to serve.
                answers.retain(|_, answer| {
                    Arc::strong_count(answer) > 1
                        || answer.try_lock().is_ok_and(|answer| {
                            answer
                                .as_ref()
                                .is_some_and(|answer| answer.serves(needed_at, None))
                        })
                });
            }
            Arc::clone(answers.entry(key_of_token).or_default())
        };
        // Held across the request, so that those who need the token meanwhile
        // wait for its answer.
        let mut answer = answer.lock().await;
        let serving = match answer
            .take()
            .filter(|answer| answer.serves(needed_at, refused))
        {
            Some(serving) => serving,
            None => Answer::now(request(http, platform, deployment_id, key, scope).await),
        };
        let kept = serving.came_at < needed_at;
        let granted = answer.insert(serving).granted.clone();
        granted.map(|token| (token.value, kept))
    }
}

impl Answer {
    /// The answer `granted`, which came now.
    fn now(granted: Result<AccessTokenResponse, AccessTokenError>) -> Self {
        let came_at = Instant::now();
        let granted = granted.map(|response| GrantedToken {
            value: response.access_token,
            until: response
                .expires_in
                .map(Duration::from_secs)
                .and_then(|lifetime| lifetime.checked_sub(EXPIRY_MARGIN))
                .and_then(|used| came_at.checked_add(used)),
        });
        Self { came_at, granted }
    }

    /// Whether this answer serves whoever has needed a token since
    /// `needed_at`, other than `refused`: they waited for it, or its token is
    /// still used.
    fn serves(&self, needed_at: Instant, refused: Option<&str>) -> bool {
        let waited = needed_at < self.came_at;
        match &self.granted {
            Ok(token) => {
                let used = token.until.is_some_and(|until| Instant::now() < until);
                (waited || used) && refused != Some(token.value.as_str())
            }
            Err(_) => waited,
        }
    }
}

/// The key a token for `scope` in `deployment_id` of `platform` is kept under.
fn token_key(platform: &Platform, deployment_id: &str, scope: &str) -> TokenKey {
    (
        platform.token_url.clone(),
        platform.client_id.clone(),
        deployment_id.to_owned(),
        scope.to_owned(),
    )
}

/// An error code of the token endpoint, RFC 6749, section 5.2.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OAuthError {
    /// The request lacks a parameter, or is otherwise malformed.
    InvalidRequest,
    /// The client assertion did not authenticate the tool.
    InvalidClient,
    /// The grant is invalid, expired, or revoked.
    InvalidGrant,
    /// The tool may not use this grant type.
    UnauthorizedClient,
    /// The token endpoint does not support the grant type.
    UnsupportedGrantType,
    /// The scope is invalid, unknown, or beyond what the tool may ask for.
    InvalidScope,
}

impl fmt::Display for OAuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(f)
    }
}

/// The client credentials grant did not yield a bearer token. No variant
/// keeps the token endpoint's body: a success's may hold an access token,
/// and an error's is the learning platform's text.
#[derive(Debug, Clone, Error)]
pub enum AccessTokenError {
    /// The client assertion could not be signed.
    #[error("the client assertion cannot be signed")]
    Signing(#[source] SigningError),
    /// The token endpoint answered with an error status.
    #[error(
        "the token endpoint refused the grant ({status}{})",
        .error.as_ref().map_or_default(|error| format!(", {error}"))
    )]
    Refused {
        /// The error status.
        status: StatusCode,
        /// The error code of RFC 6749, section 5.2, when the body is an
        /// error response naming one that section defines.
        error: Option<OAuthError>,
    },
    /// The token endpoint answered with a success status, but its body is
    /// larger than 16 KiB, is not a token response, or names a token type
    /// other than bearer.
    #[error("the token endpoint's answer ({0}) is not a bearer token response")]
    NotBearerToken(StatusCode),
    /// The request could not be sent or its response read.
    #[error("the request failed")]
    Transport(#[source] Arc<reqwest::Error>),
}

/// An access token for `scope` in `deployment_id` from `platform`'s token
/// endpoint, obtained with a client assertion signed with `key` (section
/// 4.1.1).
async fn request(
    http: &reqwest::Client,
    platform: &Platform,
    deployment_id: &str,
    key: &SigningKey,
    scope: &str,
) -> Result<AccessTokenResponse, AccessTokenError> {
    let claims = assertion_claims(platform, deployment_id, OffsetDateTime::now_utc());
    let assertion = key.sign(&claims).map_err(AccessTokenError::Signing)?;
    let failed = |error| AccessTokenError::Transport(Arc::new(error));
    let response = http
        .post(platform.token_url.clone())
        .form(&[
            ("grant_type", "client_credentials"),
            ("client_assertion_type", JWT_BEARER_ASSERTION),
            ("client_assertion", &assertion),
            ("scope", scope),
        ])
        .headers(trace_headers())
        .send()
        .await
        .map_err(failed)?;
    let status = response.status();
    let body = body::read(response, MAX_RESPONSE_BYTES)
        .await
        .map_err(failed)?;
    if !status.is_success() {
        // A body that is not an error response naming a code of section 5.2
        // states no reason the error may keep; its parse error, which can
        // quote the body, is not kept either.
        let error = serde_json::from_slice::<ErrorResponse>(&body.bytes)
            .ok()
            .map(|response| response.error);
        return Err(AccessTokenError::Refused { status, error });
    }
    // A body that is not a bearer token response is reported by its status
    // alone, since it may hold an access token; its parse error, which can
    // quote the body, is not kept.
    Some(&body)
        .filter(|body| !body.truncated)
        .and_then(|body| serde_json::from_slice::<AccessTokenResponse>(&body.bytes).ok())
        .filter(|granted| granted.token_type.eq_ignore_ascii_case("bearer"))
        .ok_or_else(|| AccessTokenError::NotBearerToken(status))
}

/// The members of an access token response, RFC 6749, section 5.1, that
/// [`request`] reads.
#[derive(Deserialize)]
struct AccessTokenResponse {
    access_token: String,
    token_type: String,
    /// The token's lifetime in seconds, which RFC 6749 recommends and a
    /// token endpoint may leave out.
    expires_in: Option<u64>,
}

/// The member of an error response, RFC 6749, section 5.2, that
/// [`request`] reads.
#[derive(Deserialize)]
struct ErrorResponse {
    error: OAuthError,
}

/// The claims of a client assertion to `platform` issued at `issued`
/// (section 4.1.1), for a token of `deployment_id`, which some learning
/// platforms require (LTI Core 1.3, section 6.2.1).
fn assertion_claims(platform: &Platform, deployment_id: &str, issued: OffsetDateTime) -> Value {
    json!({
        "iss": platform.client_id,
        "sub": platform.client_id,
        "aud": platform.token_audience.as_deref().unwrap_or(platform.token_url.as_str()),
        "iat": issued.unix_timestamp(),
        "exp": (issued + MESSAGE_LIFETIME).unix_timestamp(),
        "jti": random_hex(),
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": deployment_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use reqwest::Url;
    use time::macros::datetime;

    #[test]
    fn a_refusal_names_the_error_code_of_the_token_endpoint() {
        let refused = AccessTokenError::Refused {
            status: StatusCode::UNAUTHORIZED,
            error: Some(OAuthError::InvalidClient),
        };
        assert_eq!(
            refused.to_string(),
            "the token endpoint refused the grant (401 Unauthorized, invalid_client)"
        );
    }

    #[test]
    fn a_kept_token_is_not_written_for_debugging() {
        let kept = GrantedToken {
            value: "secret-token".to_owned(),
            until: Some(Instant::now()),
        };
        assert!(!format!("{kept:?}").contains("secret-token"));
    }

    /// lti/messages#Client assertion
    #[test]
    fn a_client_assertion_expires_5_minutes_after_it_is_issued() {
        let url =
            |path: &str| Url::parse(&format!("https://platform.example/{path}")).expect("a URL");
        let platform = Platform {
            issuer: "https://platform.example".to_owned(),
            client_id: "tool-1".to_owned(),
            key_set_url: url("jwks"),
            authorization_url: url("authorize"),
            token_url: url("token"),
            token_audience: None,
        };
        let issued = datetime!(2026-12-07 10:00:00 UTC);
        let claims = assertion_claims(&platform, "deployment-1", issued);
        let claim = |name: &str| claims[name].as_i64().expect("a time in seconds");
        assert_eq!(claim("exp") - claim("iat"), 300);
        assert_eq!(
            (&claims["iss"], &claims["sub"]),
            (&json!("tool-1"), &json!("tool-1"))
        );
        assert_eq!(claims["aud"], "https://platform.example/token");
    }
}
