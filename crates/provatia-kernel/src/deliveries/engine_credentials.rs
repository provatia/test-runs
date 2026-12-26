//! The credentials of CAT engines that a request gives a delivery, as its
//! creation and its change read them.

use std::collections::BTreeSet;

use provatia_api::member;
use reqwest::Url;
use serde_json::Value;
use utoipa::ToSchema;

use crate::api::body::Members;
use crate::api::problem::{ApiError, Code};
use crate::cat_engines::sections::EngineCredentials;
use crate::cat_engines::{CredentialKeys, Credentials};

/// The CAT engines a request may give credentials for, one entry each, a
/// chosen value.
const MAX_CAT_ENGINES: usize = 16;

/// The longest engine reference or token endpoint a request gives, in bytes:
/// a reference fits the 2,704 that PostgreSQL lets the key of an index hold.
const MAX_URL_BYTES: usize = 2048;

/// The longest secret of an engine's client, in characters, a chosen value.
const MAX_SECRET_CHARACTERS: usize = 1024;

// A request holds them as `EngineCredentials`, whose `Debug` form leaves out
// the secret.
/// The CAT engine credentials a client gives for one engine.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it only describes the credentials in the API description"
)]
pub(super) struct CatEngineCredentials {
    /// The engine reference: the `href` of the `qti-adaptive-engine-ref`
    /// that names the engine, as the description of the test version lists it
    /// in `adaptive_sections`, of 1 to 2048 bytes in UTF-8.
    #[schema(min_length = 1, max_length = 2048)]
    engine: String,
    /// The OAuth 2.0 client identifier the engine registered the kernel
    /// with, of 1 to 255 characters.
    #[schema(min_length = 1, max_length = 255)]
    client_id: String,
    /// The client's secret, of 1 to 1024 characters.
    #[schema(min_length = 1, max_length = 1024)]
    client_secret: String,
    /// The `http` or `https` URL of the token endpoint that grants the
    /// client access tokens, of at most 2048 bytes in UTF-8, without a user
    /// name or password, which a log could show.
    #[schema(value_type = String, format = "uri", max_length = 2048)]
    token_endpoint: Url,
}

/// The `cat_engine_credentials` of `members`, at most one entry for each
/// engine.
pub(super) fn read(members: &mut Members) -> Option<Vec<EngineCredentials>> {
    let credentials = members.optional_each(
        "cat_engine_credentials",
        0..=MAX_CAT_ENGINES,
        engine_credentials,
    );
    let mut engines = BTreeSet::new();
    for given in credentials.iter().flatten() {
        if !engines.insert(given.engine.as_str()) {
            members.fault(
                "cat_engine_credentials",
                &format!("names the CAT engine {} more than once", given.engine),
            );
        }
    }
    credentials
}

/// The one of `keys` that seals the credentials a request gives.
///
/// # Errors
///
/// Refuses the request while the kernel holds none
/// (`content_not_deliverable`).
pub(super) fn sealing_key(keys: Option<&CredentialKeys>) -> Result<&CredentialKeys, ApiError> {
    keys.ok_or_else(|| {
        ApiError::new(
            Code::ContentNotDeliverable,
            "the test has adaptive sections, and the kernel holds no key to seal the credentials of their CAT engines with",
        )
    })
}

/// The credentials of one CAT engine that the members of `entry` hold.
fn engine_credentials(entry: &mut Members) -> Option<EngineCredentials> {
    let engine = entry.required("engine", |value| url(value).map(str::to_owned));
    let client_id = entry.required("client_id", member::short_string);
    let client_secret = entry.required("client_secret", secret);
    let token_endpoint = entry.required("token_endpoint", |value| {
        Url::parse(url(value)?)
            .ok()
            .filter(|url| {
                ["http", "https"].contains(&url.scheme())
                    && url.username().is_empty()
                    && url.password().is_none()
            })
            .ok_or_else(|| {
                "must be an http or https URL without a user name or password".to_owned()
            })
    });
    Some(EngineCredentials {
        engine: engine?,
        credentials: Credentials {
            client_id: client_id?,
            client_secret: client_secret?,
            token_endpoint: token_endpoint?,
        },
    })
}

/// The text of a URL, whatever it names, of at most [`MAX_URL_BYTES`].
fn url(value: &Value) -> Result<&str, String> {
    value
        .as_str()
        .filter(|url| (1..=MAX_URL_BYTES).contains(&url.len()))
        .ok_or_else(|| format!("must be a string of 1 to {MAX_URL_BYTES} bytes in UTF-8"))
}

/// Reads a secret of at most [`MAX_SECRET_CHARACTERS`].
fn secret(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .filter(|secret| (1..=MAX_SECRET_CHARACTERS).contains(&secret.chars().count()))
        .map(str::to_owned)
        .ok_or_else(|| format!("must be a string of 1 to {MAX_SECRET_CHARACTERS} characters"))
}
