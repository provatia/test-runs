//! Signing keys, and a key set server.

use std::sync::LazyLock;

use provatia_lti::{KeySet, SigningKey};
use provatia_service_testing::StandIn;
use reqwest::StatusCode;
use serde_json::json;

/// Two keys, generated once: key generation takes most of a test's time.
pub(crate) static KEYS: LazyLock<[SigningKey; 2]> = LazyLock::new(|| {
    [SigningKey::generate(), SigningKey::generate()].map(|key| key.expect("a generated key"))
});

/// A server publishing the key set of `keys` at every path.
pub(crate) async fn key_set_server(keys: &[&SigningKey]) -> StandIn {
    let set: KeySet = keys.iter().copied().collect();
    StandIn::start(StatusCode::OK, "application/json", json!(set).to_string()).await
}
