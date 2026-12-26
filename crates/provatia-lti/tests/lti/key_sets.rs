//! Verifying tokens against a key set fetched over HTTP.

use std::time::Duration;

use axum::Router;
use axum::routing::get;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use provatia_lti::{KeySet, KeySetCache, KeySetError, KeySetFailure, VerificationError};
use provatia_service_testing::{LocalServer, StandIn, http_client, seconds_since_epoch};
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::support::{KEYS, key_set_server};

fn claims() -> Value {
    json!({ "iss": "https://platform.example", "exp": seconds_since_epoch() + 300 })
}

fn key_sets() -> KeySetCache {
    KeySetCache::new(http_client())
}

/// A key set server that answers every request with 503.
async fn unavailable_key_set_server() -> StandIn {
    StandIn::start(StatusCode::SERVICE_UNAVAILABLE, "application/json", "{}").await
}

#[tokio::test]
async fn a_token_signed_with_a_published_key_verifies_with_its_claims() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let claims = claims();
    let token = key.sign(&claims).expect("a signed token");
    let verified: Value = key_sets()
        .verify(server.url(), &token)
        .await
        .expect("a verified token");
    assert_eq!(verified, claims);
}

/// lti/messages#Signature by another key
#[tokio::test]
async fn a_token_signed_with_a_key_absent_from_the_fetched_key_set_fails_verification() {
    let [published, absent] = &*KEYS;
    let server = key_set_server(&[published]).await;
    let token = absent.sign(&claims()).expect("a signed token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("an unknown key");
    assert!(
        matches!(
            &error,
            VerificationError::UnknownKey(key_id) if key_id == absent.key_id()
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_token_naming_a_published_key_but_signed_with_another_fails_verification() {
    let [published, other] = &*KEYS;
    let server = key_set_server(&[published]).await;
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(published.key_id().to_owned());
    let encoding = EncodingKey::from_rsa_pem(other.as_pem().as_bytes()).expect("a key");
    let token = jsonwebtoken::encode(&header, &claims(), &encoding).expect("a token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("a wrong signature");
    assert!(
        matches!(error, VerificationError::InvalidSignature),
        "{error}"
    );
}

#[tokio::test]
async fn a_token_signed_with_another_algorithm_fails_verification() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let mut header = Header::new(Algorithm::HS256);
    header.kid = Some(key.key_id().to_owned());
    let secret = EncodingKey::from_secret(b"a shared secret").expect("a secret");
    let token = jsonwebtoken::encode(&header, &claims(), &secret).expect("a token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("an unsupported algorithm");
    assert!(
        matches!(error, VerificationError::UnsupportedAlgorithm),
        "{error}"
    );
}

/// The header is `{"alg":"none"}`, and the signature empty, as RFC 7519,
/// section 6, writes an unsecured token.
#[tokio::test]
async fn an_unsecured_token_fails_verification() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let signed = key.sign(&claims()).expect("a signed token");
    let payload = signed.split('.').nth(1).expect("the claims");
    let error = key_sets()
        .verify::<Value>(server.url(), &format!("eyJhbGciOiJub25lIn0.{payload}."))
        .await
        .expect_err("an unsecured token");
    assert!(matches!(error, VerificationError::Malformed(_)), "{error}");
}

#[tokio::test]
async fn a_token_without_a_key_identifier_fails_verification() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let encoding = EncodingKey::from_rsa_pem(key.as_pem().as_bytes()).expect("a key");
    let token = jsonwebtoken::encode(&Header::new(Algorithm::RS256), &claims(), &encoding)
        .expect("a token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("no key identifier");
    assert!(matches!(error, VerificationError::MissingKeyId), "{error}");
}

#[tokio::test]
async fn a_token_whose_header_is_longer_than_2_kib_is_not_read() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let encoding = EncodingKey::from_rsa_pem(key.as_pem().as_bytes()).expect("a key");
    let verified = async |certificate: usize| {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(key.key_id().to_owned());
        header.x5c = Some(vec!["a".repeat(certificate)]);
        let token = jsonwebtoken::encode(&header, &claims(), &encoding).expect("a token");
        key_sets().verify::<Value>(server.url(), &token).await
    };
    assert!(verified(1_300).await.is_ok());
    let error = verified(1_500).await.expect_err("a header too long");
    assert!(matches!(error, VerificationError::Malformed(_)), "{error}");
}

#[tokio::test]
async fn an_expired_token_fails_verification() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let token = key
        .sign(&json!({ "exp": seconds_since_epoch() - 120 }))
        .expect("a signed token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("an expired token");
    assert!(matches!(error, VerificationError::Expired), "{error}");
}

#[tokio::test]
async fn a_token_that_states_no_expiry_or_is_not_yet_valid_fails_verification() {
    let [key, _] = &*KEYS;
    let server = key_set_server(&[key]).await;
    let key_sets = key_sets();
    let verified = async |claims: Value| {
        let token = key.sign(&claims).expect("a signed token");
        key_sets.verify::<Value>(server.url(), &token).await
    };
    let now = seconds_since_epoch();
    let endless = verified(json!({ "iss": "https://platform.example" })).await;
    assert!(
        matches!(endless, Err(VerificationError::InvalidLifetime(_))),
        "{endless:?}"
    );
    let early = verified(json!({ "exp": now + 300, "nbf": now + 120 })).await;
    assert!(
        matches!(early, Err(VerificationError::NotYetValid)),
        "{early:?}"
    );
    let skewed = verified(json!({ "exp": now + 300, "nbf": now + 30 })).await;
    assert!(skewed.is_ok(), "{skewed:?}");
}

#[tokio::test]
async fn a_key_set_is_fetched_once_while_fresh() {
    let [published, absent] = &*KEYS;
    let server = key_set_server(&[published]).await;
    let key_sets = key_sets();
    for _ in 0..2 {
        let token = published.sign(&claims()).expect("a signed token");
        key_sets
            .verify::<Value>(server.url(), &token)
            .await
            .expect("a verified token");
    }
    let unknown = absent.sign(&claims()).expect("a signed token");
    let error = key_sets
        .verify::<Value>(server.url(), &unknown)
        .await
        .expect_err("an unknown key");
    assert!(
        matches!(&error, VerificationError::UnknownKey(key_id) if key_id == absent.key_id()),
        "{error}"
    );
    assert_eq!(server.requests().len(), 1);
}

/// The browser of each launch leaves as soon as the key set is asked for.
///
/// lti/messages#Unknown key within 30 seconds of a fetch
#[tokio::test]
async fn a_key_set_is_fetched_once_though_those_who_asked_for_it_leave() {
    let [published, absent] = &*KEYS;
    let (asked, mut asks) = mpsc::unbounded_channel();
    let set = json!(KeySet::from_iter([published])).to_string();
    let answer = move || {
        let (asked, set) = (asked.clone(), set.clone());
        async move {
            asked.send(()).expect("the test goes on");
            tokio::time::sleep(Duration::from_millis(100)).await;
            set
        }
    };
    let server = LocalServer::start(async { Router::new().route("/", get(answer)) }).await;
    let key_sets = key_sets();
    let token = absent.sign(&claims()).expect("a signed token");
    tokio::select! {
        verified = key_sets.verify::<Value>(server.url(), &token) => {
            panic!("verified before the key set came: {verified:?}")
        }
        asked = asks.recv() => asked.expect("the key set is asked for"),
    }
    let error = key_sets
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("an unknown key");
    assert!(matches!(error, VerificationError::UnknownKey(_)), "{error}");
    assert!(asks.try_recv().is_err(), "the key set was fetched twice");
}

#[tokio::test]
async fn a_key_set_that_cannot_be_fetched_fails_verification() {
    let [key, _] = &*KEYS;
    let server = unavailable_key_set_server().await;
    let token = key.sign(&claims()).expect("a signed token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("no key set");
    assert!(
        matches!(
            &error,
            VerificationError::KeySet(KeySetError {
                    url,
                    failure: KeySetFailure::Status(StatusCode::SERVICE_UNAVAILABLE),
                }) if url == server.url()
        ),
        "{error}"
    );
}

/// RFC 7517, section 5, has a reader ignore the keys it does not understand.
#[tokio::test]
async fn keys_of_kinds_the_verification_does_not_know_leave_the_others_of_their_set_in_use() {
    let [key, _] = &*KEYS;
    let mut set = json!(KeySet::from_iter([key]));
    let keys = set["keys"].as_array_mut().expect("the keys");
    for unknown in [
        json!({ "kty": "AKP", "alg": "ML-DSA-65", "kid": "later", "pub": "AQAB" }),
        json!({ "kty": "EC", "crv": "secp256k1", "kid": "curve", "x": "AQAB", "y": "AQAB" }),
        json!({ "kty": "OKP", "crv": "Ed448", "kid": "edwards", "x": "AQAB" }),
        json!({ "kty": "RSA", "kid": "incomplete" }),
        json!({ "kty": "RSA", "use": "sig", "key_ops": ["later"], "kid": "use", "n": "AQAB", "e": "AQAB" }),
    ] {
        keys.insert(0, unknown);
    }
    let server = StandIn::start(StatusCode::OK, "application/json", set.to_string()).await;
    let token = key.sign(&claims()).expect("a signed token");
    let verified = key_sets().verify::<Value>(server.url(), &token).await;
    assert!(verified.is_ok(), "{verified:?}");
}

/// A learning platform publishes the keys of its rotation, with the
/// certificates of each, and refusing them would refuse all of its launches.
#[tokio::test]
async fn a_key_set_of_many_kilobytes_is_read() {
    let [key, _] = &*KEYS;
    let mut set = json!(KeySet::from_iter([key]));
    set["keys"][0]["x5c"] = json!(["A".repeat(60 * 1024)]);
    let server = StandIn::start(StatusCode::OK, "application/json", set.to_string()).await;
    let token = key.sign(&claims()).expect("a signed token");
    let verified = key_sets().verify::<Value>(server.url(), &token).await;
    assert!(verified.is_ok(), "{verified:?}");
}

#[tokio::test]
async fn a_key_set_larger_than_64_kib_is_not_read() {
    let [key, _] = &*KEYS;
    let mut set = json!(KeySet::from_iter([key]));
    set["padding"] = json!("x".repeat(64 * 1024));
    let server = StandIn::start(StatusCode::OK, "application/json", set.to_string()).await;
    let token = key.sign(&claims()).expect("a signed token");
    let error = key_sets()
        .verify::<Value>(server.url(), &token)
        .await
        .expect_err("no key set");
    assert!(
        matches!(
            &error,
            VerificationError::KeySet(KeySetError {
                failure: KeySetFailure::TooLarge,
                ..
            })
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_key_set_that_cannot_be_fetched_is_not_requested_again_at_once() {
    let [key, other] = &*KEYS;
    let server = unavailable_key_set_server().await;
    let key_sets = key_sets();
    let mut errors = Vec::new();
    for signer in [key, other, key] {
        let token = signer.sign(&claims()).expect("a signed token");
        let error = key_sets
            .verify::<Value>(server.url(), &token)
            .await
            .expect_err("no key set");
        errors.push(error);
    }
    assert_eq!(server.requests().len(), 1);
    assert!(
        errors.iter().all(|error| matches!(
            error,
            VerificationError::KeySet(KeySetError {
                failure: KeySetFailure::Status(StatusCode::SERVICE_UNAVAILABLE),
                ..
            })
        )),
        "{errors:?}"
    );
}
