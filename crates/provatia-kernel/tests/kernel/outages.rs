//! The time in which no instance of the kernel served.
//!
//! A clock that moves at once, with no instance noting that it serves
//! meanwhile, is to the kernel what an outage of that length is.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use futures_util::future::try_join_all;
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use provatia_kernel::configuration;
use provatia_service_testing::{FreezingProxy, http_client, pass_time as pass_unserved};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::runtime::Runtime;

use crate::attempt_sequences::runner;
use crate::breaks::pnp_document;
use crate::delivery_ends::written;
use crate::support::documents::timed_planets;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Installation, KernelProcess, Tenant, TenantClient, attempt_uuid,
    choice, intervene, kernel_time, pass_time, poll, poll_within, seconds_left, server_process,
    time_left, waiting_for,
};

/// By how many seconds the time left may differ from what a scenario says: an
/// outage begins up to 5 seconds before the last instance stopped, and a
/// candidate's requests take some of their time.
const SLACK: f64 = 15.0;

const MINUTE: Duration = Duration::from_mins(1);

/// From when to when no instance served.
type Outage = (OffsetDateTime, OffsetDateTime);

/// The planets package, its test allowing `test` seconds and its section
/// `section`.
fn limited(test: u32, section: u32) -> Vec<(String, Vec<u8>)> {
    let limits = |seconds| format!(r#"<qti-time-limits max-time="{seconds}"/>"#);
    timed_planets(&limits(test), &limits(section))
}

/// The planets package with its last item in a second test part, `P2`, which
/// allows 30 minutes.
fn two_parts() -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I3""#,
        r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual"><qti-time-limits max-time="1800"/><qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I3""#,
    )
}

/// An attempt at the first item of [`limited`], of a kernel whose clock the
/// test moves, and the database with that clock.
async fn timed_attempt(test: u32, section: u32) -> (CandidateAttempt, PgPool) {
    let attempt = CandidateAttempt::start_with_own_clock(&limited(test, section)).await;
    attempt.view().await;
    let database = attempt.tenant.database();
    (attempt, database)
}

/// The outages recorded in `database`, in order.
async fn outages(database: &PgPool) -> Vec<Outage> {
    sqlx::query_as("SELECT began_at, ended_at FROM outages ORDER BY ended_at")
        .fetch_all(database)
        .await
        .expect("the outages are read")
}

/// The outage recorded in `database` beside the `before` that were.
async fn recorded_after(before: usize, database: &PgPool) -> Outage {
    let recorded = poll(
        async || outages(database).await,
        |outages| outages.len() > before,
    )
    .await;
    assert_eq!(recorded.len(), before + 1, "one more outage is recorded");
    recorded[before]
}

/// Lets `by` pass while no instance serves `database`, and returns the outage
/// once it is recorded.
pub(crate) async fn outage(database: &PgPool, by: Duration) -> Outage {
    let before = outages(database).await.len();
    pass_unserved(database, by).await;
    recorded_after(before, database).await
}

/// The one warning of an outage in the log of `kernel`, which it stops.
async fn logged(kernel: &mut KernelProcess) -> Value {
    let lines = kernel.stop().await;
    let mut warnings = lines
        .iter()
        .map(|line| serde_json::from_str::<Value>(line).expect("a log record is JSON"))
        .filter(|record| record["level"] == "warning" && record.get("began_at").is_some());
    let warning = warnings.next().expect("the log tells of the outage");
    assert_eq!(warnings.next(), None, "it tells of it once");
    warning
}

/// Returns once an instance has noted again that it serves `database`.
async fn next_note(database: &PgPool) {
    let read = async || {
        sqlx::query_scalar::<_, OffsetDateTime>("SELECT serves_until FROM serving")
            .fetch_one(database)
            .await
            .expect("an instance has noted that it serves")
    };
    let last = read().await;
    let next = poll(read, |until| *until > last).await;
    assert!(next > last, "an instance notes that it serves");
}

/// Keeps every instance from noting that it serves `database` until the
/// transaction returned ends.
async fn hold_notes(database: &PgPool) -> Transaction<'static, Postgres> {
    let mut holding = database.begin().await.expect("a transaction begins");
    sqlx::query("SELECT FROM serving FOR UPDATE")
        .execute(&mut *holding)
        .await
        .expect("the note is locked");
    holding
}

/// The time `value` gives.
fn time_of(value: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(value.as_str().expect("a time"), &Rfc3339).expect("the time parses")
}

/// The one attempt of `delivery`, as the list of its attempts tells it.
async fn listed(client: &TenantClient, delivery: &str) -> Value {
    let listed = client
        .get(&format!("/v1/deliveries/{delivery}/attempts"))
        .await;
    listed.json()["data"][0].clone()
}

/// What the trail of `attempt` says of the time that ran and stood still:
/// the kind of each suspension and resumption, with its actor and its reason if
/// it has one, and of each elapsed limit, with its unit, and when it was.
async fn interruptions(client: &TenantClient, attempt: &str) -> Vec<(String, OffsetDateTime)> {
    let trail = client
        .get(&format!("/v1/attempts/{attempt}/trail?limit=100"))
        .await
        .json();
    trail["data"]
        .as_array()
        .expect("the trail is a list")
        .iter()
        .filter_map(|entry| {
            let kind = entry["kind"].as_str().expect("a kind");
            let told = match (kind, entry["reason"].as_str()) {
                ("time_limit_elapsed", _) => format!("{kind} of {}", entry["unit"]),
                ("suspended" | "resumed", None) => format!("{kind} by {}", entry["actor"]["kind"]),
                ("suspended" | "resumed", Some(reason)) => {
                    format!("{kind} by {} for {reason}", entry["actor"]["kind"])
                }
                _ => return None,
            };
            Some((told.replace('"', ""), time_of(&entry["occurred_at"])))
        })
        .collect()
}

/// Fails unless `trail`, as [`interruptions`] returns it, says that the
/// attempt stood still through each of `outages` once, from no earlier than
/// it began until it ended, and tells of no other.
#[track_caller]
fn assert_stood_still(trail: &[(String, OffsetDateTime)], outages: &[Outage]) {
    let told: Vec<_> = trail
        .iter()
        .filter(|(what, _)| what.ends_with(" for outage"))
        .collect();
    assert_eq!(told.len(), 2 * outages.len(), "{trail:?}");
    for (pair, (began_at, ended_at)) in told.chunks(2).zip(outages) {
        let [(suspended, from), (resumed, until)] = pair else {
            panic!("a suspension and a resumption")
        };
        assert_eq!(
            (suspended.as_str(), resumed.as_str()),
            (
                "suspended by kernel for outage",
                "resumed by kernel for outage"
            )
        );
        assert!(from >= began_at && from <= ended_at, "{trail:?}");
        assert_eq!(until, ended_at);
    }
}

/// Fails unless `seconds` are left in `unit` by `state`, but for [`SLACK`].
#[track_caller]
pub(crate) fn assert_left(state: &Value, unit: &str, seconds: f64) {
    let left = seconds_left(state, unit);
    assert!(
        (left - seconds).abs() <= SLACK,
        "{unit}: {left} s left, not {seconds}"
    );
}

/// kernel/outages#First answer after an outage
#[tokio::test]
async fn the_first_answer_after_an_outage_reports_the_time_that_was_left() {
    let (attempt, database) = timed_attempt(1_200, 300).await;
    let client = &attempt.tenant.client;

    let outage = outage(&database, 10 * MINUTE).await;

    // A list changes nothing, and tells the same.
    let listed = listed(client, &attempt.delivery).await;
    let followed = attempt.follow(None, 0).await;
    for state in [listed, followed] {
        assert_eq!(state["state"], "in_progress", "{state}");
        assert_left(&state, "planets", 1_200.0);
        assert_left(&state, "S1", 300.0);
    }
    assert_stood_still(&interruptions(client, &attempt.id).await, &[outage]);
}

/// kernel/outages#Answer given during an outage
#[tokio::test]
async fn an_answer_given_during_an_outage_within_the_time_left_is_recorded_after_it() {
    let (attempt, database) = timed_attempt(30, 30).await;

    outage(&database, 2 * MINUTE).await;

    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(saved.json()["responses"], choice("ChoiceB"));
    assert_left(&saved.json(), "planets", 30.0);
}

/// kernel/outages#Request to an instance that stood still
#[tokio::test]
async fn a_save_before_the_first_note_is_refused_and_recorded_after_it() {
    let (attempt, database) = timed_attempt(600, 600).await;
    let client = &attempt.tenant.client;
    attempt.pass(Duration::from_secs(580)).await;
    let holding = hold_notes(&database).await;
    pass_unserved(&database, Duration::from_secs(40)).await;

    let refused = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable")
        ),
        "{}",
        refused.text()
    );
    // Nor does a worker end the attempt, whose time was up 20 seconds ago.
    let state = poll_within(
        Duration::from_secs(3),
        async || -> String {
            sqlx::query_scalar("SELECT state FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&attempt.id))
                .fetch_one(&database)
                .await
                .expect("the attempt is read")
        },
        |state| state != "in_progress",
    )
    .await;
    assert_eq!(state, "in_progress");

    holding.rollback().await.expect("the instance notes again");
    let outage = recorded_after(0, &database).await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_left(&saved.json(), "planets", 20.0);
    let trail = interruptions(client, &attempt.id).await;
    assert_stood_still(&trail, &[outage]);
}

/// The small notes of an instance find room where a candidate's answer finds
/// none.
///
/// kernel/outages#Full disk of the database
#[tokio::test]
async fn a_database_without_room_is_an_outage_through_which_the_time_stands_still() {
    let (attempt, database) = timed_attempt(1_200, 300).await;
    let client = &attempt.tenant.client;
    let tested = attempt.tenant.installation().database();
    let state = format!("/v1/attempts/{}/state", attempt.id);

    tested.leave_room(false).await;

    let refused = poll(
        async || attempt.get(&state, &attempt.token).await,
        |answer| answer.status == StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    assert_eq!(
        refused.code(),
        json!("temporarily_unavailable"),
        "{}",
        refused.text()
    );
    let ready = poll(
        async || {
            let ready = http_client().get(client.api.address("/health/ready"));
            ready.send().await.expect("the kernel answers").status()
        },
        |status| *status == StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    assert_eq!(ready, StatusCode::SERVICE_UNAVAILABLE);
    pass_unserved(&database, 10 * MINUTE).await;
    assert_eq!(outages(&database).await, []);

    tested.leave_room(true).await;

    let outage = recorded_after(0, &database).await;
    let state = attempt.follow(None, 0).await;
    assert_left(&state, "planets", 1_200.0);
    assert_left(&state, "S1", 300.0);
    assert_stood_still(&interruptions(client, &attempt.id).await, &[outage]);
}

/// kernel/outages#Time that was up before the outage
#[tokio::test]
async fn a_section_whose_time_was_up_before_an_outage_ended_at_that_moment() {
    let (attempt, database) = timed_attempt(1_200, 60).await;
    let client = &attempt.tenant.client;
    let started = time_of(&listed(client, &attempt.delivery).await["created_at"]);
    // No worker applies the limit.
    sqlx::query("UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'")
        .execute(&database)
        .await
        .expect("the deadline is held");
    attempt.pass(MINUTE).await;
    // The outage begins with the last note.
    next_note(&database).await;

    let outage = outage(&database, 10 * MINUTE).await;

    let state = attempt.follow(None, 0).await;
    assert_eq!(state["state"], "in_progress", "{state}");
    assert_left(&state, "planets", 1_140.0);
    let trail = interruptions(client, &attempt.id).await;
    let (what, when) = &trail[0];
    assert_eq!(what, "time_limit_elapsed of S1");
    assert_eq!((*when - started).as_seconds_f64().round(), 60.0);
    assert_stood_still(&trail[1..], &[outage]);
}

/// kernel/outages#Two outages without a request between them
#[tokio::test]
async fn an_attempt_that_nobody_read_stands_still_through_each_of_two_outages() {
    let (attempt, database) = timed_attempt(1_200, 1_200).await;

    let first = outage(&database, 2 * MINUTE).await;
    attempt.pass(MINUTE).await;
    let second = outage(&database, 3 * MINUTE).await;

    assert_left(&attempt.follow(None, 0).await, "planets", 1_140.0);
    let trail = interruptions(&attempt.tenant.client, &attempt.id).await;
    assert_stood_still(&trail, &[first, second]);
}

/// kernel/outages#Suspension longer than the outage
#[tokio::test]
async fn an_outage_within_a_suspension_gives_no_time() {
    let (attempt, database) = timed_attempt(1_200, 1_200).await;
    let client = &attempt.tenant.client;
    attempt.pass(MINUTE).await;
    let suspended = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());

    outage(&database, 10 * MINUTE).await;

    let resumed = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    assert_left(&attempt.follow(None, 0).await, "planets", 1_140.0);
    assert_stood_still(&interruptions(client, &attempt.id).await, &[]);
}

/// kernel/outages#Suspension that ended in the last seconds served
#[tokio::test]
async fn the_time_of_a_suspension_that_an_outage_overlaps_is_given_once() {
    let (attempt, database) = timed_attempt(1_200, 1_200).await;
    let client = &attempt.tenant.client;
    // The outage begins with the last note, before the suspension.
    let holding = hold_notes(&database).await;
    for intervention in ["suspension", "resumption"] {
        let answered = intervene(client, &attempt.id, intervention, None).await;
        assert_eq!(answered.status, StatusCode::OK, "{}", answered.text());
    }
    pass_unserved(&database, 10 * MINUTE).await;
    holding.rollback().await.expect("the instance notes again");
    let outage = recorded_after(0, &database).await;

    assert_left(&attempt.follow(None, 0).await, "planets", 1_200.0);
    let trail = interruptions(client, &attempt.id).await;
    let (_, resumed_at) = trail[1];
    assert!(outage.0 < resumed_at, "the outage overlaps the suspension");
    assert_stood_still(&trail, &[(resumed_at, outage.1)]);
    assert_eq!(trail[2].1, resumed_at);
}

/// kernel/outages#Backup restored
#[tokio::test]
async fn the_time_from_a_backup_to_its_restoration_is_an_outage() {
    let (attempt, _) = timed_attempt(1_200, 1_200).await;
    let restored = attempt.tenant.installation().restored().await;
    let database = restored.pool();
    // A dump leaves out that the database has a clock of its own.
    let name = restored.database().name();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "ALTER DATABASE {name} SET search_path = public, pg_catalog"
    )))
    .execute(&database)
    .await
    .expect("the clock is set");
    database.close().await;
    let database = restored.database().pool();
    pass_unserved(&database, 120 * MINUTE).await;

    let server = restored.serve().await;

    let credential = attempt.tenant.client.credential().to_owned();
    let client = TenantClient::new(server.url(), credential).await;
    let attempt = attempt.through(&client);
    assert_left(&attempt.follow(None, 0).await, "planets", 1_200.0);
    let trail = interruptions(&client, &attempt.id).await;
    assert_stood_still(&trail, &outages(&database).await);
}

/// kernel/outages#Part that opened during an outage
#[tokio::test]
async fn a_candidate_enters_a_part_that_opened_during_an_outage_as_it_ends() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let database = tenant.database();
    let now = kernel_time(&database).await;
    let schedule = json!([
        { "test_part": "P1", "opens_at": written(now - 5 * MINUTE), "closes_at": written(now + 5 * MINUTE) },
        { "test_part": "P2", "opens_at": written(now + 5 * MINUTE), "closes_at": written(now + 180 * MINUTE) },
    ]);
    let (_, delivery) = tenant
        .client
        .deliver_with(&two_parts(), &json!({ "part_schedule": schedule }))
        .await;
    let attempt = CandidateAttempt::start_through(&tenant.client, &delivery, CANDIDATE).await;
    let left = attempt.move_from("I1", "end_test_part").await.json();
    assert_eq!(left["awaiting_test_part"]["identifier"], "P2", "{left}");

    let outage = outage(&database, 15 * MINUTE).await;

    let state = attempt.follow(None, 0).await;
    assert_eq!(
        (&state["position"], &state["position_change"]),
        (&json!("I3"), &json!("test_part_opened"))
    );
    assert_left(&state, "P2", 1_800.0);
    let trail = interruptions(&tenant.client, &attempt.id).await;
    assert_stood_still(&trail, &[outage]);
}

/// kernel/outages#Start after an outage in a scheduled part
/// kernel/outages#Start after a part that an outage lengthened
#[tokio::test]
async fn a_scheduled_part_closes_later_for_whoever_starts_after_an_outage() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (client, database) = (&tenant.client, tenant.database());
    let now = kernel_time(&database).await;
    let schedule = json!([
        { "test_part": "P1", "opens_at": written(now - 50 * MINUTE), "closes_at": written(now + 10 * MINUTE) },
        { "test_part": "P2", "opens_at": written(now + 10 * MINUTE), "closes_at": written(now + 30 * MINUTE) },
    ]);
    let (_, delivery) = client
        .deliver_with(&two_parts(), &json!({ "part_schedule": schedule }))
        .await;
    let before = CandidateAttempt::start_through(client, &delivery, "before").await;

    outage(&database, 30 * MINUTE).await;

    let after = CandidateAttempt::start_through(client, &delivery, "after").await;
    for attempt in [&before, &after] {
        assert_left(&attempt.follow(None, 0).await, "P1", 600.0);
        let next = attempt.move_from("I1", "end_test_part").await.json();
        assert_eq!(next["position"], "I3", "{next}");
        assert_left(&next, "P2", 1_200.0);
    }
    pass_time(&database, 15 * MINUTE).await;
    let late = CandidateAttempt::start_through(client, &delivery, "late").await;
    assert_left(&late.follow(None, 0).await, "P2", 300.0);
}

/// kernel/outages#Break that reached its limit during an outage
#[tokio::test]
async fn a_break_ends_at_its_limit_within_an_outage_and_the_time_runs_after_it() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (client, database) = (&tenant.client, tenant.database());
    let (_, delivery) = client
        .deliver_with(&limited(1_200, 1_200), &json!({ "break_seconds": 300 }))
        .await;
    let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
    let (id, token) = client.start_attempt_with(&delivery, &start).await;
    let attempt = CandidateAttempt {
        tenant: client,
        delivery,
        id,
        token,
    };
    let on_break = attempt.take_break("break-1").await;
    assert_eq!(on_break.status, StatusCode::OK, "{}", on_break.text());

    let (_, ended_at) = outage(&database, 15 * MINUTE).await;

    let state = attempt.follow(None, 0).await;
    assert_eq!(state["state"], "in_progress", "{state}");
    assert_left(&state, "planets", 1_200.0);
    let trail = interruptions(client, &attempt.id).await;
    let (what, when): (Vec<_>, Vec<_>) = trail.into_iter().unzip();
    assert_eq!(
        what,
        [
            "suspended by candidate for break",
            "resumed by kernel for break",
            "suspended by kernel for outage",
            "resumed by kernel for outage",
        ]
    );
    let limit = when[0] + 5 * MINUTE;
    assert_eq!(when[1..], [limit, limit, ended_at]);
}

/// kernel/outages#End during an outage
/// kernel/outages#End within the day after an outage
/// kernel/outages#Delivery without an open attempt
/// kernel/outages#Closed delivery with an open attempt
#[tokio::test]
async fn the_ends_near_an_outage_that_open_attempts_meet_move_by_its_length() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (client, database) = (&tenant.client, tenant.database());
    let now = kernel_time(&database).await.truncate_to_microsecond();
    let mut deliveries = Vec::new();
    let day = 24 * 60;
    for (ends_after, has_attempt) in [
        (10, true),
        (10, false),
        (10, true),
        (day + 29, true),
        (day + 31, true),
    ] {
        let ends_at = now + ends_after * MINUTE;
        let members = json!({ "ends_at": written(ends_at) });
        let (_, delivery) = client.deliver_with(&limited(7_200, 7_200), &members).await;
        let attempt = if has_attempt {
            Some(CandidateAttempt::start_through(client, &delivery, CANDIDATE).await)
        } else {
            None
        };
        deliveries.push((delivery, ends_at, attempt));
    }
    let (closed, ..) = &deliveries[2];
    let answered = client.close_delivery(closed, None).await;
    assert_eq!(answered.status, StatusCode::OK, "{}", answered.text());

    let (began_at, ended_at) = outage(&database, 30 * MINUTE).await;

    let mut ends = Vec::new();
    for (delivery, ends_at, _) in &deliveries {
        let retrieved = client
            .get(&format!("/v1/deliveries/{delivery}"))
            .await
            .json();
        let moved_by = time_of(&retrieved["ends_at"]) - *ends_at;
        ends.push((moved_by, retrieved["state"].clone()));
    }
    let (lasted, none) = (ended_at - began_at, time::Duration::ZERO);
    assert_eq!(
        ends,
        [
            (lasted, json!("open")),
            (none, json!("closed")),
            (lasted, json!("closed")),
            (lasted, json!("open")),
            (none, json!("open")),
        ]
    );
    let updated = client
        .events("delivery.updated", |events| events.len() >= 3)
        .await;
    let mut told: Vec<_> = updated
        .iter()
        .map(|event| {
            let to = time_of(&event["state"]["ends_at"]);
            (
                event["resource"]["id"].clone(),
                event["actor"]["kind"].clone(),
                to,
            )
        })
        .collect();
    let mut moved: Vec<_> = [0, 2, 3]
        .map(|place| &deliveries[place])
        .iter()
        .map(|(delivery, ends_at, _)| (json!(delivery), json!("kernel"), *ends_at + lasted))
        .collect();
    for events in [&mut told, &mut moved] {
        events.sort_by_key(|(delivery, ..)| delivery.to_string());
    }
    assert_eq!(told, moved);

    pass_time(&database, 11 * MINUTE).await;
    for (place, (_, ends_at, attempt)) in deliveries.iter().enumerate() {
        let Some(attempt) = attempt else { continue };
        let state = attempt.follow(None, 0).await;
        if place > 2 {
            assert_eq!(state["state"], "in_progress", "{state}");
            continue;
        }
        assert_eq!(state["position_change"], "delivery_ended", "{state}");
        let trail = attempt.trail(100).await;
        let completed = trail.last().expect("the trail ends with the completion");
        assert_eq!(time_of(&completed["occurred_at"]), *ends_at + lasted);
    }
}

/// kernel/outages#Every instance stopped
/// kernel/outages#Attempts and tenants told
#[tokio::test]
async fn a_kernel_that_was_killed_tells_of_the_outage_once_it_serves_again() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let killed = installation.spawn(&[]).await;
    let mut tenants = Vec::new();
    for has_attempt in [true, true, false] {
        let credential = installation.credential(&EVERY_SCOPE);
        let client = TenantClient::new(&killed.url, credential.clone()).await;
        let (_, delivery) = client.deliver(&limited(1_200, 1_200)).await;
        let attempt = if has_attempt {
            Some(client.start_attempt(&delivery, CANDIDATE).await)
        } else {
            None
        };
        tenants.push((credential, delivery, attempt));
    }
    next_note(&database).await;
    let killed_at = kernel_time(&database).await;
    drop(killed);
    pass_unserved(&database, 2 * MINUTE).await;
    let started_at = kernel_time(&database).await;

    let mut kernel = installation.spawn(&[]).await;

    let outage = recorded_after(0, &database).await;
    let (began_at, ended_at) = outage;
    assert!(
        (killed_at - Duration::from_secs(6)..=killed_at).contains(&began_at),
        "began at {began_at}, killed at {killed_at}"
    );
    assert!(
        ended_at >= started_at,
        "{ended_at}, started at {started_at}"
    );
    for (credential, delivery, attempt) in &tenants {
        let client = TenantClient::new(&kernel.url, credential.clone()).await;
        if let Some((id, token)) = attempt {
            let attempt = CandidateAttempt {
                tenant: &client,
                delivery: delivery.clone(),
                id: id.clone(),
                token: token.clone(),
            };
            assert_left(&attempt.follow(None, 0).await, "planets", 1_200.0);
            assert_stood_still(&interruptions(&client, id).await, &[outage]);
        }
        let told: Vec<_> = client
            .events("outage.ended,attempt.suspended,attempt.resumed", |_| true)
            .await
            .iter()
            .map(|event| {
                (
                    event["type"].clone(),
                    event["resource"].clone(),
                    event["state"].clone(),
                )
            })
            .collect();
        let expected = json!({ "began_at": written(began_at), "ended_at": written(ended_at) });
        assert_eq!(
            told,
            [(json!("outage.ended"), json!({ "type": "outage" }), expected)]
        );
    }
    assert_eq!(logged(&mut kernel).await["attempts_in_progress"], 2);
}

/// kernel/outages#Database's clock set forward
#[tokio::test]
async fn a_clock_set_forward_while_an_instance_serves_is_an_outage_whose_log_names_it() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let mut kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, installation.credential(&EVERY_SCOPE)).await;
    let ends_at = kernel_time(&database).await.truncate_to_microsecond() + 30 * MINUTE;
    let members = json!({ "ends_at": written(ends_at) });
    let (_, delivery) = client.deliver_with(&limited(1_200, 1_200), &members).await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;

    let (began_at, ended_at) = outage(&database, 60 * MINUTE).await;

    assert_left(&attempt.follow(None, 0).await, "planets", 1_200.0);
    let moved = client.get(&format!("/v1/deliveries/{delivery}")).await;
    assert_eq!(
        time_of(&moved.json()["ends_at"]),
        ends_at + (ended_at - began_at)
    );
    let warning = logged(&mut kernel).await;
    let message = warning["message"].as_str().expect("a message");
    assert!(message.contains("clock was set forward"), "{message}");
}

/// kernel/outages#Restart within 15 seconds
#[tokio::test]
async fn a_restart_within_15_seconds_is_no_outage() {
    let installation = Installation::new().await;
    let database = installation.pool();
    let mut stopped = installation.spawn(&[]).await;
    next_note(&database).await;
    stopped.stop().await;
    let _kernel = installation.spawn(&[]).await;
    next_note(&database).await;
    assert_eq!(outages(&database).await, []);
}

/// The kernel that `installation` starts once `kernel` is killed after a note
/// and 9 seconds have passed.
async fn crashed(installation: &Installation, kernel: KernelProcess) -> KernelProcess {
    let database = installation.pool();
    next_note(&database).await;
    drop(kernel);
    pass_unserved(&database, Duration::from_secs(9)).await;
    installation.spawn(&[]).await
}

/// kernel/outages#Kernel that crashes again and again
#[tokio::test]
async fn of_crashes_one_after_the_other_each_but_the_first_is_an_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let credential = installation.credential(&EVERY_SCOPE);
    let mut kernel = installation.spawn(&[]).await;
    let client = TenantClient::new(&kernel.url, credential.clone()).await;
    let (_, delivery) = client.deliver(&limited(1_200, 1_200)).await;
    let (id, token) = client.start_attempt(&delivery, CANDIDATE).await;
    let started_at = kernel_time(&database).await;
    for _ in 0..3 {
        kernel = crashed(&installation, kernel).await;
    }

    let client = TenantClient::new(&kernel.url, credential).await;
    let attempt = CandidateAttempt {
        tenant: &client,
        delivery,
        id,
        token,
    };
    let state = attempt.follow(None, 0).await;
    let passed = kernel_time(&database).await - started_at;
    let recorded = outages(&database).await;
    assert_eq!(recorded.len(), 2, "{recorded:?}");
    assert_stood_still(&interruptions(&client, &attempt.id).await, &recorded);
    let stood: time::Duration = recorded.iter().map(|(from, to)| *to - *from).sum();
    let ran = 1_200.0 - seconds_left(&state, "planets");
    assert!(
        (ran - (passed - stood).as_seconds_f64()).abs() < 2.0,
        "{ran} s ran, of {passed} less {stood}"
    );
}

/// kernel/outages#Restart 5 minutes after another
#[tokio::test]
async fn a_restart_long_after_another_is_no_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let kernel = installation.spawn(&[]).await;
    let kernel = crashed(&installation, kernel).await;
    pass_time(&database, 6 * MINUTE).await;
    let _kernel = crashed(&installation, kernel).await;
    assert_eq!(outages(&database).await, []);
}

/// kernel/outages#Instance of two started again and again
#[tokio::test]
async fn an_instance_that_crashes_again_and_again_beside_another_is_no_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let _serving = installation.spawn(&[]).await;
    for _ in 0..4 {
        let crashing = installation.spawn(&[]).await;
        next_note(&database).await;
        drop(crashing);
    }
    assert_eq!(outages(&database).await, []);
}

/// An instance notes every 5 seconds, so that a jump of its clock is a gap as
/// long as it and 5 seconds more.
#[tokio::test]
async fn a_gap_between_two_notes_is_an_outage_from_15_seconds_on() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let _server = installation.serve().await;
    for (jump, recorded) in [(6, 0), (11, 1)] {
        next_note(&database).await;
        pass_unserved(&database, Duration::from_secs(jump)).await;
        next_note(&database).await;
        assert_eq!(outages(&database).await.len(), recorded, "{jump} s");
    }
}

/// kernel/outages#One of two instances stands still
#[tokio::test]
async fn an_instance_that_stood_still_while_another_served_records_no_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let credential = installation.credential(&EVERY_SCOPE);
    let standing = installation.spawn(&[]).await;
    let mut serving = installation.spawn(&[]).await;
    let client = TenantClient::new(&standing.url, credential).await;
    let (_, delivery) = client.deliver(&limited(1_200, 1_200)).await;
    let attempt = CandidateAttempt::start_through(&client, &delivery, CANDIDATE).await;

    standing.freeze();
    // The other notes that it serves all along.
    pass_time(&database, Duration::from_secs(40)).await;
    serving.stop().await;
    standing.thaw();
    next_note(&database).await;

    assert_eq!(outages(&database).await, []);
    assert_left(&attempt.follow(None, 0).await, "planets", 1_160.0);
    assert_stood_still(&interruptions(&client, &attempt.id).await, &[]);
}

/// The server ends the note that an instance standing still leaves open, before
/// another misses more than one.
///
/// kernel/outages#One of two instances stands still
#[tokio::test]
async fn an_instance_that_stands_still_in_the_midst_of_a_note_keeps_no_other_from_noting() {
    let installation = Installation::new().await;
    let database = installation.pool();
    let standing = installation.spawn(&[]).await;
    let mut holding = hold_notes(&database).await;
    let holder = server_process(&mut holding).await;
    let noting = waiting_for(&database, holder, &AtomicBool::new(false)).await;
    assert!(noting.is_some(), "the instance waits to note");
    standing.freeze();
    holding.rollback().await.expect("the note goes on");

    let _serving = installation.spawn(&[]).await;

    next_note(&database).await;
    assert_eq!(outages(&database).await, []);
}

/// kernel/outages#Database that answers no instance
#[tokio::test]
async fn a_database_that_answered_neither_of_two_instances_leaves_one_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    let direct = installation.database().url();
    let (proxy, url) = FreezingProxy::before(direct).await;
    let variables = [(configuration::DATABASE_URL, url.as_str())];
    let _servers = [
        installation.serve_with(&variables).await,
        installation.serve_with(&variables).await,
    ];
    next_note(&database).await;
    proxy.freeze();
    pass_unserved(&database, Duration::from_secs(40)).await;
    proxy.thaw();

    recorded_after(0, &database).await;

    // Each instance notes within 5 seconds.
    for _ in 0..3 {
        next_note(&database).await;
    }
    assert_eq!(outages(&database).await.len(), 1);
}

/// kernel/outages#First start
#[tokio::test]
async fn a_kernel_that_never_served_records_no_outage() {
    let installation = Installation::with_clock_off("0 s").await;
    let database = installation.pool();
    pass_unserved(&database, 60 * MINUTE).await;
    let _server = installation.serve().await;
    next_note(&database).await;
    assert_eq!(outages(&database).await, []);
}

/// How many times [`AT_ONCE`] attempts are run unless the variable
/// `PROPTEST_CASES` says how many.
const RUNS: u32 = 2;

/// The attempts run at once, through the same spans of time.
const AT_ONCE: usize = 16;

/// By how many seconds the time left may differ from what [`Timed`] counts: the
/// kernel keeps it to the millisecond, each time it stops and runs again.
const PRECISION: f64 = 0.05;

/// What happens to an attempt between two spans of time, if its state lets it.
#[derive(Debug, Clone, Copy)]
enum Act {
    Nothing,
    Read,
    Save,
    Move,
    TakeBreak,
    Return,
    Suspend,
    Resume,
    Grant(&'static str),
}

/// A span of time, in seconds, whether an instance serves in it, and what
/// happens to each attempt before.
type Span = (u64, bool, Vec<Act>);

fn span() -> impl Strategy<Value = Span> {
    let act = prop_oneof![
        2 => Just(Act::Nothing),
        2 => Just(Act::Read),
        1 => Just(Act::Save),
        1 => Just(Act::Move),
        2 => Just(Act::TakeBreak),
        2 => Just(Act::Return),
        2 => Just(Act::Suspend),
        3 => Just(Act::Resume),
        1 => Just(Act::Grant("planets")),
        1 => Just(Act::Grant("S1")),
    ];
    let acts = prop::collection::vec(act, AT_ONCE);
    (20_u64..600, any::<bool>(), acts)
}

/// The outages that a run of attempts goes through. The kernel serves for up to
/// 5 seconds after its last note, so that the time that ran since may count for
/// an attempt that was changed in it, and does not for any other.
#[derive(Default)]
struct Unserved {
    /// Each from the last note before it.
    longest: Vec<Outage>,
    /// Each from when the last change before it was answered.
    shortest: Vec<Outage>,
}

/// An attempt whose time is counted from when it began, what its trail says of
/// suspensions, and the outages, without the kernel's own count.
struct Timed<'t> {
    attempt: CandidateAttempt<&'t TenantClient>,
    database: &'t PgPool,
    started_at: OffsetDateTime,
    /// The seconds that the test and its section allow, with those granted.
    allowed: [(&'static str, f64); 2],
    breaks: usize,
}

impl<'t> Timed<'t> {
    async fn start(client: &'t TenantClient, delivery: &str, database: &'t PgPool) -> Self {
        let candidate = uuid::Uuid::new_v4().to_string();
        let start = json!({ "candidate": candidate, "pnp_document": pnp_document(true) });
        let (id, token) = client.start_attempt_with(delivery, &start).await;
        let started_at =
            sqlx::query_scalar("SELECT time_runs_from FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&id))
                .fetch_one(database)
                .await
                .expect("the start is read");
        Self {
            attempt: CandidateAttempt {
                tenant: client,
                delivery: delivery.to_owned(),
                id,
                token,
            },
            database,
            started_at,
            allowed: [("planets", 3_600.0), ("S1", 1_200.0)],
            breaks: 0,
        }
    }

    async fn act(&mut self, act: Act, unserved: &Unserved) -> Result<(), TestCaseError> {
        let (attempt, client) = (&self.attempt, self.attempt.tenant);
        let answer = match act {
            Act::Nothing => return Ok(()),
            Act::Read => return self.check(unserved).await,
            Act::Save => attempt.save("I1", "save", 0, "ChoiceA").await,
            Act::Move => attempt.move_from("I1", "next").await,
            Act::TakeBreak => {
                self.breaks += 1;
                attempt.take_break(&format!("break-{}", self.breaks)).await
            }
            Act::Return => attempt.return_from(&format!("break-{}", self.breaks)).await,
            Act::Suspend => intervene(client, &attempt.id, "suspension", None).await,
            Act::Resume => intervene(client, &attempt.id, "resumption", None).await,
            Act::Grant(unit) => {
                let path = format!("/v1/attempts/{}/time", attempt.id);
                let body = json!({ "unit": unit, "seconds": 300 });
                let answer = client.post_json(&path, &body, None).await;
                for (granted, seconds) in &mut self.allowed {
                    if *granted == unit && answer.status == StatusCode::OK {
                        *seconds += 300.0;
                    }
                }
                answer
            }
        };
        prop_assert!(
            !answer.status.is_server_error(),
            "{act:?}: {}",
            answer.text()
        );
        Ok(())
    }

    /// Compares the time left that the kernel reports, and the moment at which
    /// it ended a unit, with what this counts.
    async fn check(&self, unserved: &Unserved) -> Result<(), TestCaseError> {
        let asked = kernel_time(self.database).await;
        let state = self.attempt.follow(None, 0).await;
        let answered = kernel_time(self.database).await;
        let trail = interruptions(self.attempt.tenant, &self.attempt.id).await;
        let still = |outages: &[Outage]| [suspensions(&trail, answered), outages.to_vec()].concat();
        let (longest, shortest) = (still(&unserved.longest), still(&unserved.shortest));
        for (unit, allowed) in self.allowed {
            let least = |at| allowed - ran(self.started_at, at, &shortest) - PRECISION;
            let most = |at| allowed - ran(self.started_at, at, &longest) + PRECISION;
            // A unit whose time is over is told with 0 s left until it is ended.
            let left = least(answered)..=most(asked).max(0.0);
            let told = format!("{unit}, {left:?} s left: {state}, {trail:?}, {longest:?}");
            let elapsed = format!("time_limit_elapsed of {unit}");
            if let Some((_, elapsed_at)) = trail.iter().find(|(what, _)| *what == elapsed) {
                prop_assert!(
                    (least(*elapsed_at)..=most(*elapsed_at)).contains(&0.0),
                    "{told}"
                );
                // The state may have been read just before.
                let reported = time_left(&state, unit);
                prop_assert!(
                    reported.is_none_or(|left_then| left.contains(&left_then)),
                    "{told}"
                );
            } else if let Some(reported) = time_left(&state, unit) {
                prop_assert!(left.contains(&reported), "{told}");
            } else {
                // The section ends with the test.
                prop_assert_eq!(&state["state"], "completed", "{}", told);
            }
        }
        Ok(())
    }
}

/// From when to when the time of an attempt stood still by `trail`, as
/// [`interruptions`] returns it, for its candidate or a client; until `now`
/// where it still does.
fn suspensions(trail: &[(String, OffsetDateTime)], now: OffsetDateTime) -> Vec<Outage> {
    let mut suspended = None;
    let mut still = Vec::new();
    for (what, at) in trail {
        if what.ends_with(" for outage") {
            continue;
        }
        if what.starts_with("suspended") {
            suspended = suspended.or(Some(*at));
        } else if what.starts_with("resumed") {
            still.extend(suspended.take().map(|from| (from, *at)));
        }
    }
    still.extend(suspended.map(|from| (from, now)));
    still
}

/// The seconds from `from` until `until` that lie in none of `still`, which may
/// overlap.
fn ran(from: OffsetDateTime, until: OffsetDateTime, still: &[Outage]) -> f64 {
    let mut still = still.to_vec();
    still.sort_unstable();
    still.push((until, until));
    let (mut ran, mut counted) = (0.0, from);
    for (began_at, ended_at) in still {
        ran += (began_at.min(until) - counted).as_seconds_f64().max(0.0);
        counted = counted.max(ended_at);
    }
    ran
}

/// kernel/outages#First answer after an outage
#[test]
fn whatever_stops_the_time_of_an_attempt_it_is_counted_once_and_none_is_lost() {
    let runtime = Runtime::new().expect("the runtime starts");
    let tenant = runtime.block_on(Tenant::with_clock_off(&EVERY_SCOPE, "0 s"));
    let (client, database) = (&tenant.client, tenant.database());
    let (_, delivery) = runtime.block_on(client.deliver(&limited(3_600, 1_200)));
    let checked = runner(RUNS).run(&prop::collection::vec(span(), 4..8), |spans| {
        runtime.block_on(async {
            let (mut attempts, mut unserved) = (Vec::new(), Unserved::default());
            for _ in 0..AT_ONCE {
                attempts.push(Timed::start(client, &delivery, &database).await);
            }
            for (seconds, served, acts) in spans {
                let acting = attempts.iter_mut().zip(acts);
                try_join_all(acting.map(|(attempt, act)| attempt.act(act, &unserved))).await?;
                let by = Duration::from_secs(seconds);
                if served {
                    pass_time(&database, by).await;
                } else {
                    let acted_at = kernel_time(&database).await;
                    let (began_at, ended_at) = outage(&database, by).await;
                    unserved.longest.push((began_at, ended_at));
                    unserved.shortest.push((began_at.max(acted_at), ended_at));
                }
            }
            try_join_all(attempts.iter().map(|attempt| attempt.check(&unserved))).await?;
            Ok(())
        })
    });
    if let Err(failure) = checked {
        panic!("{failure}");
    }
}
