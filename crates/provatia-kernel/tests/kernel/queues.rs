//! The queues of background work: rows whose processing keeps failing hold up
//! none that did not fail, and a worker changes no row that another holds.

use std::sync::atomic::AtomicBool;

use provatia_service_testing::LogCapture;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::support::documents::timed_planets;
use crate::support::{
    CANDIDATE, CandidateAttempt, SCOPES, attempt_uuid, lock_table, poll, server_process,
    waiting_for,
};

/// The attempts of one tenant whose deadlines keep failing.
const FAILING: i32 = 5_000;

/// An attempt that ends `seconds` after it began, whose deadline cannot be
/// processed: no kernel writes an item session of version 0.
async fn spoilt_attempt(seconds: u32) -> CandidateAttempt {
    let limits = format!(r#"<qti-time-limits max-time="{seconds}"/>"#);
    let attempt = CandidateAttempt::start_of_package(&timed_planets(&limits, "")).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    sqlx::query("UPDATE item_sessions SET session = '{\"version\": 0}' WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .execute(&attempt.tenant.database())
        .await
        .expect("the attempt's item sessions are spoilt");
    attempt
}

/// Gives the spoilt attempt `attempt` [`FAILING`] copies whose deadlines
/// passed an hour ago and failed 8 times, and fail again; the API would take
/// minutes to start so many.
async fn queue_failing(database: &PgPool, attempt: Uuid) {
    sqlx::raw_sql(AssertSqlSafe(format!(
        "BEGIN;
         INSERT INTO attempts SELECT copy.* FROM attempts AS copied
         CROSS JOIN generate_series(1, {FAILING}) AS number
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
             'attempt_id', gen_random_uuid(), 'candidate', 'failing-' || number)) AS copy
         WHERE copied.attempt_id = '{attempt}';
         INSERT INTO attempt_plans SELECT copy.* FROM attempt_plans AS copied
         JOIN attempts AS failing ON failing.candidate LIKE 'failing-%'
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
             'attempt_id', failing.attempt_id)) AS copy
         WHERE copied.attempt_id = '{attempt}';
         INSERT INTO item_sessions SELECT copy.* FROM item_sessions AS copied
         JOIN attempts AS failing ON failing.candidate LIKE 'failing-%'
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
             'attempt_id', failing.attempt_id)) AS copy
         WHERE copied.attempt_id = '{attempt}';
         INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at, processing_failures)
         SELECT tenant_id, attempt_id, now() - interval '1 hour', 8 FROM attempts
         WHERE candidate LIKE 'failing-%';
         COMMIT"
    )))
    .execute(database)
    .await
    .expect("the copies are stored");
}

/// kernel/operations#Time limit beside 5,000 that keep failing
/// kernel/operations#Deadline that has failed for minutes
#[tokio::test]
async fn a_time_limit_is_applied_beside_those_of_another_tenant_that_keep_failing() {
    let failing = spoilt_attempt(3_600).await;
    let database = failing.tenant.database();
    let other = failing.tenant.other_tenant(&SCOPES).await;
    let short = timed_planets(r#"<qti-time-limits max-time="3"/>"#, "");
    let (_, delivery) = other.deliver(&short).await;
    let (idle, _) = other.start_attempt(&delivery, CANDIDATE).await;
    let hold = async |until: Option<OffsetDateTime>| {
        sqlx::query("UPDATE attempt_deadlines SET claimed_until = $2 WHERE attempt_id = $1")
            .bind(attempt_uuid(&idle))
            .bind(until)
            .execute(&database)
            .await
            .expect("the deadline is held or released");
    };
    // Held, as by an instance that stopped, until it is due behind the others.
    hold(Some(OffsetDateTime::now_utc() + time::Duration::hours(1))).await;
    let passed = poll(
        async || -> bool {
            sqlx::query_scalar(
                "SELECT due_at <= now() FROM attempt_deadlines WHERE attempt_id = $1",
            )
            .bind(attempt_uuid(&idle))
            .fetch_one(&database)
            .await
            .expect("the deadline is read")
        },
        |passed| *passed,
    )
    .await;
    assert!(passed, "the attempt's maximum time passes");
    queue_failing(&database, attempt_uuid(&failing.id)).await;
    let log = LogCapture::start();
    hold(None).await;

    let state = poll(
        async || -> String {
            sqlx::query_scalar("SELECT state FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&idle))
                .fetch_one(&database)
                .await
                .expect("the attempt is read")
        },
        |state| state == "completed",
    )
    .await;
    // Those that have failed a ninth time, and the seconds the first of them
    // is held back for.
    let (tried, wait) = poll(
        async || -> (i64, Option<f64>) {
            sqlx::query_as(
                "SELECT count(*), extract(epoch FROM min(claimed_until) - now())::float8
                 FROM attempt_deadlines WHERE processing_failures = 9",
            )
            .fetch_one(&database)
            .await
            .expect("the failures are counted")
        },
        |(tried, _)| *tried > 0,
    )
    .await;

    assert_eq!(state, "completed");
    assert!(
        tried < i64::from(FAILING),
        "each of the {FAILING} that fail was tried before it"
    );
    assert!(
        wait.is_some_and(|wait| wait > 200.0 && wait <= 240.0),
        "the ninth failure holds a deadline back 4 minutes, of which {wait:?} s are left"
    );
    let logged = log
        .record(|record| {
            record["queue"] == "attempt_deadlines"
                && record["tenant"] == failing.tenant.client.tenant()
        })
        .await;
    assert_eq!(
        (&logged["level"], &logged["failures"]),
        (&json!("warning"), &json!(9)),
        "{logged}"
    );
    let named = logged["attempt"]
        .as_str()
        .expect("the record names the attempt");
    let read = failing
        .tenant
        .client
        .get(&format!("/v1/attempts/{named}"))
        .await;
    assert_eq!(read.status, StatusCode::OK, "{logged}");
}

/// As when an instance stood still for longer than its claim held, and
/// another claimed the deadline meanwhile.
#[tokio::test]
async fn a_worker_whose_claim_was_lost_changes_nothing_of_the_row() {
    let attempt = spoilt_attempt(3).await;
    let database = attempt.tenant.database();
    let row = attempt_uuid(&attempt.id);
    let mut lock = lock_table(&database, "attempts").await;
    let holder = server_process(&mut lock).await;
    let waiting = waiting_for(&database, holder, &AtomicBool::new(false)).await;
    assert!(waiting.is_some(), "the worker waits for the attempt");
    let claimed: (Option<OffsetDateTime>, i32) = sqlx::query_as(
        "UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'
         WHERE attempt_id = $1 AND claimed_until IS NOT NULL
         RETURNING claimed_until, processing_failures",
    )
    .bind(row)
    .fetch_one(&database)
    .await
    .expect("another instance claims the deadline");
    let log = LogCapture::start();
    lock.commit().await.expect("the attempt is let go");
    let logged = log
        .record(|record| record["queue"] == "attempt_deadlines" && record["attempt"] == attempt.id)
        .await;

    let kept: (Option<OffsetDateTime>, i32) = sqlx::query_as(
        "SELECT claimed_until, processing_failures FROM attempt_deadlines WHERE attempt_id = $1",
    )
    .bind(row)
    .fetch_one(&database)
    .await
    .expect("the deadline is read");
    assert_eq!(kept, claimed);
    assert_eq!(logged["failures"], Value::Null, "{logged}");
}
