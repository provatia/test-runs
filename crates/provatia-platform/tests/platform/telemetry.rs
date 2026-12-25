//! What an instance without a kernel exports of itself.

use provatia_platform::access::{Role, Scope};
use provatia_service_testing::http_client;
use reqwest::StatusCode;
use tokio::task::JoinSet;

use crate::instance::Served;
use crate::instance::exports::{collector, latest_once};
use crate::support::{KERNEL, signed_in};

/// platform/operations#Database connections in use
#[tokio::test]
async fn the_share_of_the_pool_that_requests_hold_is_exported() {
    let (instance, administrator) = signed_in(&[Role::Administrator]).await;
    let issued = instance
        .platform_credential(&administrator, &[Scope::EventsRead.name()])
        .await;
    let secret = issued["secret"].as_str().expect("a secret");
    let collector = collector().await;
    let served = Served::exporting(
        &instance.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &collector,
    )
    .await;
    // Each request holds a connection while it waits to read its credential.
    let mut holder = instance.database.pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE platform_credentials")
        .execute(&mut *holder)
        .await
        .expect("the table is locked");
    let mut requests = JoinSet::new();
    for _ in 0..4 {
        let url = served.url().join("/v1/events").expect("a path");
        let request = http_client().get(url).bearer_auth(secret);
        requests.spawn(async move { request.send().await.expect("an answer").status() });
    }

    let share = latest_once(
        &collector,
        "provatia.db.client.connection.utilization",
        Some(("db.client.connection.pool.name", "main")),
        0.4,
    )
    .await;

    holder.rollback().await.expect("the table is released");
    for status in requests.join_all().await {
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(share, Some(0.4));
}
