//! The tool whose database server is gone, without closing its connections, as
//! when its host or its network fails, or closing them, as when it stops.

use std::time::{Duration, Instant};

use axum::http::StatusCode;
use provatia_kernel_client::{AttemptId, EventPosition};
use provatia_lti_tool::database::DATABASE;
use provatia_lti_tool::score_publication;
use provatia_lti_tool::score_publication::Unrecorded;
use provatia_lti_tool::score_publication::queue::{self, ResultRevision};
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::{
    FreezingProxy, LocalServer, LogCapture, end_waiting_connections, http_client, wait_for_locks,
};
use serde_json::json;
use sqlx::{AssertSqlSafe, Postgres, Transaction};
use time::OffsetDateTime;
use tokio::task::JoinSet;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, kernel, kernel_with_status, record_attempt, stop};

/// The connections an instance holds to its database, each taken by one of
/// the requests that wait as the server goes.
const CONNECTIONS: usize = 10;

/// A transaction that holds `table` of `tool`, for what the tool does next to
/// wait for it.
async fn locked(tool: &Installation, table: &str) -> Transaction<'static, Postgres> {
    let mut holder = tool
        .database
        .pool
        .begin()
        .await
        .expect("the transaction opens");
    sqlx::query(AssertSqlSafe(format!("LOCK TABLE {table}")))
        .execute(&mut *holder)
        .await
        .expect("the table is locked");
    holder
}

/// Once `count` connections through `proxy` wait for `holder`, has their
/// server go and another take its place, and returns when it did.
async fn vanish(
    tool: &Installation,
    holder: Transaction<'static, Postgres>,
    proxy: &FreezingProxy,
    count: usize,
) -> Instant {
    wait_for_locks(&tool.database.pool, i64::try_from(count).expect("a count")).await;
    proxy.freeze();
    proxy.thaw();
    holder.rollback().await.expect("the table is released");
    Instant::now()
}

/// The state of `tool` on its database through a proxy, for a follower.
async fn behind_a_proxy(tool: &Installation) -> (FreezingProxy, ToolState) {
    let (proxy, url) = FreezingProxy::before(tool.database.url()).await;
    let pool = DATABASE.open(&url).await.expect("the database");
    let state = ToolState::load(pool, tool.configuration.clone()).await;
    (proxy, state.expect("a signing key"))
}

/// Waits until `holds` does, which it must within a minute of `gone`.
async fn within_a_minute(gone: Instant, mut holds: impl AsyncFnMut() -> bool) {
    while !holds().await {
        assert!(gone.elapsed() < Duration::from_secs(60), "not in a minute");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// services/operations#Database server gone during requests
#[tokio::test]
async fn requests_whose_server_is_gone_are_answered_and_leave_the_tool_its_connections() {
    let tool = Installation::start(KERNEL).await;
    let (proxy, url) = FreezingProxy::before(tool.database.url()).await;
    let configuration = tool.configuration.clone();
    // The tool connects on the server's runtime, as `Installation` does.
    let served = LocalServer::start(async move {
        let pool = DATABASE.open(&url).await.expect("the database");
        let state = ToolState::load(pool, configuration).await;
        provatia_service::app(&state.expect("a signing key"))
    })
    .await;
    let key_set = served.url().join("jwks").expect("a path");
    let read = || {
        http_client()
            .get(key_set.clone())
            .timeout(Duration::from_secs(90))
            .send()
    };
    let holder = locked(&tool, "signing_keys").await;
    let mut reads = JoinSet::new();
    for _ in 0..CONNECTIONS {
        reads.spawn(read());
    }

    let gone = vanish(&tool, holder, &proxy, CONNECTIONS).await;

    for answer in reads.join_all().await {
        let answer = answer.expect("the tool answers");
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
        let page = answer.text().await.expect("a page");
        assert!(page.contains("Try again in a moment."), "{page}");
    }
    let after = gone.elapsed();
    assert!(after < Duration::from_secs(60), "answered after {after:?}");
    let deadline = Instant::now() + Duration::from_secs(30);
    while read().await.expect("the tool answers").status() != StatusCode::OK {
        assert!(Instant::now() < deadline, "the tool reads its keys again");
    }
}

/// services/operations#Database server stopped during requests
#[tokio::test]
async fn a_request_whose_connection_the_server_ends_is_answered_and_the_next_is_served() {
    let tool = Installation::start(KERNEL).await;
    let read = || {
        http_client()
            .get(tool.configuration.public_urls.key_set.clone())
            .timeout(Duration::from_secs(90))
            .send()
    };
    let holder = locked(&tool, "signing_keys").await;

    let (answer, ()) = tokio::join!(read(), async {
        end_waiting_connections(&tool.database.pool, 1).await;
        holder.rollback().await.expect("the table is released");
    });

    let answer = answer.expect("the tool answers");
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    let page = answer.text().await.expect("a page");
    assert!(page.contains("Try again in a moment."), "{page}");
    let next = read().await.expect("the tool answers");
    assert_eq!(next.status(), StatusCode::OK);
}

/// services/operations#Request while the database server is gone
#[tokio::test]
async fn a_request_that_finds_no_server_is_answered_with_the_page_that_says_to_try_again() {
    let tool = Installation::start(KERNEL).await;
    let (proxy, url) = FreezingProxy::before(tool.database.url()).await;
    let configuration = tool.configuration.clone();
    let served = LocalServer::start(async move {
        let pool = DATABASE.open(&url).await.expect("the database");
        let state = ToolState::load(pool, configuration).await;
        provatia_service::app(&state.expect("a signing key"))
    })
    .await;
    proxy.freeze();
    for path in [
        "jwks",
        "login?iss=https://school.example&login_hint=1&target_link_uri=x",
    ] {
        let answer = http_client()
            .get(served.url().join(path).expect("a path"))
            .timeout(Duration::from_secs(60))
            .send()
            .await
            .expect("the tool answers");
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE, "{path}");
        let page = answer.text().await.expect("a page");
        assert!(page.contains("Try again in a moment."), "{page}");
    }
}

/// lti/score-publication#Database server gone while scores are followed
#[tokio::test]
async fn a_follower_whose_server_is_gone_reads_the_event_log_again() {
    let logged = json!({
        "position": "1",
        "type": "candidate.erased",
        "occurred_at": "2026-12-07T10:00:00Z",
        "resource": { "type": "candidate" },
        "state": { "erasure": "ers_01m92r3fq8e1ab6n6ekr2wq0vd", "attempts": [] },
    });
    let kernel = kernel_with_status(StatusCode::OK, "final", 1.0, 1.0, vec![logged]).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let (proxy, state) = behind_a_proxy(&tool).await;
    let holder = locked(&tool, "event_positions").await;
    let follower = tokio::spawn(score_publication::follow(state, registration));

    let gone = vanish(&tool, holder, &proxy, 1).await;

    within_a_minute(gone, async || {
        let position = queue::load_position(&tool.database.pool, registration).await;
        position.expect("the stored position").is_some()
    })
    .await;
    stop(follower).await;
}

/// The follower beside the publication goes on, with a connection of its own.
#[tokio::test]
async fn a_publication_whose_server_is_gone_fails_and_leaves_the_score() {
    let logs = LogCapture::start();
    let kernel = kernel(StatusCode::OK, 1.0, 1.0).await;
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let attempt = AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned());
    let pool = &tool.database.pool;
    let line_item = tool.platform.declare_line_item("link-1");
    record_attempt(
        pool,
        attempt.as_str(),
        "learner-1",
        Some(line_item.as_str()),
    )
    .await;
    let occurred_at = OffsetDateTime::now_utc();
    let score = ResultRevision {
        attempt,
        revision: 1,
        made_at: occurred_at,
    };
    let position = EventPosition::from("1".to_owned());
    queue::update_position(
        pool,
        registration,
        None,
        &position,
        &[score],
        &[],
        &Unrecorded::default(),
    )
    .await
    .expect("the pending score");
    let (proxy, state) = behind_a_proxy(&tool).await;
    let holder = locked(&tool, "attempt_line_items").await;
    let follower = tokio::spawn(score_publication::follow(state, registration));

    let gone = vanish(&tool, holder, &proxy, 1).await;

    let issuer = json!(tool.platform.issuer());
    within_a_minute(gone, async || {
        let failed = logs.records(|record| {
            record["message"] == "the scores waiting cannot be published"
                && record["issuer"] == issuer
        });
        !failed.is_empty()
    })
    .await;
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM pending_scores")
        .fetch_one(pool)
        .await
        .expect("the scores");
    assert_eq!(waiting, 1);
    stop(follower).await;
}
