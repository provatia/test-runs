//! The configuration each command of the tool's executable reads from its
//! environment.

use std::process::Command;

use provatia_lti_tool::configuration;
use provatia_lti_tool_testing::{SECRET_KEY, ToolDatabase};

/// Serves the tool on a new database with `variables`, and checks that it
/// exits with status 2, naming `refused`, with the database unchanged.
async fn assert_refused(variables: &[(&str, &str)], refused: &str) {
    let database = ToolDatabase::create().await;
    let output = provatia_service_testing::output(
        Command::new(env!("CARGO_BIN_EXE_provatia-lti-tool"))
            .arg("serve")
            .env_clear()
            .env(configuration::DATABASE_URL, database.url())
            .envs(variables.iter().copied()),
    )
    .expect("the tool runs and exits");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(refused), "{stderr}");
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM signing_keys")
        .fetch_one(&database.pool)
        .await
        .expect("the signing keys");
    assert_eq!(keys, 0, "the tool generated no signing key");
}

/// services/operations#Required variable missing
#[tokio::test]
async fn serving_without_the_public_url_exits_with_status_2_naming_it() {
    assert_refused(&[], configuration::PUBLIC_URL).await;
}

/// services/operations#Address of the kernel with a path
#[tokio::test]
async fn serving_with_a_path_in_the_kernels_address_exits_with_status_2_naming_it() {
    let variables = [
        (configuration::PUBLIC_URL, "https://tool.example/"),
        (configuration::KERNEL_URL, "https://tool.example/kernel/"),
    ];
    assert_refused(&variables, configuration::KERNEL_URL).await;
}

/// lti/operations#Directory without the player bundle
#[tokio::test]
async fn serving_without_the_player_bundle_exits_with_status_2_naming_the_file() {
    let variables = [
        (configuration::PUBLIC_URL, "https://tool.example/"),
        (configuration::KERNEL_URL, "https://kernel.example/"),
        (configuration::PLAYER_DIRECTORY, env!("CARGO_MANIFEST_DIR")),
        (configuration::SECRET_KEY, SECRET_KEY),
    ];
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/frame-script-hashes.json");
    assert_refused(&variables, file).await;
}
