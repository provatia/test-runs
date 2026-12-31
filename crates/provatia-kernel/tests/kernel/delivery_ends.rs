//! The end of a delivery: given when the delivery is created or changed,
//! and applied at its time by the kernel's clock, which closes the
//! delivery and completes every attempt of it then open.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::breaks::pnp_document;
use crate::support::documents::timed_planets;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, Tenant, TenantClient, WAIT_SECONDS, delivery_uuid,
    end_now, hold_after_insertion, intervene, kernel_time, pass_time, poll, rows_passed_over,
    server_process, waiting_for,
};

/// How long after its creation the delivery of a test ends that the test
/// has end by [`end_now`] or moves: longer than any test takes.
const END_AFTER: Duration = Duration::from_mins(30);

/// `time` written as RFC 3339 writes it, in UTC, to the microsecond, which
/// is as PostgreSQL keeps it; the clock of Linux gives nanoseconds.
pub(crate) fn written(time: OffsetDateTime) -> String {
    time.to_offset(UtcOffset::UTC)
        .truncate_to_microsecond()
        .format(&Rfc3339)
        .expect("a time is written as RFC 3339")
}

/// An attempt of a delivery that ends in [`END_AFTER`], as a tenant whose
/// client has every scope.
async fn ending() -> CandidateAttempt {
    CandidateAttempt::start_ending(&written(OffsetDateTime::now_utc() + END_AFTER)).await
}

/// Brings the delivery of `attempt` to its end, which it returns.
async fn end(attempt: &CandidateAttempt) -> OffsetDateTime {
    end_now(&attempt.tenant.database(), &attempt.delivery).await
}

/// Moves every time the kernel keeps of the end of the delivery of `attempt`
/// `by` into the past, as the passing of that time would.
async fn pass(attempt: &CandidateAttempt, by: Duration) {
    for statement in [
        "UPDATE deliveries SET ends_at = ends_at - $2 WHERE delivery_id = $1",
        "UPDATE delivery_ends SET due_at = due_at - $2 WHERE delivery_id = $1",
    ] {
        sqlx::query(statement)
            .bind(delivery_uuid(&attempt.delivery))
            .bind(by)
            .execute(&attempt.tenant.database())
            .await
            .expect("the times are moved");
    }
}

/// The attempt `attempt`, as a client observes it.
async fn observed(client: &TenantClient, attempt: &str) -> Value {
    client.get(&format!("/v1/attempts/{attempt}")).await.json()
}

/// The attempt `attempt`, once it is completed.
async fn completed(client: &TenantClient, attempt: &str) -> Value {
    poll(
        async || observed(client, attempt).await,
        |attempt| attempt["state"] == "completed",
    )
    .await
}

/// The delivery `delivery`, as a client retrieves it.
async fn delivery(client: &TenantClient, delivery: &str) -> Value {
    let retrieved = client.get(&format!("/v1/deliveries/{delivery}")).await;
    assert_eq!(retrieved.status, StatusCode::OK, "{}", retrieved.text());
    retrieved.json()
}

/// The seconds a candidate's request waits for the attempt's state in the
/// test of an end changed during the wait, shorter than [`WAIT_SECONDS`] so
/// that the wait elapses within the test.
const CHANGED_WAIT_SECONDS: u64 = 3;

/// Asserts that `seconds` of a response are what remained until `time` at
/// some moment from `sent` to `received`, to the millisecond, all three by
/// [`kernel_time`].
#[track_caller]
pub(crate) fn assert_seconds_until(
    seconds: &Value,
    time: OffsetDateTime,
    (sent, received): (OffsetDateTime, OffsetDateTime),
) {
    let seconds = seconds.as_f64().expect("the seconds are a number");
    let most = (time - sent).as_seconds_f64() + 0.001;
    let least = (time - received).as_seconds_f64() - 0.001;
    assert!(
        (least..=most).contains(&seconds),
        "{seconds} is not within {least} to {most}"
    );
}

/// An attempt of a delivery without an end, as a tenant whose client has
/// every scope.
async fn started() -> CandidateAttempt {
    CandidateAttempt::start_with(Tenant::new(&EVERY_SCOPE).await).await
}

/// kernel/deliveries#End at an instance whose computer's clock is wrong
#[tokio::test]
async fn an_end_that_passed_by_the_databases_clock_is_applied_by_an_instance_an_hour_behind() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "1 hour").await;
    let ends_at = kernel_time(&tenant.database()).await + END_AFTER;
    let attempt = CandidateAttempt::start_ending_as(tenant, &written(ends_at)).await;
    end(&attempt).await;
    // Read from the database, since a request would apply the end itself.
    let database = attempt.tenant.database();
    let state = poll(
        async || -> String {
            sqlx::query_scalar("SELECT state FROM attempts")
                .fetch_one(&database)
                .await
                .expect("the attempt is stored")
        },
        |state| state == "completed",
    )
    .await;
    assert_eq!(state, "completed");
}

/// kernel/deliveries#Response after the end
/// kernel/attempts#End of the delivery
#[tokio::test]
async fn a_save_after_the_end_is_refused_and_the_result_holds_the_responses_before_it() {
    let attempt = ending().await;
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    end(&attempt).await;
    let refused = attempt.save("I1", "save-2", 1, "ChoiceC").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    let client = &attempt.tenant.client;
    assert_eq!(completed(client, &attempt.id).await["state"], "completed");
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    assert_eq!(
        result.json()["items"][0]["responses"]["RESPONSE"]["base"]["identifier"],
        "ChoiceB"
    );
}

/// kernel/results#Time and end that the kernel came to late
/// kernel/results#Revision of an attempt whose end the kernel came to late
#[tokio::test]
async fn a_result_and_its_event_give_the_moment_the_attempt_ended_however_late_the_kernel_comes() {
    // The clock passes at once, so the kernel comes to both ends 30 minutes in.
    let first = CandidateAttempt::start_with_own_clock(&timed_planets(
        r#"<qti-time-limits max-time="600"/>"#,
        "",
    ))
    .await;
    let client = &first.tenant.client;
    let database = first.tenant.database();
    let started = kernel_time(&database).await;
    let ends_at = written(started + Duration::from_mins(15));
    let changed = client
        .merge_patch(
            &format!("/v1/deliveries/{}", first.delivery),
            &json!({ "ends_at": ends_at }),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    first.pass(Duration::from_mins(8)).await;
    let second = first.start_for("candidate-5c1d").await;
    first.pass(Duration::from_mins(22)).await;

    let completions = client
        .events("attempt.completed", |events| events.len() >= 2)
        .await;
    let creations = client
        .events("result.created", |events| events.len() >= 2)
        .await;
    let mut given = Vec::new();
    for attempt in [&first.id, &second.id] {
        let result = client
            .get(&format!("/v1/attempts/{attempt}/result"))
            .await
            .json();
        let event = completions
            .iter()
            .find(|event| event["resource"]["id"] == **attempt)
            .expect("the attempt's completion");
        assert_eq!(event["state"]["completed_at"], result["completed_at"]);
        let created = creations
            .iter()
            .find(|event| event["state"]["attempt"] == **attempt)
            .expect("the creation of the attempt's result");
        assert_eq!(created["occurred_at"], result["revised_at"]);
        given.push((result["completed_at"].clone(), result["revised_at"].clone()));
    }
    assert_eq!(given[1].0, json!(ends_at));
    let minutes_in = |time: &Value| {
        let time = time.as_str().expect("a time");
        let time = OffsetDateTime::parse(time, &Rfc3339).expect("the time parses");
        ((time - started).as_seconds_f64() / 60.0).round()
    };
    let completed_and_recorded: Vec<(f64, f64)> = given
        .iter()
        .map(|(completed, recorded)| (minutes_in(completed), minutes_in(recorded)))
        .collect();
    assert_eq!(completed_and_recorded, [(10.0, 30.0), (15.0, 30.0)]);
}

/// kernel/deliveries#Attempts with no candidate connected
#[tokio::test]
async fn attempts_no_candidate_touches_are_completed_and_the_delivery_closed() {
    let idle = ending().await;
    let suspended = idle.start_for("candidate-5c1d").await;
    let client = &idle.tenant.client;
    let suspension = intervene(client, &suspended.id, "suspension", None).await;
    assert_eq!(suspension.status, StatusCode::OK, "{}", suspension.text());
    end(&idle).await;
    // Awaited in the event log, since a request for an attempt or its delivery
    // would apply the end itself.
    let completions = client
        .events("attempt.completed", |events| events.len() >= 2)
        .await;
    assert_eq!(completions.len(), 2, "{completions:?}");
    for attempt in [&idle.id, &suspended.id] {
        let result = client.get(&format!("/v1/attempts/{attempt}/result")).await;
        assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    }
    let closings = client
        .events("delivery.closed", |events| !events.is_empty())
        .await;
    assert_eq!(closings.len(), 1, "{closings:?}");
    assert_eq!(
        (
            &closings[0]["resource"]["id"],
            &closings[0]["actor"]["kind"]
        ),
        (&json!(idle.delivery), &json!("kernel"))
    );
    assert_eq!(delivery(client, &idle.delivery).await["state"], "closed");
}

/// A worker claims what is due for a minute, in which it may stop, and one
/// that read the attempt before the end would write the next of its own time
/// limits over the end.
#[tokio::test]
async fn an_end_moved_completes_an_attempt_though_workers_hold_the_end_and_its_deadline() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    for claim in [
        "UPDATE delivery_ends SET claimed_until = now() + interval '1 hour'",
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at, claimed_until)
         SELECT tenant_id, attempt_id, now() + interval '1 hour', now() + interval '1 hour'
         FROM attempts",
    ] {
        sqlx::query(claim)
            .execute(&database)
            .await
            .expect("a worker's claim is stored");
    }
    let ends_at = written(kernel_time(&database).await + Duration::from_secs(2));
    let moved = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": ends_at }),
        )
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let completions = client
        .events("attempt.completed", |events| !events.is_empty())
        .await;
    assert_eq!(completions.len(), 1, "{completions:?}");
}

/// Its refused deletion, its closing, and its end each look for the open
/// attempts of a delivery, as the completion of each attempt with adaptive
/// sections does: 3,000 that are completed cost them nothing.
#[tokio::test]
async fn a_delivery_finds_its_open_attempts_without_reading_the_completed_ones() {
    let ends_at = written(OffsetDateTime::now_utc() + END_AFTER);
    let tenant = Tenant::logging_plans(&EVERY_SCOPE).await;
    let completed = CandidateAttempt::start_ending_as(tenant, &ends_at).await;
    assert_eq!(completed.end().await.status, StatusCode::OK);
    let (tenant, delivery) = (&completed.tenant, &completed.delivery);
    let database = tenant.database();
    for statement in [
        "INSERT INTO attempts SELECT copy.* FROM attempts AS copied
         CROSS JOIN generate_series(1, 3000) AS number
         CROSS JOIN LATERAL jsonb_populate_record(copied, jsonb_build_object(
             'attempt_id', gen_random_uuid(), 'candidate', 'copy-' || number)) AS copy",
        "ANALYZE attempts",
        "INSERT INTO delivery_cat_engines
         SELECT tenant_id, delivery_id, 'https://engine.example/', '' FROM deliveries",
        "INSERT INTO adaptive_sections (tenant_id, delivery_id, section, engine, engine_section)
         SELECT tenant_id, delivery_id, 'S1', engine, 'section-1' FROM delivery_cat_engines",
    ] {
        sqlx::query(statement)
            .execute(&database)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    completed.start_for("candidate-c41d").await;
    let path = format!("/v1/deliveries/{delivery}");
    let ((), statements) = tenant
        .statements_of(async {
            let refused = tenant.client.delete(&path).await;
            assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.text());
            let closed = tenant.client.close_delivery(delivery, None).await;
            assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
            end_now(&database, delivery).await;
            tenant.client.get(&path).await;
        })
        .await;
    assert!(
        statements
            .iter()
            .any(|statement| statement.message.contains("INSERT INTO attempt_deadlines")),
        "the end was applied while the statements were logged"
    );
    let passed = rows_passed_over(&statements, 100);
    assert!(passed.is_empty(), "{}", passed.join("\n\n"));
}

/// kernel/deliveries#Start after the end
#[tokio::test]
async fn a_start_after_the_end_is_refused_and_the_open_attempt_completed() {
    let attempt = ending().await;
    end(&attempt).await;
    let client = &attempt.tenant.client;
    let refused = client
        .post_attempt(&attempt.delivery, CANDIDATE, None)
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
    assert_eq!(observed(client, &attempt.id).await["state"], "completed");
}

/// kernel/deliveries#Suspended attempt resumed after the end
/// kernel/attempts#Resuming an attempt the delivery's end completed
#[tokio::test]
async fn resuming_after_the_end_an_attempt_suspended_at_it_is_refused() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let suspension = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspension.status, StatusCode::OK, "{}", suspension.text());
    end(&attempt).await;
    let refused = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    assert_eq!(observed(client, &attempt.id).await["state"], "completed");
}

/// kernel/deliveries#Delivery created with an end in the past
#[tokio::test]
async fn a_delivery_created_with_an_end_in_the_past_is_refused() {
    let attempt = started().await;
    let client = &attempt.tenant.client;
    let test = delivery(client, &attempt.delivery).await["test"].clone();
    let past = written(OffsetDateTime::now_utc() - Duration::from_mins(1));
    let refused = client
        .post_json(
            "/v1/deliveries",
            &json!({ "test": test, "test_version": 1, "ends_at": past }),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/ends_at");
}

/// kernel/deliveries#End in the year 9999
#[tokio::test]
async fn an_end_no_time_can_be_added_to_is_refused_and_one_before_it_is_waited_for() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let files = provatia_service_testing::content::files();
    let import = tenant.client.import(&files).await.json();
    let refused = tenant
        .client
        .post_json(
            "/v1/deliveries",
            &json!({
                "test": import["tests"][0]["id"],
                "test_version": 1,
                "ends_at": "9999-12-31T23:59:59Z"
            }),
            None,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/ends_at");
    let attempt = CandidateAttempt::start_ending_as(tenant, "9998-12-31T23:59:59Z").await;
    let seen = attempt.follow(None, 0).await["version"].as_i64();
    let waited = attempt.follow(seen, 1).await;
    assert_eq!(waited["state"], "in_progress");
}

/// kernel/deliveries#End in the past
/// kernel/deliveries#End given to an instance whose computer's clock is wrong
#[tokio::test]
async fn an_end_is_in_the_future_or_not_by_the_databases_clock() {
    for (shift, minutes, status) in [
        ("1 hour", -30, StatusCode::UNPROCESSABLE_ENTITY),
        ("-1 hour", 30, StatusCode::OK),
    ] {
        let tenant = Tenant::with_clock_off(&EVERY_SCOPE, shift).await;
        let attempt = CandidateAttempt::start_with(tenant).await;
        let client = &attempt.tenant.client;
        let ends_at =
            kernel_time(&attempt.tenant.database()).await + time::Duration::minutes(minutes);
        let changed = client
            .merge_patch(
                &format!("/v1/deliveries/{}", attempt.delivery),
                &json!({ "ends_at": written(ends_at) }),
            )
            .await;
        assert_eq!(changed.status, status, "{shift}: {}", changed.text());
        if status != StatusCode::OK {
            assert_eq!(changed.json()["errors"][0]["field"], "/ends_at");
        }
        assert_eq!(observed(client, &attempt.id).await["state"], "in_progress");
    }
}

/// kernel/deliveries#End that has passed
#[tokio::test]
async fn an_end_that_has_passed_does_not_change_and_its_attempts_complete() {
    let attempt = ending().await;
    let ended_at = end(&attempt).await;
    let client = &attempt.tenant.client;
    let later = written(OffsetDateTime::now_utc() + Duration::from_mins(15));
    let refused = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": later }),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
    completed(client, &attempt.id).await;
    assert_eq!(
        delivery(client, &attempt.delivery).await["ends_at"],
        json!(written(ended_at))
    );
}

/// kernel/deliveries#End of a closed delivery
#[tokio::test]
async fn the_end_of_a_delivery_closed_on_request_does_not_change() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK);
    let refused = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": written(OffsetDateTime::now_utc() + 2 * END_AFTER) }),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("delivery_closed"))
    );
}

/// kernel/deliveries#Delivery with an end
/// kernel/deliveries#End moved later
#[tokio::test]
async fn an_attempt_continues_past_an_end_moved_later() {
    let ends_at = written(OffsetDateTime::now_utc() + END_AFTER);
    let attempt = CandidateAttempt::start_ending(&ends_at).await;
    let client = &attempt.tenant.client;
    let created = delivery(client, &attempt.delivery).await;
    assert_eq!(created["ends_at"], json!(ends_at));
    let later = written(OffsetDateTime::now_utc() + 2 * END_AFTER);
    let moved = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": later }),
        )
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(moved.json()["ends_at"], json!(later));
    pass(&attempt, END_AFTER + Duration::from_mins(1)).await;
    attempt.view().await;
    assert_eq!(observed(client, &attempt.id).await["state"], "in_progress");
}

/// kernel/deliveries#End removed
#[tokio::test]
async fn a_delivery_whose_end_is_removed_stays_open() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let removed = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": null }),
        )
        .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.text());
    assert!(removed.json().get("ends_at").is_none());
    pass(&attempt, END_AFTER + Duration::from_mins(1)).await;
    // A list applies every end the kernel still keeps that has passed.
    let listed = client.get("/v1/deliveries").await.json();
    assert_eq!(listed["data"][0]["state"], "open", "{listed}");
    let retrieved = delivery(client, &attempt.delivery).await;
    assert_eq!(retrieved["state"], "open");
    assert!(retrieved.get("ends_at").is_none(), "{retrieved}");
}

/// kernel/deliveries#Closed before its end
#[tokio::test]
async fn an_attempt_of_a_delivery_closed_before_its_end_runs_to_the_end() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK);
    attempt.view().await;
    assert_eq!(observed(client, &attempt.id).await["state"], "in_progress");
    end(&attempt).await;
    // Awaited in the event log, as a request for the attempt would apply the
    // end itself.
    let completions = client
        .events("attempt.completed", |events| !events.is_empty())
        .await;
    assert_eq!(completions.len(), 1, "{completions:?}");
}

/// kernel/deliveries#Delivery read while its attempts are completed
#[tokio::test]
async fn a_delivery_is_read_after_its_end_while_its_attempts_are_completed() {
    let attempt = ending().await;
    end(&attempt).await;
    let client = &attempt.tenant.client;
    assert_eq!(delivery(client, &attempt.delivery).await["state"], "closed");
    // The lock on its delivery that an attempt's completion holds.
    let mut completion = attempt
        .tenant
        .database()
        .begin()
        .await
        .expect("a transaction begins");
    sqlx::query("SELECT FROM deliveries WHERE delivery_id = $1 FOR SHARE")
        .bind(delivery_uuid(&attempt.delivery))
        .execute(&mut *completion)
        .await
        .expect("the delivery is locked");
    assert_eq!(delivery(client, &attempt.delivery).await["state"], "closed");
}

/// Keeps every worker from applying the ends of deliveries, as while one of
/// another instance holds them.
pub(crate) async fn hold_ends(database: &PgPool) {
    sqlx::query("UPDATE delivery_ends SET claimed_until = $1 + interval '1 hour'")
        .bind(OffsetDateTime::now_utc())
        .execute(database)
        .await
        .expect("the ends are claimed");
}

/// kernel/deliveries#Attempt read after the end
#[tokio::test]
async fn each_read_of_an_attempt_after_the_end_finds_it_completed() {
    for path in ["", "/result", "/result/revisions/1", "/trail"] {
        let attempt = ending().await;
        hold_ends(&attempt.tenant.database()).await;
        end(&attempt).await;
        let client = &attempt.tenant.client;
        let read = client
            .get(&format!("/v1/attempts/{}{path}", attempt.id))
            .await;
        assert_eq!(read.status, StatusCode::OK, "{path}: {}", read.text());
        match path {
            "" => assert_eq!(read.json()["state"], "completed"),
            "/trail" => assert!(
                read.text().contains("\"attempt_completed\""),
                "{}",
                read.text()
            ),
            _ => {}
        }
    }
    let attempt = ending().await;
    hold_ends(&attempt.tenant.database()).await;
    end(&attempt).await;
    assert_eq!(attempt.follow(None, 0).await["state"], "completed");
    let attempt = ending().await;
    hold_ends(&attempt.tenant.database()).await;
    end(&attempt).await;
    let session = attempt.get("/v1/candidate-session", &attempt.token).await;
    assert_eq!(session.json()["state"], "completed", "{}", session.text());
}

/// kernel/deliveries#Creation repeated after the end
#[tokio::test]
async fn a_creation_repeated_after_the_end_returns_the_delivery_closed() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (client, database) = (&tenant.client, tenant.database());
    let import = client
        .import(&provatia_service_testing::content::files())
        .await;
    let ends_at = kernel_time(&database).await + Duration::from_mins(30);
    let request = json!({
        "test": import.json()["tests"][0]["id"],
        "test_version": 1,
        "ends_at": written(ends_at),
    });
    let create = async || {
        client
            .post_json("/v1/deliveries", &request, Some("k1"))
            .await
    };
    let created = create().await.created_id();
    // The request repeated applies the end.
    hold_ends(&database).await;
    pass_time(&database, Duration::from_mins(45)).await;

    let repeated = create().await;

    assert_eq!(repeated.json()["state"], "closed", "{}", repeated.text());
    assert_eq!(repeated.created_id(), created);
}

/// kernel/deliveries#Closing after the end
#[tokio::test]
async fn a_delivery_closed_on_request_after_its_end_was_closed_by_the_kernel() {
    let attempt = ending().await;
    hold_ends(&attempt.tenant.database()).await;
    end(&attempt).await;
    let client = &attempt.tenant.client;
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let closings = client
        .events("delivery.closed", |events| !events.is_empty())
        .await;
    assert_eq!(closings[0]["actor"]["kind"], "kernel", "{closings:?}");
}

/// The answer to `request`, and whether, before it, the request waited for
/// the session of the server process `holder`, whose transaction `release`
/// then ends.
async fn met(
    database: &PgPool,
    holder: i32,
    request: impl Future<Output = Checked>,
    release: impl AsyncFnOnce(Option<i32>),
) -> (Checked, bool) {
    let ended = AtomicBool::new(false);
    let (answer, waiting) = tokio::join!(
        async {
            let answer = request.await;
            ended.store(true, Ordering::SeqCst);
            answer
        },
        async {
            let waiting = waiting_for(database, holder, &ended).await;
            release(waiting).await;
            waiting
        },
    );
    (answer, waiting.is_some())
}

#[tokio::test]
async fn a_candidate_who_ends_the_attempt_as_the_delivery_s_end_is_applied_holds_up_neither() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    // The request below applies the end.
    hold_ends(&database).await;
    end(&attempt).await;
    // The request that applies the end holds the delivery, and waits to
    // make the attempt's deadline due, which a deadline not yet committed
    // holds up. No worker waits for that one, as it would for the table.
    let mut blocking = database.begin().await.expect("a transaction begins");
    sqlx::query(
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
         SELECT tenant_id, attempt_id, $1 FROM attempts",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(&mut *blocking)
    .await
    .expect("the deadline is recorded");
    let holder = server_process(&mut blocking).await;
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let mut ended = None;
    let (retrieved, waited) = met(&database, holder, client.get(&path), async |applying| {
        let applying = applying.expect("applying the end waits for the deadline");
        // The candidate's request holds the attempt, and waits for the
        // delivery.
        ended = Some(
            met(&database, applying, attempt.end(), async |_| {
                blocking
                    .rollback()
                    .await
                    .expect("the deadline is withdrawn");
            })
            .await,
        );
    })
    .await;
    assert!(waited);
    assert_eq!(retrieved.status, StatusCode::OK, "{}", retrieved.text());
    assert_eq!(retrieved.json()["state"], "closed");
    let (ended, waited) = ended.expect("the candidate's request is answered");
    assert!(waited, "the candidate's request waits for the delivery");
    assert_eq!(
        (ended.status, ended.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
    assert_eq!(observed(client, &attempt.id).await["state"], "completed");
    // The end made a deadline due for the attempt it found open.
    let left = poll(
        async || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM attempt_deadlines")
                .fetch_one(&database)
                .await
                .expect("the deadlines are counted")
        },
        |left| *left == 0,
    )
    .await;
    assert_eq!(left, 0, "no deadline is left for a completed attempt");
}

/// The first request after several moments, the end of a break, of a section's
/// time, or of the delivery, writes what each changes, one after another.
#[tokio::test]
async fn a_request_that_applies_several_moments_as_the_delivery_ends_holds_up_neither() {
    let files = timed_planets(
        r#"<qti-time-limits max-time="7200"/>"#,
        r#"<qti-time-limits max-time="600"/>"#,
    );
    let minute = Duration::from_mins(1);
    for (on_a_break, passed) in [
        (false, END_AFTER + minute),
        (true, END_AFTER + minute),
        (true, END_AFTER.saturating_sub(minute)),
    ] {
        let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
        let (client, database) = (&tenant.client, tenant.database());
        let ends_at = written(OffsetDateTime::now_utc() + END_AFTER);
        let members = json!({ "ends_at": ends_at, "break_seconds": 600 });
        let (_, delivery) = client.deliver_with(&files, &members).await;
        let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
        let (id, token) = client.start_attempt_with(&delivery, &start).await;
        let attempt = CandidateAttempt {
            tenant: client,
            delivery,
            id,
            token,
        };
        attempt.view().await;
        if on_a_break {
            let suspended = attempt.take_break("break-1").await;
            assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
        }
        // No worker applies what is due: the two requests below do.
        hold_ends(&database).await;
        sqlx::query("UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'")
            .execute(&database)
            .await
            .expect("the deadline is claimed");
        pass_time(&database, passed).await;
        // The candidate's request holds the deadline once it has written it.
        let mut blocking = hold_after_insertion(&database, "attempt_deadlines").await;
        let holder = server_process(&mut blocking).await;
        let state = format!("/v1/attempts/{}/state?wait=0", attempt.id);
        let path = format!("/v1/deliveries/{}", attempt.delivery);
        let mut retrieved = None;
        let request = attempt.get(&state, &attempt.token);
        let (followed, _) = met(&database, holder, request, async |applying| {
            let applying = applying.expect("the candidate's request writes the deadline");
            // The client's request applies the end, and waits for that one.
            pass_time(&database, 2 * minute).await;
            retrieved = Some(
                met(&database, applying, client.get(&path), async |_| {
                    blocking.rollback().await.expect("the trigger goes on");
                })
                .await,
            );
        })
        .await;
        assert_eq!(followed.status, StatusCode::OK, "{}", followed.text());
        let (retrieved, waited) = retrieved.expect("the client's request is answered");
        assert!(waited, "applying the end waits for the candidate's request");
        assert_eq!(retrieved.status, StatusCode::OK, "{}", retrieved.text());
        assert_eq!(retrieved.json()["state"], "closed");
        assert_eq!(observed(client, &attempt.id).await["state"], "completed");
    }
}

/// kernel/deliveries#Deliveries listed after an end
#[tokio::test]
async fn a_list_holds_a_delivery_as_closed_after_its_end_though_no_worker_has_closed_it() {
    let attempt = ending().await;
    let database = attempt.tenant.database();
    hold_ends(&database).await;
    end(&attempt).await;
    for (query, held) in [("", 1), ("?state=open", 0), ("?state=closed", 1)] {
        let path = format!("/v1/deliveries{query}");
        let listed = attempt.tenant.client.get(&path).await.json();
        let states: Vec<&Value> = listed["data"]
            .as_array()
            .expect("the deliveries")
            .iter()
            .map(|delivery| &delivery["state"])
            .collect();
        assert_eq!(states, vec!["closed"; held], "{path}");
    }
    let stored: String = sqlx::query_scalar("SELECT state FROM deliveries")
        .fetch_one(&database)
        .await
        .expect("the delivery is read");
    assert_eq!(stored, "open", "a list changes nothing");
}

/// kernel/attempts#End moved later as it passes
#[tokio::test]
async fn a_save_that_meets_the_move_of_an_end_as_it_passes_is_recorded() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let ends_at = written(OffsetDateTime::now_utc() + END_AFTER);
    let attempt = CandidateAttempt::start_ending_as(tenant, &ends_at).await;
    attempt.view().await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    let mut blocking = database.begin().await.expect("a transaction begins");
    let holder = server_process(&mut blocking).await;
    sqlx::query("SELECT FROM delivery_ends FOR UPDATE")
        .execute(&mut *blocking)
        .await
        .expect("the end is locked");
    let later = json!({ "ends_at": written(OffsetDateTime::now_utc() + 2 * END_AFTER) });
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let mut saved = None;
    let change = client.merge_patch(&path, &later);
    let (moved, _) = met(&database, holder, change, async |moving| {
        let moving = moving.expect("the change waits for the end, and holds the delivery");
        pass_time(&database, END_AFTER + Duration::from_mins(1)).await;
        let save = attempt.save("I1", "save-1", 0, "ChoiceB");
        saved = Some(
            met(&database, moving, save, async |_| {
                blocking.rollback().await.expect("the end is released");
            })
            .await,
        );
    })
    .await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let (saved, waited) = saved.expect("the save is answered");
    assert!(waited, "the save waits for the change");
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(observed(client, &attempt.id).await["state"], "in_progress");
}

/// kernel/attempts#Change under way at the end
#[tokio::test]
async fn an_attempt_changed_as_its_delivery_s_end_is_applied_is_completed_by_the_kernel() {
    let files = timed_planets("", r#"<qti-time-limits max-time="7200"/>"#);
    let ends_at = written(OffsetDateTime::now_utc() + END_AFTER);
    // A suspension takes the attempt's deadline away, and a grant moves it.
    for (change, body) in [
        ("suspension", json!({})),
        ("time", json!({ "unit": "S1", "seconds": 60 })),
    ] {
        let members = json!({ "ends_at": ends_at });
        let attempt = CandidateAttempt::start_of_package_delivered_with(&files, &members).await;
        attempt.view().await;
        let client = &attempt.tenant.client;
        let database = attempt.tenant.database();
        // Each change is in the trail before it writes the deadline.
        let mut blocking = hold_after_insertion(&database, "attempt_trail").await;
        let holder = server_process(&mut blocking).await;
        let path = format!("/v1/attempts/{}/{change}", attempt.id);
        let request = client.post_json(&path, &body, None);
        let (changed, waited) = met(&database, holder, request, async |_| {
            end(&attempt).await;
            let applied = delivery(client, &attempt.delivery).await;
            assert_eq!(applied["state"], "closed");
            blocking.rollback().await.expect("the trigger goes on");
        })
        .await;
        assert!(waited, "{change}");
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
        // Reading the attempt would complete it.
        let completed = client
            .events("attempt.completed", |events| !events.is_empty())
            .await;
        assert_eq!(completed.len(), 1, "{change}: {completed:?}");
    }
}

/// kernel/candidate-session#Seconds until the end
#[tokio::test]
async fn a_save_carries_the_seconds_until_the_delivery_s_end() {
    let end = (OffsetDateTime::now_utc() + Duration::from_mins(20))
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time");
    let attempt = CandidateAttempt::start_ending(&written(end)).await;
    attempt.view().await;
    let database = attempt.tenant.database();
    let sent = kernel_time(&database).await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    let received = kernel_time(&database).await;
    assert_eq!(saved.status, StatusCode::OK);
    assert_seconds_until(
        &saved.json()["seconds_until_delivery_end"],
        end,
        (sent, received),
    );
}

/// The planets, the first in a test part `P1` and the others in `P2`, each part
/// of which allows 30 minutes.
fn two_timed_parts() -> Vec<(String, Vec<u8>)> {
    let limits = r#"<qti-time-limits max-time="1800"/>"#;
    let mut files = provatia_service_testing::content::edited(
        "test.xml",
        r#"<qti-assessment-item-ref identifier="I2""#,
        &format!(
            r#"</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" navigation-mode="linear" submission-mode="individual">{limits}<qti-assessment-section identifier="S2" title="Moons" visible="true"><qti-assessment-item-ref identifier="I2""#
        ),
    );
    for (_, bytes) in files.iter_mut().filter(|(name, _)| name == "test.xml") {
        let test = String::from_utf8_lossy(bytes);
        let opening = r#"submission-mode="individual">"#;
        *bytes = test
            .replacen(opening, &format!("{opening}{limits}"), 1)
            .into_bytes();
    }
    files
}

/// kernel/candidate-session#End weeks after the time limits of the test parts
#[tokio::test]
async fn every_response_says_that_an_end_weeks_after_the_parts_time_does_not_come_first() {
    let end = OffsetDateTime::now_utc() + Duration::from_hours(31 * 24);
    let members = json!({ "ends_at": written(end) });
    let attempt =
        CandidateAttempt::start_of_package_delivered_with(&two_timed_parts(), &members).await;
    for response in [
        attempt.item().await.json(),
        attempt.save("I1", "save-1", 0, "ChoiceB").await.json(),
        attempt.follow(None, 0).await,
    ] {
        assert_eq!(response["delivery_end_comes_first"], false, "{response}");
    }
}

/// kernel/candidate-session#End before the last test part can end
#[tokio::test]
async fn time_granted_to_a_later_part_lets_the_delivery_s_end_come_first() {
    let end = OffsetDateTime::now_utc() + Duration::from_mins(65);
    let members = json!({ "ends_at": written(end) });
    let attempt =
        CandidateAttempt::start_of_package_delivered_with(&two_timed_parts(), &members).await;
    let begun = attempt.item().await.json();
    assert_eq!(begun["delivery_end_comes_first"], false, "{begun}");
    let granted = json!({ "unit": "P2", "seconds": 600 });
    let path = format!("/v1/attempts/{}/time", attempt.id);
    let answered = attempt.tenant.client.post_json(&path, &granted, None).await;
    assert_eq!(answered.status, StatusCode::OK, "{}", answered.text());
    let longer = attempt.follow(None, 0).await;
    assert_eq!(longer["delivery_end_comes_first"], true, "{longer}");
}

/// kernel/candidate-session#Suspension does not move the end
#[tokio::test]
async fn a_suspension_does_not_stop_the_seconds_until_the_end() {
    let end = (OffsetDateTime::now_utc() + Duration::from_mins(20))
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time");
    let attempt = CandidateAttempt::start_ending(&written(end)).await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    assert_eq!(
        intervene(client, &attempt.id, "suspension", None)
            .await
            .status,
        StatusCode::OK
    );
    let sent = kernel_time(&database).await;
    let suspended = attempt.follow(None, 0).await;
    let received = kernel_time(&database).await;
    assert_eq!(suspended["state"], "suspended");
    assert_seconds_until(
        &suspended["seconds_until_delivery_end"],
        end,
        (sent, received),
    );
    assert_eq!(
        intervene(client, &attempt.id, "resumption", None)
            .await
            .status,
        StatusCode::OK
    );
    let sent = kernel_time(&database).await;
    let resumed = attempt.follow(None, 0).await;
    let received = kernel_time(&database).await;
    assert_seconds_until(
        &resumed["seconds_until_delivery_end"],
        end,
        (sent, received),
    );
}

/// kernel/candidate-session#End moved while a request waits
#[tokio::test]
async fn an_end_moved_during_a_wait_reaches_the_next_response_and_ends_no_wait() {
    let end = OffsetDateTime::now_utc() + Duration::from_mins(30);
    let tenant = Tenant::logging_statements(&EVERY_SCOPE).await;
    let attempt = CandidateAttempt::start_ending_as(tenant, &written(end)).await;
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let later = (OffsetDateTime::now_utc() + Duration::from_mins(45))
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time");
    let started = Instant::now();
    let (waited, moved) = tokio::join!(attempt.follow(Some(seen), CHANGED_WAIT_SECONDS), async {
        attempt.state_read(2).await;
        attempt
            .tenant
            .client
            .merge_patch(
                &format!("/v1/deliveries/{}", attempt.delivery),
                &json!({ "ends_at": written(later) }),
            )
            .await
    });
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert!(
        started.elapsed() >= Duration::from_secs(CHANGED_WAIT_SECONDS),
        "the change of the end ended the wait"
    );
    assert_eq!(waited["version"], json!(seen));
    let database = attempt.tenant.database();
    let sent = kernel_time(&database).await;
    let next = attempt.follow(None, 0).await;
    let received = kernel_time(&database).await;
    assert_seconds_until(&next["seconds_until_delivery_end"], later, (sent, received));
}

/// kernel/candidate-session#Attempt completed at the end
#[tokio::test]
async fn a_request_waiting_at_the_end_returns_the_attempt_completed_by_it() {
    let attempt = ending().await;
    let seen = attempt.follow(None, 0).await["version"]
        .as_i64()
        .expect("the state has a version");
    let (waited, _) = tokio::join!(
        poll(
            async || attempt.follow(Some(seen), WAIT_SECONDS).await,
            |state| state["state"] == "completed",
        ),
        end(&attempt)
    );
    assert_eq!(waited["position_change"], "delivery_ended");
    assert!(
        waited.get("seconds_until_delivery_end").is_none(),
        "{waited}"
    );
}

/// kernel/deliveries#Delivery without an end
/// kernel/candidate-session#Delivery without an end
#[tokio::test]
async fn a_save_in_a_delivery_without_an_end_carries_no_time_until_one() {
    let attempt = started().await;
    let without = delivery(&attempt.tenant.client, &attempt.delivery).await;
    assert!(without.get("ends_at").is_none(), "{without}");
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    for member in ["seconds_until_delivery_end", "delivery_end_comes_first"] {
        assert!(saved.json().get(member).is_none(), "{member}");
    }
}
