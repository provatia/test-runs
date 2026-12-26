//! The deadline worker: an attempt whose time limit elapses while its
//! candidate is idle is ended by the kernel, in a transaction of its
//! tenant.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_kernel::id::TenantId;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use provatia_service_testing::{
    FreezingProxy, LoggedStatement, database_now, pass_time, wait_for_locks,
};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::support::documents::{
    ITEM_TYPE, TEST_TYPE, item, item_ref, package, test, timed_planets,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, POLL_DEADLINE, SCOPES, Tenant, TenantClient,
    WAIT_SECONDS, assert_acting_for, attempt_uuid, eu2, poll, poll_within, server_process,
    time_left, waiting_for,
};

/// The maximum time of a test that a test here lets elapse by
/// [`CandidateAttempt::pass`].
const LIMIT: Duration = Duration::from_mins(10);

/// The planets package, its test allowing 3 seconds.
fn short_test() -> Vec<(String, Vec<u8>)> {
    timed_planets(r#"<qti-time-limits max-time="3"/>"#, "")
}

/// The planets package, its test allowing [`LIMIT`].
fn limited_test() -> Vec<(String, Vec<u8>)> {
    timed_planets(r#"<qti-time-limits max-time="600"/>"#, "")
}

/// The state the database `database` stores for the attempt `attempt`,
/// read until it is `completed` or `limit` passes. A request would apply an
/// elapsed time limit itself, so only the stored state shows that the
/// kernel applied it while nobody asked.
async fn stored_once_completed(database: &PgPool, attempt: &str, limit: Duration) -> String {
    poll_within(
        limit,
        async || {
            sqlx::query_scalar::<_, String>("SELECT state FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(attempt))
                .fetch_one(database)
                .await
                .expect("the attempt is read")
        },
        |state| state == "completed",
    )
    .await
}

/// The attempt's state, as its candidate reads it, once the kernel has
/// completed it.
async fn completed(attempt: &CandidateAttempt) -> Value {
    let database = attempt.tenant.database();
    let stored = stored_once_completed(&database, &attempt.id, POLL_DEADLINE).await;
    assert_eq!(stored, "completed", "the kernel completes it");
    attempt.follow(None, 0).await
}

/// kernel/candidate-session#Candidate who never returns
/// kernel/events#Completion by time limit
/// kernel/attempts#Reconstructing an attempt
#[tokio::test]
async fn an_attempt_whose_test_time_elapses_is_completed_without_the_candidate() {
    let scopes: Vec<&str> = SCOPES.into_iter().chain(["events:read"]).collect();
    let tenant = Tenant::with_clock_off(&scopes, "0 s").await;
    let attempt = CandidateAttempt::start_of(tenant, &limited_test()).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    attempt.pass(LIMIT).await;
    let state = completed(&attempt).await;
    assert_eq!(state["remaining_times"], json!([]));
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK);
    let result = result.json();
    assert_eq!(
        result["test_outcomes"]["SCORE"],
        json!({ "base": { "float": 1.0 } })
    );
    let spent = result["items"][0]["duration"].as_f64();
    assert!(
        spent.is_some_and(|spent| (590.0..=600.0).contains(&spent)),
        "{spent:?} s at the first item, of the test's 600"
    );
    let events = attempt
        .tenant
        .client
        .events("attempt.completed,result.created", |events| {
            events.len() == 2
        })
        .await;
    let actors: Vec<(&Value, &Value)> = events
        .iter()
        .map(|event| (&event["type"], &event["actor"]))
        .collect();
    assert_eq!(
        actors,
        [
            (&json!("attempt.completed"), &json!({ "kind": "kernel" })),
            (&json!("result.created"), &json!({ "kind": "kernel" })),
        ]
    );
    let trail = attempt.trail(50).await;
    let last: Vec<(&Value, &Value, Option<&Value>)> = trail[trail.len() - 2..]
        .iter()
        .map(|entry| (&entry["kind"], &entry["actor"], entry.get("unit")))
        .collect();
    assert_eq!(
        last,
        [
            (
                &json!("time_limit_elapsed"),
                &json!({ "kind": "kernel" }),
                Some(&json!("planets"))
            ),
            (
                &json!("attempt_completed"),
                &json!({ "kind": "kernel" }),
                None
            ),
        ],
        "the trail ends with the test's time elapsing and the completion, both the kernel's"
    );
}

/// kernel/attempts#Time limits applied late
#[tokio::test]
async fn the_trail_dates_each_time_limit_at_its_end_however_late_the_kernel_applies_it() {
    let attempt = CandidateAttempt::start_with_own_clock(&timed_planets(
        r#"<qti-time-limits max-time="600"/>"#,
        r#"<qti-time-limits max-time="60"/>"#,
    ))
    .await;
    attempt.pass(LIMIT + Duration::from_mins(5)).await;
    completed(&attempt).await;
    let started = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await
        .json()["created_at"]
        .clone();
    let time = |value: &Value| {
        OffsetDateTime::parse(value.as_str().expect("a time"), &Rfc3339).expect("the time parses")
    };
    let trail = attempt.trail(50).await;
    let ends: Vec<(&Value, Option<&Value>, f64)> = trail
        .iter()
        .map(|entry| {
            let since = time(&entry["occurred_at"]) - time(&started);
            (
                &entry["kind"],
                entry.get("unit"),
                since.as_seconds_f64().round(),
            )
        })
        .collect();
    assert_eq!(
        ends,
        [
            (&json!("time_limit_elapsed"), Some(&json!("S1")), 60.0),
            (&json!("time_limit_elapsed"), Some(&json!("planets")), 600.0),
            (&json!("attempt_completed"), None, 600.0),
        ]
    );
}

/// kernel/candidate-session#Part opened and closed unnoticed
#[tokio::test]
async fn a_part_that_opened_and_closed_unnoticed_ends_the_attempt_by_its_time() {
    let two_parts = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I3""#,
        r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I3""#,
    );
    let at = |hours: i64| {
        (OffsetDateTime::now_utc() + time::Duration::hours(hours))
            .format(&Rfc3339)
            .expect("the time formats")
    };
    let schedule = json!([
        { "test_part": "P1", "opens_at": at(-1), "closes_at": at(1) },
        { "test_part": "P2", "opens_at": at(2), "closes_at": at(3) },
    ]);
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (_, delivery) = tenant
        .client
        .deliver_with(&two_parts, &json!({ "part_schedule": schedule }))
        .await;
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    let left = attempt.move_from("I1", "end_test_part").await.json();
    assert_eq!(left["awaiting_test_part"]["identifier"], json!("P2"));
    attempt.pass(Duration::from_hours(4)).await;
    let state = completed(&attempt).await;
    assert_eq!(state["position_change"], json!("time_limit_elapsed"));
}

/// kernel/candidate-session#Time while disconnected
#[tokio::test]
async fn the_time_left_falls_while_the_candidate_sends_nothing() {
    let attempt = CandidateAttempt::start_with_own_clock(&timed_planets(
        r#"<qti-time-limits max-time="1200"/>"#,
        "",
    ))
    .await;
    let database = attempt.tenant.database();
    // Taken before the view is asked for, so that the time the kernel
    // counts between the view and the state falls within it.
    let viewed = database_now(&database).await;
    let view = attempt.item().await.json();
    let before = time_left(&view, "planets").expect("the view reports the test's time left");
    attempt.pass(Duration::from_mins(1)).await;
    let later = attempt.follow(None, 0).await;
    let passed = (database_now(&database).await - viewed).as_seconds_f64();
    let after = time_left(&later, "planets").expect("the state reports the test's time left");
    assert!(
        (60.0..=passed).contains(&(before - after)),
        "{before} s left, then {after} s after {passed} s"
    );
}

/// kernel/candidate-session#Section ended by time
#[tokio::test]
async fn a_waiting_request_returns_the_position_a_section_ended_by_time_leads_to() {
    let files = provatia_service_testing::content::edited(
        "test.xml",
        r#"navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>"#,
        r#"navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-time-limits max-time="3"/>
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
    </qti-assessment-section>
    <qti-assessment-section identifier="S2" title="Moons" visible="true">"#,
    );
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let view = attempt.item().await.json();
    assert_eq!(
        (
            &view["position"],
            &view["position_change"],
            &view["version"]
        ),
        (&json!("I1"), &json!("started"), &json!(0))
    );
    let waited = Instant::now();
    let state = attempt.follow(Some(0), WAIT_SECONDS).await;
    assert!(
        waited.elapsed().as_secs() < WAIT_SECONDS,
        "the end of the section ends the wait"
    );
    assert_eq!(
        (
            &state["position"],
            &state["position_change"],
            &state["version"]
        ),
        (&json!("I2"), &json!("time_limit_elapsed"), &json!(1))
    );
}

/// kernel/candidate-session#Section ended where the candidate stays
#[tokio::test]
async fn a_waiting_request_returns_when_a_section_ends_around_the_candidate() {
    let files = timed_planets("", r#"<qti-time-limits max-time="3"/>"#);
    let attempt = CandidateAttempt::start_of_package(&files).await;
    assert_eq!(attempt.view().await["version"], json!(0));
    let waited = Instant::now();
    let state = attempt.follow(Some(0), WAIT_SECONDS).await;
    assert!(
        waited.elapsed().as_secs() < WAIT_SECONDS,
        "the end of the section ends the wait"
    );
    assert_eq!(
        (
            &state["position"],
            &state["position_change"],
            &state["version"]
        ),
        (&json!("I1"), &json!("started"), &json!(1))
    );
    assert_eq!(attempt.view().await["item_state"], "closed");
}

/// kernel/operations#Deadline on the second database
#[tokio::test]
async fn an_idle_attempt_on_each_of_two_databases_is_completed_when_its_time_elapses() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let server = installation.serve().await;
    let mut attempts = Vec::new();
    for database in [DatabaseName::main(), eu2] {
        let tenant = installation.create_tenant(&database);
        let credential = installation.issue_credential(&tenant, &SCOPES);
        let client = TenantClient::new(server.url(), credential).await;
        let (_, delivery) = client.deliver(&short_test()).await;
        let (attempt, _) = client.start_attempt(&delivery, CANDIDATE).await;
        attempts.push((database, attempt));
    }
    for (database, attempt) in &attempts {
        let stored =
            stored_once_completed(&installation.pool(database), attempt, POLL_DEADLINE).await;
        assert_eq!(stored, "completed", "database {database}");
    }
}

/// Each claim of the worker takes one deadline, however many have passed,
/// so that idle attempts whose deadlines all pass before the worker looks
/// are each completed within the poll's deadline, well within a claim's
/// lease. The statistics of the queue, gathered while it held one row, lead
/// PostgreSQL to join the queue with the row its claim selects by
/// selecting that row again for each row of the queue.
#[tokio::test]
async fn idle_attempts_whose_deadlines_pass_together_are_each_completed() {
    let tenant = Tenant::with_clock_off(&SCOPES, "0 s").await;
    let database = tenant.database();
    let (_, delivery) = tenant.client.deliver(&limited_test()).await;
    let mut attempts = Vec::new();
    for candidate in [
        "candidate-a1",
        "candidate-a2",
        "candidate-a3",
        "candidate-a4",
    ] {
        attempts.push(tenant.client.start_attempt(&delivery, candidate).await.0);
        if attempts.len() == 1 {
            sqlx::query("ANALYZE attempt_deadlines")
                .execute(&database)
                .await
                .expect("the queue's statistics are gathered");
        }
    }
    pass_time(&database, LIMIT).await;
    for attempt in &attempts {
        let stored = stored_once_completed(&database, attempt, POLL_DEADLINE).await;
        assert_eq!(stored, "completed", "attempt {attempt}");
    }
}

/// kernel/deliveries#Open attempt at close
#[tokio::test]
async fn an_attempt_open_when_its_delivery_closes_is_completed_when_its_time_elapses() {
    let attempt = CandidateAttempt::start_with_own_clock(&limited_test()).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let closed = attempt
        .tenant
        .client
        .close_delivery(&attempt.delivery, None)
        .await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    attempt.pass(LIMIT).await;
    completed(&attempt).await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK);
}

/// The worker claims the deadlines of two tenants of one database through
/// a function that returns only identifiers, and processes each attempt in
/// a transaction of its own tenant: no statement of a session names an
/// attempt of a tenant other than the one its transaction acts for.
#[tokio::test]
async fn the_deadline_worker_reads_each_attempt_as_its_tenant_only() {
    let first = CandidateAttempt::start_logging_statements_of(&short_test()).await;
    let other = first.tenant.other_tenant(&SCOPES).await;
    let (_, delivery) = other.deliver(&short_test()).await;
    let (second, _) = other.start_attempt(&delivery, CANDIDATE).await;
    let tenant_uuid = |tenant: &str| {
        tenant
            .parse::<TenantId>()
            .expect("a tenant identifier")
            .uuid()
            .to_string()
    };
    let tenants: BTreeMap<String, String> = [
        (
            attempt_uuid(&first.id).to_string(),
            tenant_uuid(first.tenant.client.tenant()),
        ),
        (
            attempt_uuid(&second).to_string(),
            tenant_uuid(other.tenant()),
        ),
    ]
    .into();
    // Counted as in `stored_once_completed`, but naming neither attempt,
    // since every statement that names one is checked below.
    let completions = poll(
        async || -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM attempts WHERE state = 'completed'")
                .fetch_one(&first.tenant.database())
                .await
                .expect("the attempts are counted")
        },
        |completions| *completions == 2,
    )
    .await;
    assert_eq!(completions, 2, "the kernel completes both");

    // The worker's processing of each attempt begins by locking it, and
    // both locks are logged once both completions are.
    let locks = |statements: &[LoggedStatement]| {
        statements
            .iter()
            .filter(|statement| {
                statement
                    .message
                    .contains("FROM retrievable_attempts attempt")
                    && statement.message.contains("FOR UPDATE OF attempt")
            })
            .count()
    };
    let statements = first
        .tenant
        .statements_once(|statements| {
            statements.iter().any(|statement| {
                statement
                    .message
                    .contains("provatia_claim_attempt_deadlines")
            }) && locks(statements) >= 2
        })
        .await;
    assert_acting_for(&statements, &tenants);
}

/// kernel/operations#Deadline whose processing keeps failing
#[tokio::test]
async fn a_deadline_whose_processing_keeps_failing_is_held_back_for_a_doubling_wait() {
    let attempt = CandidateAttempt::start_of_package(&short_test()).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let database = attempt.tenant.database();
    // No kernel writes an item session of version 0: only a broken database holds one.
    sqlx::query("UPDATE item_sessions SET session = '{\"version\": 0}' WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .execute(&database)
        .await
        .expect("the attempt's item sessions are spoilt");
    // The failures in a row, and the seconds until the row is claimed again
    // while a claim holds it.
    let held_back = async || -> (i32, Option<f64>) {
        sqlx::query_as(
            "SELECT processing_failures, extract(epoch FROM claimed_until - now())::float8
             FROM attempt_deadlines WHERE attempt_id = $1",
        )
        .bind(attempt_uuid(&attempt.id))
        .fetch_one(&database)
        .await
        .expect("the deadline is read")
    };
    // Due after 3 s, it fails then, and again 1 s and 2 s later.
    let third_failure = Duration::from_secs(3 + 1 + 2);
    let (failures, wait) =
        poll_within(third_failure + POLL_DEADLINE, held_back, |(failures, _)| {
            *failures >= 3
        })
        .await;
    assert_eq!(failures, 3, "the failures in a row are counted");
    assert!(
        wait.is_some_and(|wait| wait > 3.0 && wait <= 4.0),
        "the third failure holds the deadline back 4 s, of which {wait:?} s are left"
    );
}

/// The deadline stored for `attempt`, if it has one.
async fn stored_deadline(attempt: &CandidateAttempt) -> Option<OffsetDateTime> {
    sqlx::query_scalar("SELECT due_at FROM attempt_deadlines WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .fetch_optional(&attempt.tenant.database())
        .await
        .expect("the deadline is read")
}

/// A delivery's end writes a deadline for an attempt it finds open, which a
/// completion not yet committed then completes.
///
/// kernel/candidate-session#Limit beside an attempt completed at its delivery's end
#[tokio::test]
async fn a_deadline_left_for_a_completed_attempt_holds_up_no_other() {
    let completed = CandidateAttempt::start_with_own_clock(&limited_test()).await;
    assert_eq!(completed.end().await.status, StatusCode::OK);
    // Only that race leaves the deadline, and a test cannot time it.
    sqlx::query(
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
         SELECT tenant_id, attempt_id, now() FROM attempts WHERE attempt_id = $1",
    )
    .bind(attempt_uuid(&completed.id))
    .execute(&completed.tenant.database())
    .await
    .expect("the deadline is left");
    let idle = completed.start_for("candidate-5c1d").await;
    idle.pass(LIMIT).await;
    let state = stored_once_completed(&idle.tenant.database(), &idle.id, POLL_DEADLINE).await;
    assert_eq!(state, "completed", "the other attempt's time elapses");
    assert_eq!(stored_deadline(&completed).await, None);
}

/// The candidate's move out of a timed section waits behind the one into
/// it, as of two tabs.
#[tokio::test]
async fn a_change_that_waits_for_another_leaves_the_deadline_of_what_both_made() {
    let members = format!(
        r#"{}<qti-assessment-section identifier="S2" title="Timed" visible="true">
        <qti-time-limits max-time="600"/>{}</qti-assessment-section>"#,
        item_ref("I1", "items/one.xml"),
        item_ref("I2", "items/two.xml"),
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("timed", &members)),
        (
            ITEM_TYPE,
            "items/one.xml".to_owned(),
            item("one", "One", None),
        ),
        (
            ITEM_TYPE,
            "items/two.xml".to_owned(),
            item("two", "Two", None),
        ),
    ]))
    .await;
    attempt.view().await;
    let database = attempt.tenant.database();
    let mut holder = database.begin().await.expect("the transaction opens");
    sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(&attempt.id))
        .execute(&mut *holder)
        .await
        .expect("the record is locked");
    let (into, out, ()) = tokio::join!(
        attempt.move_to("I1", "I2"),
        async {
            wait_for_locks(&database, 1).await;
            attempt.move_to("I2", "I1").await
        },
        async {
            wait_for_locks(&database, 2).await;
            holder.rollback().await.expect("the record is released");
        }
    );
    assert_eq!(into.status, StatusCode::OK, "{}", into.text());
    assert_eq!(out.status, StatusCode::OK, "{}", out.text());
    assert_eq!(out.json()["position"], "I1");
    assert_eq!(stored_deadline(&attempt).await, None, "{}", out.text());
}

/// The deadline is claimed for an hour, as by a worker that got no further,
/// so that only the request itself can apply the limit.
///
/// kernel/candidate-session#Waiting request at a limit no worker applies
#[tokio::test]
async fn a_waiting_request_learns_of_a_limit_that_no_worker_applies() {
    let tenant = Tenant::new(&SCOPES).await;
    let (_, delivery) = tenant.client.deliver(&short_test()).await;
    // Read before the limit begins, so that no more is allowed than it says.
    let started = Instant::now();
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    let held =
        sqlx::query("UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'")
            .execute(&attempt.tenant.database())
            .await
            .expect("the deadline is claimed");
    assert_eq!(held.rows_affected(), 1);
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let state = attempt.follow(Some(seen), WAIT_SECONDS).await;
    let waited = started.elapsed();
    assert_eq!(state["state"], "completed", "{state}");
    assert!(
        waited < Duration::from_secs(3 + 10),
        "the request returned {waited:?} after a limit of 3 s began"
    );
}

/// The connection on which the worker applies a deadline is lost without
/// being closed, as when another server takes the place of one whose host
/// failed: the answer the worker waits for never comes.
///
/// kernel/operations#Deadline after the database server was replaced
#[tokio::test]
async fn a_deadline_is_applied_though_the_workers_connection_was_lost_unclosed() {
    let installation = Installation::new().await;
    let direct = installation.database(&DatabaseName::main()).url();
    let (proxy, url) = FreezingProxy::before(direct).await;
    let kernel = installation
        .serve_with(&[(configuration::DATABASE_URL, &url)])
        .await;
    let client = TenantClient::new(kernel.url(), installation.credential(&SCOPES)).await;
    let (_, delivery) = client.deliver(&short_test()).await;
    let (attempt, _) = client.start_attempt(&delivery, CANDIDATE).await;
    let database = installation.pool(&DatabaseName::main());
    let mut holder = database.begin().await.expect("the transaction opens");
    sqlx::query("SELECT FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(&attempt))
        .execute(&mut *holder)
        .await
        .expect("the attempt is locked");
    let process = server_process(&mut holder).await;
    let working = waiting_for(&database, process, &AtomicBool::new(false)).await;
    assert!(working.is_some(), "the worker waits for the attempt");
    proxy.freeze();
    holder.rollback().await.expect("the attempt is released");
    proxy.thaw();
    // The minute the spec gives, from the moment another server answers.
    let state = stored_once_completed(&database, &attempt, Duration::from_mins(1)).await;
    assert_eq!(
        state, "completed",
        "the attempt's time elapses within a minute"
    );
}
