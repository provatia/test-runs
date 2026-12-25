//! The key set and configuration the tool publishes.

use provatia_lti::KeySetCache;
use provatia_lti_tool::signing_keys::{self, ParsedKeys};
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::{http_client, seconds_since_epoch};
use serde_json::{Value, json};

use crate::support::KERNEL;

/// lti/registrations#Learning platform fetches the key set
/// lti/messages#Key set lifetime
#[tokio::test]
async fn a_learning_platform_fetching_the_key_set_receives_the_tools_current_public_keys() {
    let tool = Installation::start(KERNEL).await;
    let (database, configuration) = (&tool.database, &tool.configuration);
    let stored = signing_keys::list(
        &database.pool,
        &configuration.secret_keys,
        &ParsedKeys::default(),
    )
    .await
    .expect("the signing keys");
    let response = http_client()
        .get(configuration.public_urls.key_set.clone())
        .send()
        .await
        .expect("a response");
    assert_eq!(
        response
            .headers()
            .get("cache-control")
            .and_then(|value| value.to_str().ok()),
        Some("max-age=30")
    );
    let published: Value = response.json().await.expect("a key set");
    let key_ids: Vec<&str> = published["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|key| key["kid"].as_str().expect("a key identifier"))
        .collect();
    let stored_ids: Vec<&str> = stored.iter().map(|key| key.key_id()).collect();
    assert_eq!(key_ids, stored_ids);

    let now = seconds_since_epoch();
    let token = stored[0]
        .sign(&json!({ "iss": "provatia-tool", "exp": now + 60 }))
        .expect("a signed message");
    let verified: Value = KeySetCache::new(http_client())
        .verify(&configuration.public_urls.key_set, &token)
        .await
        .expect("a message the published key set verifies");
    assert_eq!(verified["iss"], "provatia-tool");
}

/// lti/registrations#Configuration document
#[tokio::test]
async fn the_configuration_names_the_urls_a_learning_platform_registers() {
    let tool = Installation::start(KERNEL).await;
    let urls = &tool.configuration.public_urls;
    let published: Value = http_client()
        .get(urls.configuration.clone())
        .send()
        .await
        .expect("a response")
        .json()
        .await
        .expect("a configuration");
    let base = urls.login.join("/").expect("the tool's base URL");
    assert_eq!(
        published,
        json!({
            "initiate_login_uri": format!("{base}login"),
            "redirect_uris": [format!("{base}launch")],
            "target_link_uri": format!("{base}launch"),
            "jwks_uri": format!("{base}jwks"),
        })
    );
}
