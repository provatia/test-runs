//! What the kernel tells of an attempt in progress of which it hears nothing.

use std::time::Duration;

use futures_util::future::join_all;
use provatia_kernel::configuration::DATABASE_POOL_SIZE;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::time::sleep;

use crate::breaks::granted_by;
use crate::delivery_ends::written;
use crate::outages::outage;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CandidateAttempt, Tenant, TenantClient, attempt_uuid, intervene, kernel_time, pass_time,
    poll_within,
};

const MINUTE: Duration = Duration::from_mins(1);
const SECOND: time::Duration = time::Duration::SECOND;

/// The longest until what an instance heard is written: the 20 seconds
/// between two writes, and the time of one.
const WRITTEN_WITHIN: Duration = Duration::from_secs(25);

/// An attempt of a kernel whose clock the test moves, and the database with
/// that clock.
async fn attempt() -> (CandidateAttempt, PgPool) {
    let files = provatia_service_testing::content::files();
    let attempt = CandidateAttempt::start_with_own_clock(&files).await;
    let database = attempt.tenant.database();
    (attempt, database)
}

/// When `attempt` was last heard, as it is written.
async fn heard_at(attempt: &CandidateAttempt, database: &PgPool) -> Option<OffsetDateTime> {
    sqlx::query_scalar("SELECT heard_at FROM heard_attempts WHERE attempt_id = $1")
        .bind(attempt_uuid(&attempt.id))
        .fetch_optional(database)
        .await
        .expect("when it was heard is read")
}

/// Has the candidate of `attempt` read its state, and returns when they did
/// once that is written.
async fn heard(attempt: &CandidateAttempt, database: &PgPool) -> OffsetDateTime {
    let asked = kernel_time(database).await;
    attempt.follow(None, 0).await;
    let read = async || heard_at(attempt, database).await;
    let heard = poll_within(WRITTEN_WITHIN, read, |heard| *heard >= Some(asked)).await;
    heard
        .filter(|heard| *heard >= asked)
        .expect("the request is written")
}

/// Since when nothing was heard of `attempt`, as the list of its delivery and
/// the attempt itself give it.
async fn last_heard_at(attempt: &CandidateAttempt) -> Option<Value> {
    let client = &attempt.tenant.client;
    let listed = client
        .get(&format!("/v1/deliveries/{}/attempts", attempt.delivery))
        .await
        .json();
    let read = client.get(&format!("/v1/attempts/{}", attempt.id)).await;
    let given = listed["data"][0].get("last_heard_at").cloned();
    assert_eq!(read.json().get("last_heard_at").cloned(), given);
    given
}

/// The entries of the trail of the attempt `id` of `client` that tell of a
/// silence: the kind of each, the kind of its actor, and from when to when it
/// was.
async fn silences(client: &TenantClient, id: &str) -> Vec<Value> {
    let trail = client.get(&format!("/v1/attempts/{id}/trail")).await.json();
    let entries = trail["data"].as_array().expect("the trail is a list");
    entries
        .iter()
        .filter(|entry| entry.get("last_heard_at").is_some())
        .map(|entry| {
            json!([
                entry["kind"],
                entry["actor"]["kind"],
                entry["last_heard_at"],
                entry["occurred_at"]
            ])
        })
        .collect()
}

/// kernel/attempts#Network gone for nine minutes
/// kernel/attempts#Connected again after nine minutes
/// kernel/attempts#Page that asks for nothing new
/// kernel/attempts#Database server that crashed
#[tokio::test]
async fn an_attempt_is_unheard_of_until_the_candidates_next_request_which_the_trail_tells() {
    let (attempt, database) = attempt().await;
    // The page asks again as its wait of 55 seconds ends.
    for _ in 0..2 {
        heard(&attempt, &database).await;
        attempt.pass(Duration::from_secs(55)).await;
        assert_eq!(last_heard_at(&attempt).await, None);
    }
    let last = heard(&attempt, &database).await;

    attempt.pass(9 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(last))));
    let again = heard(&attempt, &database).await;

    assert_eq!(last_heard_at(&attempt).await, None);
    let told = silences(&attempt.tenant.client, &attempt.id).await;
    let expected = json!(["reconnected", "candidate", written(last), written(again)]);
    assert_eq!(told, [expected]);

    sqlx::query("TRUNCATE heard_attempts")
        .execute(&database)
        .await
        .expect("the server forgets what a crash takes");
    attempt.pass(9 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, None);
    let last = heard(&attempt, &database).await;
    attempt.pass(2 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(last))));
}

/// kernel/attempts#Suspended and ended while cut off
#[tokio::test]
async fn the_suspension_and_the_end_of_an_attempt_that_is_cut_off_tell_since_when() {
    let (attempt, database) = attempt().await;
    let client = &attempt.tenant.client;
    let act = async |action| {
        let done = intervene(client, &attempt.id, action, None).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.text());
    };
    let started = heard_at(&attempt, &database).await.expect("it started");

    attempt.pass(5 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(started))));
    act("suspension").await;

    attempt.pass(10 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(started))));
    act("resumption").await;
    assert_eq!(last_heard_at(&attempt).await, None);
    let resumed = heard_at(&attempt, &database).await.expect("it goes on");

    attempt.pass(2 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(resumed))));
    act("termination").await;
    let told = silences(&attempt.tenant.client, &attempt.id).await;
    let suspended = told[0].clone();
    let told: Vec<_> = told.iter().map(|told| [&told[0], &told[2]]).collect();
    let expected = [
        ["suspended", &written(started)],
        ["attempt_completed", &written(resumed)],
    ];
    assert_eq!(json!(told), json!(expected));
    assert_eq!(heard_at(&attempt, &database).await, None);
    let completed = &client.events("attempt.completed", |_| true).await[0]["state"];
    let silences = json!([
        { "last_heard_at": told[0][1], "ended_at": suspended[3],
          "heard_again": false },
        { "last_heard_at": told[1][1], "ended_at": completed["completed_at"],
          "heard_again": false },
    ]);
    assert_eq!(completed["silences"], silences);
}

/// kernel/attempts#Outage while a candidate is connected
#[tokio::test]
async fn an_outage_is_no_silence_of_a_candidate() {
    let (attempt, database) = attempt().await;

    let (_, ended_at) = outage(&database, 10 * MINUTE).await;

    assert_eq!(last_heard_at(&attempt).await, None);
    attempt.pass(2 * MINUTE).await;
    assert_eq!(
        last_heard_at(&attempt).await,
        Some(json!(written(ended_at)))
    );
}

/// kernel/attempts#Silence that an outage follows
#[tokio::test]
async fn a_silence_goes_on_through_an_outage() {
    let (attempt, database) = attempt().await;
    let started = heard_at(&attempt, &database).await.expect("it started");
    attempt.pass(8 * MINUTE).await;

    outage(&database, 2 * MINUTE).await;
    assert_eq!(last_heard_at(&attempt).await, Some(json!(written(started))));
    let again = heard(&attempt, &database).await;

    let told = silences(&attempt.tenant.client, &attempt.id).await;
    let expected = json!(["reconnected", "candidate", written(started), written(again)]);
    assert_eq!(told, [expected]);
}

/// kernel/attempts#Break longer than a silence
#[tokio::test]
async fn a_break_is_no_silence_when_a_client_ends_it() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    let taken = attempt.take_break("break-1").await;
    assert_eq!(taken.status, StatusCode::OK, "{}", taken.text());
    pass_time(&tenant.database(), 10 * MINUTE).await;
    let path = format!("/v1/attempts/{}", attempt.id);
    let read = tenant.client.get(&path).await.json();
    assert_eq!(read.get("last_heard_at"), None);

    for action in ["suspension", "termination"] {
        let done = intervene(&tenant.client, &attempt.id, action, None).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.text());
    }

    let told = silences(&tenant.client, &attempt.id).await;
    assert_eq!(told, Vec::<Value>::new());
}

/// kernel/attempts#Candidate whom a busy instance refuses
#[tokio::test]
async fn a_candidate_whom_a_busy_instance_refuses_was_heard() {
    let (attempt, database) = attempt().await;
    let tenant = &attempt.tenant;
    let server = tenant
        .installation()
        .serve_with(&[(DATABASE_POOL_SIZE, "1")])
        .await;
    let client = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    attempt.pass(9 * MINUTE).await;
    let mut held = database.begin().await.expect("a transaction begins");
    sqlx::query("LOCK TABLE attempts")
        .execute(&mut *held)
        .await
        .expect("the attempts are locked");
    // Whoever has the one connection waits 10 seconds for the attempts.
    let path = format!("/v1/attempts/{}", attempt.id);
    let reads = [0, 1, 4, 7].map(|second| {
        let (client, path) = (&client, &path);
        async move {
            sleep(Duration::from_secs(second)).await;
            client.get(path).await
        }
    });
    let refused = async {
        sleep(Duration::from_secs(12)).await;
        attempt.through(&client).item().await
    };

    let refused = tokio::select! {
        _ = join_all(reads) => panic!("one still waits"),
        refused = refused => refused,
    };

    assert_eq!(refused.status, StatusCode::SERVICE_UNAVAILABLE);
    drop(held);
    let read = async || silences(&tenant.client, &attempt.id).await;
    let told = poll_within(WRITTEN_WITHIN, read, |told| !told.is_empty()).await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(last_heard_at(&attempt).await, None);
}

/// kernel/attempts#Page that waits as a busy instance asks
#[tokio::test]
async fn a_page_refused_after_it_waited_is_not_silent_while_it_waits_to_ask_again() {
    let (attempt, database) = attempt().await;
    let version = &attempt.follow(None, 0).await["version"];
    let path = format!("/v1/attempts/{}/state?seen={version}&wait=2", attempt.id);
    let mut waiting = Box::pin(attempt.get(&path, &attempt.token));
    tokio::select! {
        _ = &mut waiting => panic!("nothing has changed"),
        () = sleep(Duration::from_secs(1)) => {}
    }
    let mut held = database.begin().await.expect("a transaction begins");
    sqlx::query("LOCK TABLE attempts")
        .execute(&mut *held)
        .await
        .expect("the attempts are locked");

    let refused = waiting.await;

    assert_eq!(refused.status, StatusCode::SERVICE_UNAVAILABLE);
    let refused = kernel_time(&database).await;
    drop(held);
    let read = async || heard_at(&attempt, &database).await;
    let written = poll_within(WRITTEN_WITHIN, read, |heard| *heard > Some(refused)).await;
    assert!(written > Some(refused), "{written:?}");
    let left: time::Duration = refused + 90 * SECOND - kernel_time(&database).await;
    attempt.pass(left.try_into().expect("a time ahead")).await;
    assert_eq!(last_heard_at(&attempt).await, None);
}
