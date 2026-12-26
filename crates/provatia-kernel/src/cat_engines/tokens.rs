//! Access tokens for CAT engines: obtained by the OAuth 2.0 client
//! credentials grant (RFC 6749, section 4.4; CAT 1.0 REST binding, section
//! 4.2), with the scope of interpretation INT-067, and kept for every call
//! with the same credentials until they expire.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{Credentials, EngineCallError, EngineCallFailure, answer};

/// The scope a token is asked for, which reaches the six endpoints of the
/// binding (section 4.3.1; interpretation INT-067).
const SCOPE: &str = "https://purl.imsglobal.org/cat/v1p0/scope/api";

/// A token response longer than this, in bytes, is refused: an access token
/// of a few kilobytes, as a JSON Web Token may be, fits in it.
const MAX_TOKEN_RESPONSE_BYTES: usize = 16 * 1024;

/// Maximum time a token is held, the lifetime the CAT 1.0 REST binding,
/// section 4.2, recommends: a token granted for longer is asked for again
/// sooner than it expires.
const MAX_HOLD: Duration = Duration::from_secs(3600);

/// The access tokens held, by the credentials they were granted for.
#[derive(Debug, Default)]
pub(super) struct AccessTokens(Mutex<HashMap<Holder, Held>>);

impl AccessTokens {
    /// The token held for `credentials` that has not expired, if any.
    pub(super) fn held(&self, credentials: &Credentials) -> Option<String> {
        let now = Instant::now();
        self.lock()
            .get(&Holder::of(credentials))
            .filter(|held| now < held.expires)
            .map(|held| held.token.clone())
    }

    /// Lets go of the token held for `credentials`, so that the next call
    /// with them asks for another.
    pub(super) fn forget(&self, credentials: &Credentials) {
        self.lock().remove(&Holder::of(credentials));
    }

    /// Holds `token`, granted for `credentials` at `granted` for `lifetime`,
    /// but no longer than [`MAX_HOLD`], in the place of any token held
    /// for them, and lets go of every token that has expired. A token
    /// granted with no lifetime is not held, since nothing says when it
    /// expires (RFC 6749, section 5.1).
    pub(super) fn hold(
        &self,
        credentials: &Credentials,
        token: &str,
        (granted, lifetime): (Instant, Option<Duration>),
    ) {
        let mut held = self.lock();
        let now = Instant::now();
        held.retain(|_, token| now < token.expires);
        if let Some(expires) =
            lifetime.and_then(|lifetime| granted.checked_add(lifetime.min(MAX_HOLD)))
        {
            held.insert(
                Holder::of(credentials),
                Held {
                    token: token.to_owned(),
                    expires,
                },
            );
        }
    }

    /// The tokens held, even when a thread panicked holding them: no
    /// method leaves them half changed.
    fn lock(&self) -> MutexGuard<'_, HashMap<Holder, Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An access token granted, and how long it is valid.
pub(super) struct Granted {
    pub(super) token: String,
    pub(super) lifetime: Option<Duration>,
}

/// Asks the token endpoint of `credentials` for an access token, by the
/// client credentials grant, authenticating with HTTP Basic credentials
/// whose two parts are each encoded as `application/x-www-form-urlencoded`
/// (RFC 6749, section 2.3.1).
pub(super) async fn request(
    http: &reqwest::Client,
    credentials: &Credentials,
) -> Result<Granted, EngineCallError> {
    let encoded = |part: &str| form_urlencoded::byte_serialize(part.as_bytes()).collect::<String>();
    let request = http
        .post(credentials.token_endpoint.clone())
        .basic_auth(
            encoded(&credentials.client_id),
            Some(encoded(&credentials.client_secret)),
        )
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(format!(
            "grant_type=client_credentials&scope={}",
            encoded(SCOPE)
        ));
    let (status, body) = answer(request, MAX_TOKEN_RESPONSE_BYTES).await?;
    // A body that is not a bearer token response is reported by its status
    // alone, since it may hold an access token; the parse error, which can
    // quote it, is not kept.
    let granted: TokenResponse = body
        .and_then(|body| serde_json::from_slice(&body).ok())
        .filter(|granted: &TokenResponse| granted.token_type.eq_ignore_ascii_case("bearer"))
        .ok_or(EngineCallFailure::Answer(status))?;
    Ok(Granted {
        token: granted.access_token,
        lifetime: granted.expires_in.map(Duration::from_secs),
    })
}

/// The credentials a token is held for: the token endpoint, the client, and
/// a digest of its secret, so that a token is never held for a secret other
/// than the one it was granted to and no secret is kept in the clear.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Holder {
    token_endpoint: String,
    client_id: String,
    secret_digest: Vec<u8>,
}

impl Holder {
    /// The holder of a token granted for `credentials`.
    fn of(credentials: &Credentials) -> Self {
        Self {
            token_endpoint: credentials.token_endpoint.to_string(),
            client_id: credentials.client_id.clone(),
            secret_digest: Sha256::digest(credentials.client_secret.as_bytes()).to_vec(),
        }
    }
}

/// A token held, and when it expires.
struct Held {
    token: String,
    expires: Instant,
}

impl fmt::Debug for Held {
    /// Says when the token expires, without the token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Held")
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

/// The members of an access token response, RFC 6749, section 5.1, that
/// [`request`] reads; `expires_in` is the token's lifetime in seconds.
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    token_type: String,
    expires_in: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When the token held for `credentials` in `tokens` expires.
    fn expiry(tokens: &AccessTokens, credentials: &Credentials) -> Option<Instant> {
        tokens
            .lock()
            .get(&Holder::of(credentials))
            .map(|held| held.expires)
    }

    /// The credentials the tokens of these tests are granted for.
    fn credentials() -> Credentials {
        Credentials {
            client_id: "client-0001".to_owned(),
            client_secret: "secret-0001".to_owned(),
            token_endpoint: "https://engine.test/token".parse().expect("a URL"),
        }
    }

    #[test]
    fn a_token_is_held_until_its_lifetime_has_passed() {
        let (tokens, credentials) = (AccessTokens::default(), credentials());
        let lifetime = Duration::from_secs(5);
        let granted = Instant::now()
            .checked_sub(lifetime)
            .expect("a moment the clock represents");
        tokens.hold(&credentials, "token-0001", (granted, Some(lifetime)));
        assert_eq!(tokens.held(&credentials), None);
        let longer = lifetime + Duration::from_mins(10);
        tokens.hold(&credentials, "token-0002", (granted, Some(longer)));
        assert_eq!(tokens.held(&credentials).as_deref(), Some("token-0002"));
    }

    #[test]
    fn a_token_granted_for_longer_than_an_hour_is_held_for_an_hour() {
        let (tokens, credentials) = (AccessTokens::default(), credentials());
        let granted = Instant::now();
        let hour = Duration::from_hours(1);
        for (lifetime, held_for) in [
            (Duration::from_mins(30), Duration::from_mins(30)),
            (hour, hour),
            (hour + Duration::from_secs(1), hour),
            (Duration::from_secs(u64::MAX), hour),
        ] {
            tokens.hold(&credentials, "token-0001", (granted, Some(lifetime)));
            assert_eq!(
                expiry(&tokens, &credentials),
                Some(granted + held_for),
                "{lifetime:?}"
            );
        }
    }
}
