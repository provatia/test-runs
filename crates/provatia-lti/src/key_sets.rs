//! Other parties' key sets, fetched and cached, and the verification of the
//! tokens they sign.

use std::collections::HashMap;
use std::panic::resume_unwind;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::jwk::{Jwk, JwkSet, KeyAlgorithm, PublicKeyUse};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use reqwest::header::{CACHE_CONTROL, HeaderMap};
use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::body;
use crate::trace::trace_headers;

/// How long a key set is used when its response states no `max-age`.
const DEFAULT_LIFETIME: Duration = Duration::from_mins(10);

/// The longest a key set is used, whatever `max-age` its response states,
/// so that a key its issuer withdraws stops being trusted within a day.
const MAX_LIFETIME: Duration = Duration::from_hours(24);

/// The least time between two fetches of one key set, successful or not,
/// so that tokens naming made-up keys, or a failing key set URL, cannot
/// cause fetches without limit. Also the shortest lifetime of a key set.
const REFETCH_INTERVAL: Duration = Duration::from_secs(30);

/// The clock skew allowed when checking `exp`, `nbf`, and `iat`.
pub(crate) const LEEWAY_SECONDS: u64 = 60;

/// Maximum key set read, in bytes: room for about a hundred RSA keys, where a
/// learning platform publishes a few.
const MAX_KEY_SET_BYTES: usize = 64 * 1024;

/// The longest header of a token that is read, encoded, in bytes. The header
/// of an RS256 token names its algorithm, type, and key in some 100 bytes;
/// read as values before the signature is checked, a header of 63 kB took
/// 7 MB. Chosen.
const MAX_HEADER_BYTES: usize = 2 * 1024;

/// The key sets of the parties whose tokens are verified, such as a tool's
/// learning platforms, each fetched from its key set URL when first needed
/// and cached as the 1EdTech Security Framework, section 6.3, permits.
///
/// A cached key set is used for the `max-age` of the `Cache-Control` header
/// of the response it came in, from 30 seconds to a day, and for 10 minutes
/// when there is none. A token naming a key that the cached set lacks
/// causes the set to be fetched again, since the issuer may have rotated
/// its keys (section 6.4). Within 30 seconds of the last fetch, successful
/// or not, no other is made: a key the cached set lacks is unknown, and a
/// failed fetch's failure is returned again. A key set larger than 64 KiB is
/// not read.
///
/// # Examples
///
/// ```no_run
/// use provatia_lti::KeySetCache;
/// use reqwest::Url;
/// use serde_json::Value;
///
/// # async fn example(token: &str) -> Result<(), Box<dyn std::error::Error>> {
/// let key_sets = KeySetCache::new(reqwest::Client::new());
/// let url = Url::parse("https://platform.example/.well-known/jwks.json")?;
/// let claims: Value = key_sets.verify(&url, token).await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct KeySetCache {
    http: Client,
    entries: Mutex<HashMap<Url, Arc<tokio::sync::Mutex<CacheEntry>>>>,
}

impl KeySetCache {
    /// Creates an empty cache that fetches key sets with `http`, whose
    /// timeouts apply to each fetch.
    #[must_use]
    pub fn new(http: Client) -> Self {
        Self {
            http,
            entries: Mutex::default(),
        }
    }

    /// Verifies `token`, a JSON Web Token signed with RS256 under a key of
    /// the key set at `key_set_url` that its `kid` header names, and returns
    /// its claims. The token must carry an `exp` claim in the future; a
    /// `nbf` claim, when present, must be in the past. Both are compared
    /// with 60 seconds of leeway.
    ///
    /// The claims the message defines, such as the issuer and the audience,
    /// are the caller's to check.
    ///
    /// # Errors
    ///
    /// Returns why the token is rejected, or why the key set could not be
    /// obtained.
    pub async fn verify<C: DeserializeOwned>(
        &self,
        key_set_url: &Url,
        token: &str,
    ) -> Result<C, VerificationError> {
        if token
            .split('.')
            .next()
            .is_some_and(|header| header.len() > MAX_HEADER_BYTES)
        {
            return Err(VerificationError::Malformed(ErrorKind::InvalidToken.into()));
        }
        let header = jsonwebtoken::decode_header(token).map_err(VerificationError::Malformed)?;
        if header.alg != Algorithm::RS256 {
            return Err(VerificationError::UnsupportedAlgorithm);
        }
        let key_id = header.kid.ok_or(VerificationError::MissingKeyId)?;
        let jwk = self.signing_key(key_set_url, &key_id).await?;
        let key = DecodingKey::from_jwk(&jwk).map_err(VerificationError::InvalidKey)?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.leeway = LEEWAY_SECONDS;
        validation.validate_nbf = true;
        validation.validate_aud = false;
        validation.set_required_spec_claims(&["exp"]);
        jsonwebtoken::decode(token, &key, &validation)
            .map(|data| data.claims)
            .map_err(|error| {
                match error.kind() {
                    ErrorKind::InvalidSignature => VerificationError::InvalidSignature,
                    ErrorKind::ExpiredSignature => VerificationError::Expired,
                    ErrorKind::ImmatureSignature => VerificationError::NotYetValid,
                    ErrorKind::MissingRequiredClaim(_) | ErrorKind::InvalidClaimFormat(_) => {
                        VerificationError::InvalidLifetime(error)
                    }
                    // The deserialiser's message may quote a claim's value,
                    // such as the subject claim, so it is not kept.
                    ErrorKind::Json(_) => VerificationError::InvalidClaims,
                    _ => VerificationError::Malformed(error),
                }
            })
    }

    /// The RS256 signing key `key_id` of the key set at `url`.
    async fn signing_key(&self, url: &Url, key_id: &str) -> Result<Jwk, VerificationError> {
        let entry = Arc::clone(
            self.entries
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(url.clone())
                .or_default(),
        );
        // Held across the fetch so that the tokens arriving while a key set
        // is fetched share that one fetch.
        let mut entry = entry.lock_owned().await;
        let now = Instant::now();
        match entry.lookup(key_id, now) {
            Lookup::Found(jwk) => return Ok(jwk.clone()),
            Lookup::Unknown => {
                return Err(VerificationError::UnknownKey(key_id.to_owned()));
            }
            Lookup::Failed(failure) => return Err(failure.clone().into()),
            Lookup::Fetch => {}
        }
        let request = self.http.get(url.clone()).headers(trace_headers());
        let (url, key_id) = (url.clone(), key_id.to_owned());
        // In a task of its own, which ends by the timeouts of the request and
        // records the fetch though whoever presented the token has left, and
        // dropped this: the next token would otherwise fetch again at once.
        let fetching = tokio::spawn(async move {
            let fetched = fetch(request).await;
            let fetched = fetched.map_err(|failure| KeySetError { url, failure });
            entry.last_fetch = Some(LastFetch {
                began_at: now,
                failure: fetched.as_ref().err().cloned(),
            });
            let set = entry.set.insert(fetched?);
            set.signing_key(&key_id)
                .cloned()
                .ok_or(VerificationError::UnknownKey(key_id))
        });
        match fetching.await {
            Ok(found) => found,
            // The task is aborted by no one, so its error is a panic.
            Err(error) => resume_unwind(error.into_panic()),
        }
    }
}

/// The key set that answers `request`, with the lifetime its response states.
async fn fetch(request: RequestBuilder) -> Result<CachedSet, KeySetFailure> {
    let failed = |error| KeySetFailure::Request(Arc::new(error));
    let response = request.send().await.map_err(failed)?;
    let status = response.status();
    if !status.is_success() {
        return Err(KeySetFailure::Status(status));
    }
    let lifetime = lifetime(response.headers());
    let body = body::read(response, MAX_KEY_SET_BYTES)
        .await
        .map_err(failed)?;
    if body.truncated {
        return Err(KeySetFailure::TooLarge);
    }
    let keys = serde_json::from_slice::<JwkSet>(&body.bytes)
        .map_err(|error| KeySetFailure::NotKeySet(Arc::new(error)))?;
    Ok(CachedSet {
        keys,
        fetched_at: Instant::now(),
        lifetime,
    })
}

/// A token whose signature or lifetime does not hold, or whose signer's key
/// cannot be obtained. Only [`VerificationError::KeySet`] may pass once
/// the key set can be fetched again.
#[derive(Debug, Error)]
pub enum VerificationError {
    /// The token is not a JSON Web Token.
    #[error("not a JSON Web Token")]
    Malformed(#[source] jsonwebtoken::errors::Error),
    /// The token is signed with an algorithm other than RS256.
    #[error("the token is not signed with RS256")]
    UnsupportedAlgorithm,
    /// The token's header names no key.
    #[error("the token's header names no key")]
    MissingKeyId,
    /// The key set has no RS256 signing key with the identifier the token
    /// names.
    #[error("the key set has no signing key {0}")]
    UnknownKey(String),
    /// The key set's entry for the key is not a usable RSA public key.
    #[error("the key set's key is not usable")]
    InvalidKey(#[source] jsonwebtoken::errors::Error),
    /// The key set could not be obtained.
    #[error("the key set cannot be obtained")]
    KeySet(#[from] KeySetError),
    /// The signature does not match the key.
    #[error("the signature does not match the key")]
    InvalidSignature,
    /// The token's `exp` claim has passed.
    #[error("the token has expired")]
    Expired,
    /// The token's `nbf` claim is in the future.
    #[error("the token is not valid before its nbf time")]
    NotYetValid,
    /// The token has no `exp` claim, or an `exp` or `nbf` claim that is
    /// not a number.
    #[error("the token's exp or nbf claim is missing or not a number")]
    InvalidLifetime(#[source] jsonwebtoken::errors::Error),
    /// The claims do not have the form the caller asked for. No cause is
    /// kept, since the deserialiser's message may quote a claim's value.
    #[error("the claims do not have the form the message requires")]
    InvalidClaims,
}

/// A key set that cannot be fetched or read. [`KeySetCache`] returns the
/// same error for every token it rejects within 30 seconds of the failed
/// fetch.
#[derive(Debug, Clone, Error)]
#[error("the key set at {url}")]
pub struct KeySetError {
    /// The URL the key set was fetched from.
    pub url: Url,
    /// The fetch's request or status that failed, or a body too large or no
    /// key set.
    #[source]
    pub failure: KeySetFailure,
}

/// The step of fetching a key set that failed. The request errors are
/// shared, since one failure is returned for several tokens.
#[derive(Debug, Clone, Error)]
pub enum KeySetFailure {
    /// The request failed.
    #[error("the request failed")]
    Request(#[source] Arc<reqwest::Error>),
    /// The response status is not a success.
    #[error("the response status is {0}")]
    Status(StatusCode),
    /// The response body is larger than 64 KiB.
    #[error("the response is larger than {} bytes", MAX_KEY_SET_BYTES)]
    TooLarge,
    /// The response body is not a JSON Web Key Set.
    #[error("not a JSON Web Key Set")]
    NotKeySet(#[source] Arc<serde_json::Error>),
}

/// What is known of the key set at one URL: the set last fetched, and the
/// last fetch.
#[derive(Debug, Default)]
struct CacheEntry {
    set: Option<CachedSet>,
    last_fetch: Option<LastFetch>,
}

impl CacheEntry {
    fn lookup(&self, key_id: &str, now: Instant) -> Lookup<'_> {
        let fresh = self
            .set
            .as_ref()
            .filter(|set| now.saturating_duration_since(set.fetched_at) < set.lifetime);
        if let Some(jwk) = fresh.and_then(|set| set.signing_key(key_id)) {
            return Lookup::Found(jwk);
        }
        let recent = self
            .last_fetch
            .as_ref()
            .filter(|fetch| now.saturating_duration_since(fetch.began_at) < REFETCH_INTERVAL);
        match (recent, fresh) {
            (None, _) => Lookup::Fetch,
            (
                Some(LastFetch {
                    failure: Some(failure),
                    ..
                }),
                None,
            ) => Lookup::Failed(failure),
            (Some(_), _) => Lookup::Unknown,
        }
    }
}

/// What to do for a key identifier, given what is known of the key set.
#[derive(Debug)]
enum Lookup<'a> {
    /// Use this key.
    Found(&'a Jwk),
    /// Fetch the key set.
    Fetch,
    /// Reject the token without fetching: the key set lacks the key.
    Unknown,
    /// Reject the token without fetching: the key set could not be fetched.
    Failed(&'a KeySetError),
}

/// A fetch of a key set: when it began, and why it failed if it did.
#[derive(Debug)]
struct LastFetch {
    began_at: Instant,
    failure: Option<KeySetError>,
}

/// A fetched key set, with when it was fetched and how long it is used.
#[derive(Debug)]
struct CachedSet {
    keys: JwkSet,
    fetched_at: Instant,
    lifetime: Duration,
}

impl CachedSet {
    /// The key `key_id`, unless the set marks it for a use or an algorithm
    /// other than signing with RS256.
    fn signing_key(&self, key_id: &str) -> Option<&Jwk> {
        self.keys.find(key_id).filter(|jwk| {
            jwk.common
                .public_key_use
                .as_ref()
                .is_none_or(|key_use| *key_use == PublicKeyUse::Signature)
                && jwk
                    .common
                    .key_algorithm
                    .is_none_or(|algorithm| algorithm == KeyAlgorithm::RS256)
        })
    }
}

/// How long a key set that came with `headers` is used: its `max-age`,
/// [`DEFAULT_LIFETIME`] without one, bounded by [`REFETCH_INTERVAL`] and
/// [`MAX_LIFETIME`].
fn lifetime(headers: &HeaderMap) -> Duration {
    max_age(headers)
        .unwrap_or(DEFAULT_LIFETIME)
        .clamp(REFETCH_INTERVAL, MAX_LIFETIME)
}

/// The `max-age` directive of the `Cache-Control` headers in `headers`. A
/// header that is not visible ASCII, or a `max-age` that is not a number of
/// seconds, is ignored, which leaves the set the default lifetime.
fn max_age(headers: &HeaderMap) -> Option<Duration> {
    headers
        .get_all(CACHE_CONTROL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .find_map(|directive| {
            let (name, value) = directive.trim().split_once('=')?;
            if !name.trim().eq_ignore_ascii_case("max-age") {
                return None;
            }
            value.trim().trim_matches('"').parse().ok()
        })
        .map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    use jsonwebtoken::jwk::{AlgorithmParameters, CommonParameters, RSAKeyParameters};
    use provatia_service_testing::{StandIn, http_client, seconds_since_epoch};
    use reqwest::header::HeaderValue;
    use serde_json::{Value, json};

    use crate::signing::{KeySet, SigningKey};

    fn jwk(key_id: &str, key_use: Option<PublicKeyUse>, algorithm: Option<KeyAlgorithm>) -> Jwk {
        Jwk {
            common: CommonParameters {
                key_id: Some(key_id.to_owned()),
                public_key_use: key_use,
                key_algorithm: algorithm,
                ..CommonParameters::default()
            },
            algorithm: AlgorithmParameters::RSA(RSAKeyParameters {
                n: "AQAB".to_owned(),
                e: "AQAB".to_owned(),
                ..RSAKeyParameters::default()
            }),
        }
    }

    /// An entry whose set holding `keys` was fetched at `fetched_at`.
    fn fetched(keys: Vec<Jwk>, lifetime: Duration, fetched_at: Instant) -> CacheEntry {
        CacheEntry {
            set: Some(CachedSet {
                keys: JwkSet { keys },
                fetched_at,
                lifetime,
            }),
            last_fetch: Some(LastFetch {
                began_at: fetched_at,
                failure: None,
            }),
        }
    }

    /// An entry whose set holding `keys` was fetched now, and when.
    fn cached(keys: Vec<Jwk>, lifetime: Duration) -> (CacheEntry, Instant) {
        let fetched_at = Instant::now();
        (fetched(keys, lifetime, fetched_at), fetched_at)
    }

    fn failure() -> KeySetError {
        KeySetError {
            url: Url::parse("https://platform.example/jwks").expect("a URL"),
            failure: KeySetFailure::Status(StatusCode::SERVICE_UNAVAILABLE),
        }
    }

    fn is_found(lookup: &Lookup<'_>, key: &Jwk) -> bool {
        matches!(lookup, Lookup::Found(found) if *found == key)
    }

    fn headers(values: &[&'static str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(CACHE_CONTROL, HeaderValue::from_static(value));
        }
        headers
    }

    #[test]
    fn a_failed_fetch_is_not_attempted_again_within_the_interval() {
        let at = Instant::now();
        let entry = CacheEntry {
            set: None,
            last_fetch: Some(LastFetch {
                began_at: at,
                failure: Some(failure()),
            }),
        };
        let soon = entry.lookup("a", at + Duration::from_secs(29));
        assert!(
            matches!(
                soon,
                Lookup::Failed(KeySetError {
                    failure: KeySetFailure::Status(StatusCode::SERVICE_UNAVAILABLE),
                    ..
                })
            ),
            "{soon:?}"
        );
        let later = entry.lookup("a", at + REFETCH_INTERVAL);
        assert!(matches!(later, Lookup::Fetch), "{later:?}");
    }

    #[test]
    fn a_failed_refetch_leaves_a_fresh_set_in_use_and_its_unknown_keys_unknown() {
        let key = jwk("a", None, None);
        let (mut entry, fetched_at) = cached(vec![key.clone()], DEFAULT_LIFETIME);
        let refetched_at = fetched_at + Duration::from_mins(1);
        entry.last_fetch = Some(LastFetch {
            began_at: refetched_at,
            failure: Some(failure()),
        });
        let soon = refetched_at + Duration::from_secs(29);
        assert!(is_found(&entry.lookup("a", soon), &key));
        assert!(matches!(entry.lookup("b", soon), Lookup::Unknown));
        assert!(matches!(
            entry.lookup("b", refetched_at + REFETCH_INTERVAL),
            Lookup::Fetch
        ));
    }

    /// lti/messages#Key set kept for its max-age
    #[test]
    fn a_fresh_set_holding_the_key_supplies_it() {
        let key = jwk("a", None, None);
        let (entry, at) = cached(vec![key.clone()], lifetime(&headers(&["max-age=3600"])));
        assert!(is_found(
            &entry.lookup("a", at + Duration::from_mins(30)),
            &key
        ));
    }

    /// lti/messages#Short max-age
    #[test]
    fn a_set_with_a_shorter_max_age_is_kept_for_30_seconds() {
        let key = jwk("a", None, None);
        let (entry, at) = cached(vec![key.clone()], lifetime(&headers(&["max-age=5"])));
        assert!(is_found(
            &entry.lookup("a", at + Duration::from_secs(20)),
            &key
        ));
        assert!(matches!(
            entry.lookup("a", at + REFETCH_INTERVAL),
            Lookup::Fetch
        ));
    }

    /// lti/messages#Long max-age
    #[test]
    fn a_set_with_a_longer_max_age_is_fetched_again_after_a_day() {
        let (entry, at) = cached(
            vec![jwk("a", None, None)],
            lifetime(&headers(&["max-age=604800"])),
        );
        assert!(matches!(
            entry.lookup("a", at + Duration::from_hours(25)),
            Lookup::Fetch
        ));
    }

    /// lti/messages#Key set without a max-age
    #[test]
    fn a_set_past_its_lifetime_is_fetched_again() {
        let (entry, at) = cached(vec![jwk("a", None, None)], lifetime(&headers(&[])));
        assert!(matches!(
            entry.lookup("a", at + Duration::from_mins(11)),
            Lookup::Fetch
        ));
    }

    /// lti/messages#Unknown key within 30 seconds of a fetch
    #[test]
    fn an_unknown_key_soon_after_a_fetch_is_rejected_without_fetching() {
        let (entry, at) = cached(vec![jwk("a", None, None)], DEFAULT_LIFETIME);
        for after in [Duration::from_secs(10), Duration::from_secs(29)] {
            assert!(matches!(entry.lookup("b", at + after), Lookup::Unknown));
        }
    }

    /// lti/messages#Key the kept set lacks
    #[tokio::test]
    async fn a_key_the_kept_set_lacks_verifies_in_the_set_fetched_again() {
        let rotated = SigningKey::generate().expect("a generated key");
        let set: KeySet = [&rotated].into_iter().collect();
        let server =
            StandIn::start(StatusCode::OK, "application/json", json!(set).to_string()).await;
        let a_minute_ago = Instant::now()
            .checked_sub(Duration::from_mins(1))
            .expect("a clock running for a minute");
        let kept = fetched(vec![jwk("a", None, None)], DEFAULT_LIFETIME, a_minute_ago);
        let key_sets = KeySetCache::new(http_client());
        key_sets
            .entries
            .lock()
            .expect("no thread panics holding the entries")
            .insert(
                server.url().clone(),
                Arc::new(tokio::sync::Mutex::new(kept)),
            );
        let token = rotated
            .sign(&json!({ "exp": seconds_since_epoch() + 300 }))
            .expect("a signed token");
        let verified: Result<Value, _> = key_sets.verify(server.url(), &token).await;
        assert!(verified.is_ok(), "{verified:?}");
        assert_eq!(server.requests().len(), 1);
    }

    #[test]
    fn a_key_for_encryption_or_another_algorithm_is_not_used_for_signatures() {
        let signing = jwk(
            "signing",
            Some(PublicKeyUse::Signature),
            Some(KeyAlgorithm::RS256),
        );
        let (entry, at) = cached(
            vec![
                jwk("encryption", Some(PublicKeyUse::Encryption), None),
                jwk("ps256", None, Some(KeyAlgorithm::PS256)),
                signing.clone(),
            ],
            DEFAULT_LIFETIME,
        );
        assert!(matches!(entry.lookup("encryption", at), Lookup::Unknown));
        assert!(matches!(entry.lookup("ps256", at), Lookup::Unknown));
        assert!(is_found(&entry.lookup("signing", at), &signing));
    }

    #[test]
    fn max_age_is_read_from_any_cache_control_directive() {
        assert_eq!(
            max_age(&headers(&["public, Max-Age=300"])),
            Some(Duration::from_secs(300))
        );
        assert_eq!(
            max_age(&headers(&["no-transform", "max-age=\"60\""])),
            Some(Duration::from_secs(60))
        );
        assert_eq!(max_age(&headers(&["no-cache"])), None);
        assert_eq!(max_age(&headers(&[])), None);
    }
}
