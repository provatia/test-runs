//! The notifications that wake waiting requests: an instance listens on its
//! database before it serves, and reads every waiting request's state again
//! once a lost listening connection is replaced.

use std::time::{Duration, Instant};

use provatia_kernel::configuration::DatabaseName;
use reqwest::{Method, StatusCode};
use sqlx::PgPool;

use provatia_service_testing::{LoggedStatement, StatementLog};

use crate::support::{
    Api, CANDIDATE, CandidateAttempt, Installation, SCOPES, TenantClient, WAIT_SECONDS,
    attempt_uuid, eu2, poll, reads_attempt_state,
};

/// Whether `statement` starts listening on a channel.
fn listens(statement: &LoggedStatement) -> bool {
    statement.message.starts_with("statement: LISTEN ")
}

/// The version of the attempt `status` states.
fn version(status: &serde_json::Value) -> i64 {
    status["version"].as_i64().expect("the state has a version")
}

/// Ends the connection that listens for notifications on `database`, as a
/// failure of the network or the database server does.
async fn end_listening_connection(database: &PgPool) {
    let ended: Vec<bool> = sqlx::query_scalar(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname = current_database() AND query LIKE 'LISTEN %'",
    )
    .fetch_all(database)
    .await
    .expect("the listening connection is ended");
    assert_eq!(ended, [true], "one connection listens");
}

/// Each database's notifications wake the requests waiting on it: a change
/// committed on the second database wakes its tenant's waiting request.
#[tokio::test]
async fn a_change_on_the_second_database_wakes_its_tenants_waiting_request() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let database = installation.database(&eu2);
    let log = StatementLog::start(database).await;
    let server = installation.serve().await;
    let tenant = installation.create_tenant(&eu2);
    let client = TenantClient::new(
        server.url(),
        installation.issue_credential(&tenant, &SCOPES),
    )
    .await;
    let (_, delivery) = client.deliver_planets().await;
    let (attempt, token) = client.start_attempt(&delivery, CANDIDATE).await;
    let state = format!("/v1/attempts/{attempt}/state");
    let seen = version(&client.api.send(client.api.get(&state, &token)).await.json());

    let started = Instant::now();
    let (followed, ()) = tokio::join!(
        client.api.send(
            client
                .api
                .get(&format!("{state}?seen={seen}&wait={WAIT_SECONDS}"), &token)
        ),
        async {
            log.statements_once(database, |statements| {
                statements
                    .iter()
                    .filter(|statement| reads_attempt_state(statement))
                    .count()
                    >= 2
            })
            .await;
            let ended = client
                .api
                .send(
                    client
                        .api
                        .request(Method::POST, &format!("/v1/attempts/{attempt}/end"))
                        .bearer_auth(&token),
                )
                .await;
            assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
        }
    );
    assert_eq!(followed.json()["state"], "completed");
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the end woke the request, not the end of its wait"
    );
}

/// How soon the request returns is a budget, which `performance/` measures.
#[tokio::test]
async fn a_change_made_through_one_instance_wakes_the_request_waiting_on_another() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let server = attempt.tenant.serve_again().await;
    let credential = attempt.tenant.client.credential().to_owned();
    let other = TenantClient::new(server.url(), credential).await;
    let seen = version(&attempt.follow(None, 0).await);
    let started = Instant::now();
    let (status, ended) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        attempt.through(&other).end().await
    });
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(status["state"], "completed");
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the other instance's change woke the request, not the end of its wait"
    );
}

/// The request is sent as soon as the instance serves, so that it would
/// reach the database before an instance that listened in the background.
#[tokio::test]
async fn an_instance_serves_no_request_before_it_listens_for_notifications() {
    let installation = Installation::new().await;
    let tenant = installation.create_tenant(&DatabaseName::main());
    let main = installation.database(&DatabaseName::main());
    let log = StatementLog::start(main).await;
    let server = installation.serve().await;
    let api = Api::new(server.url()).await;
    let forged = format!("pvk_{tenant}_{}", "0".repeat(64));
    let refused = api.send(api.get("/v1/content", &forged)).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    let statements = log
        .statements_once(main, |statements| {
            statements.iter().any(|statement| !listens(statement))
        })
        .await;
    let first = statements.first().expect("a statement is logged");
    assert!(
        listens(first),
        "the instance listened before its first request: {}",
        first.message
    );
}

/// The end is written to the attempt record directly, so that no
/// notification announces it, as when the end is notified while the
/// listening connection is lost.
#[tokio::test]
async fn a_waiting_request_reads_its_state_again_once_the_listening_connection_is_replaced() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let seen = version(&attempt.follow(None, 0).await);
    let started = Instant::now();
    let (status, ()) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        let database = attempt.tenant.database();
        sqlx::query(
            "UPDATE attempts SET state = 'completed', position = NULL, version = version + 1
             WHERE attempt_id = $1",
        )
        .bind(attempt_uuid(&attempt.id))
        .execute(&database)
        .await
        .expect("the attempt is ended");
        end_listening_connection(&database).await;
    });
    assert_eq!(
        (&status["state"], version(&status)),
        (&serde_json::json!("completed"), seen + 1)
    );
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the replaced connection woke the request, not the end of its wait"
    );
}

/// The replaced connection wakes the request while its attempt is
/// unchanged; the request waits on, and the end that follows wakes it.
#[tokio::test]
async fn a_request_woken_with_its_state_unchanged_waits_for_the_next_change() {
    let attempt = CandidateAttempt::start_logging_statements().await;
    let seen = version(&attempt.follow(None, 0).await);
    let started = Instant::now();
    let (status, ()) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        attempt.state_read(2).await;
        end_listening_connection(&attempt.tenant.database()).await;
        attempt.state_read(3).await;
        assert_eq!(attempt.end().await.status, StatusCode::OK);
    });
    assert_eq!(status["state"], "completed");
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the end woke the request, not the end of its wait"
    );
}

/// The commit takes a second, as on a busy disk, in which the client that
/// suspends the attempt goes away.
#[tokio::test]
async fn a_change_whose_client_leaves_as_it_commits_wakes_the_waiting_request() {
    let attempt = CandidateAttempt::start().await;
    let database = attempt.tenant.database();
    sqlx::raw_sql(
        "CREATE FUNCTION commit_slowly() RETURNS trigger LANGUAGE plpgsql
             AS $$ BEGIN PERFORM pg_sleep(1); RETURN NULL; END $$;
         CREATE CONSTRAINT TRIGGER slow AFTER UPDATE ON attempts DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW WHEN (NEW.state = 'suspended') EXECUTE FUNCTION commit_slowly()",
    )
    .execute(&database)
    .await
    .expect("the commit of a suspension is slowed");
    let seen = version(&attempt.follow(None, 0).await);
    let started = Instant::now();
    let (followed, ()) = tokio::join!(attempt.follow(Some(seen), WAIT_SECONDS), async {
        let path = format!("/v1/attempts/{}/suspension", attempt.id);
        let suspension = tokio::spawn(attempt.tenant.client.request(Method::POST, &path).send());
        poll(
            async || -> i64 {
                sqlx::query_scalar(
                    "SELECT count(*) FROM pg_stat_activity
                     WHERE datname = current_database() AND wait_event = 'PgSleep'",
                )
                .fetch_one(&database)
                .await
                .expect("the commits are counted")
            },
            |committing| *committing == 1,
        )
        .await;
        suspension.abort();
        assert!(
            suspension.await.is_err_and(|error| error.is_cancelled()),
            "the client leaves as the suspension commits"
        );
    });
    assert_eq!(followed["state"], "suspended", "{followed}");
    assert!(
        started.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the suspension woke the request, not the end of its wait"
    );
}
