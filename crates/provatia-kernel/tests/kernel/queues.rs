//! The queues of background work: rows whose processing keeps failing hold up
//! none that did not fail.

use reqwest::StatusCode;
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::support::documents::timed_planets;
use crate::support::{CANDIDATE, CandidateAttempt, SCOPES, attempt_uuid, poll};

/// The attempts of one tenant whose deadlines keep failing.
const FAILING: i32 = 5_000;

/// Gives `attempt`, whose candidate was presented an item, [`FAILING`] copies
/// whose deadlines passed an hour ago and failed 8 times, and fail again: no
/// kernel writes an item session of version 0, and the API would take
/// minutes to start so many.
async fn queue_failing(database: &PgPool, attempt: &str) {
    let mut transaction = database.begin().await.expect("a transaction begins");
    for statement in [
        "UPDATE item_sessions SET session = '{\"version\": 0}' WHERE attempt_id = $1 AND $2 > 0",
        "INSERT INTO attempts SELECT copy.* FROM attempts AS copied
         CROSS JOIN generate_series(1, $2) AS number CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('attempt_id', gen_random_uuid(), 'candidate', 'failing-' || number)) AS copy
         WHERE copied.attempt_id = $1",
        "INSERT INTO attempt_plans SELECT copy.* FROM attempt_plans AS copied
         CROSS JOIN attempts AS failing CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('attempt_id', failing.attempt_id)) AS copy
         WHERE copied.attempt_id = $1 AND failing.candidate LIKE 'failing-%' AND $2 > 0",
        "INSERT INTO item_sessions SELECT copy.* FROM item_sessions AS copied
         CROSS JOIN attempts AS failing CROSS JOIN LATERAL jsonb_populate_record(copied,
             jsonb_build_object('attempt_id', failing.attempt_id)) AS copy
         WHERE copied.attempt_id = $1 AND failing.candidate LIKE 'failing-%' AND $2 > 0",
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at, processing_failures)
         SELECT tenant_id, attempt_id, now() - interval '1 hour', 8 FROM attempts
         WHERE candidate LIKE 'failing-%' AND $1::uuid IS NOT NULL AND $2 > 0",
    ] {
        sqlx::query(statement)
            .bind(attempt_uuid(attempt))
            .bind(FAILING)
            .execute(&mut *transaction)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    transaction.commit().await.expect("the copies are stored");
}

/// kernel/operations#Time limit beside 5,000 that keep failing
/// kernel/operations#Deadline that has failed for minutes
#[tokio::test]
async fn a_time_limit_is_applied_beside_those_of_another_tenant_that_keep_failing() {
    let long = timed_planets(r#"<qti-time-limits max-time="3600"/>"#, "");
    let failing = CandidateAttempt::start_of_package(&long).await;
    assert_eq!(failing.item().await.status, StatusCode::OK);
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
    queue_failing(&database, &failing.id).await;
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
}
