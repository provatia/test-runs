//! The end of a delivery: given when the delivery is created or changed,
//! and applied at its time by the kernel's clock, which closes the
//! delivery and completes every attempt of it then open.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use provatia_service_testing::pass_time;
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
    end_now, hold_after_insertion, intervene, kernel_time, poll, server_process, waiting_for,
};

/// How long after its creation the delivery of a test ends that the test
/// has end by [`end_now`] or moves: longer than any test takes.
const END_AFTER: Duration = Duration::from_mins(30);

/// `time` written as RFC 3339 writes it, in UTC, to the microsecond, which
/// is as PostgreSQL keeps it; the clock of Linux gives nanoseconds.
fn written(time: OffsetDateTime) -> String {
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

/// The attempt `attempt` once it is completed, which the kernel does within
/// [`POLL_DEADLINE`] of its delivery's end.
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

/// Asserts that `seconds`, a response's seconds until the delivery's end,
/// is what remained until `ends_at` at some moment from `sent` to
/// `received`, to the millisecond.
fn assert_seconds_until(
    seconds: &Value,
    ends_at: OffsetDateTime,
    (sent, received): (OffsetDateTime, OffsetDateTime),
) {
    let seconds = seconds
        .as_f64()
        .expect("the seconds until the end are a number");
    let most = (ends_at - sent).as_seconds_f64() + 0.001;
    let least = (ends_at - received).as_seconds_f64() - 0.001;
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

/// kernel/deliveries#Attempts with no candidate connected
#[tokio::test]
async fn attempts_no_candidate_touches_are_completed_and_the_delivery_closed() {
    let idle = ending().await;
    let suspended = idle.start_for("candidate-5c1d").await;
    let client = &idle.tenant.client;
    let suspension = intervene(client, &suspended.id, "suspension", None).await;
    assert_eq!(suspension.status, StatusCode::OK, "{}", suspension.text());
    end(&idle).await;
    for attempt in [&idle.id, &suspended.id] {
        completed(client, attempt).await;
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
    let completions = client
        .events("attempt.completed", |events| events.len() >= 2)
        .await;
    assert_eq!(completions.len(), 2, "{completions:?}");
    assert_eq!(delivery(client, &idle.delivery).await["state"], "closed");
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

/// kernel/deliveries#Delivery without an end
#[tokio::test]
async fn an_attempt_of_a_delivery_without_an_end_continues() {
    let attempt = started().await;
    let client = &attempt.tenant.client;
    let retrieved = delivery(client, &attempt.delivery).await;
    assert!(retrieved.get("ends_at").is_none(), "{retrieved}");
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    assert_eq!(observed(client, &attempt.id).await["state"], "in_progress");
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
#[tokio::test]
async fn an_end_changed_to_the_past_is_refused() {
    let attempt = started().await;
    let client = &attempt.tenant.client;
    let past = written(OffsetDateTime::now_utc() - Duration::from_mins(1));
    let refused = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": past }),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "/ends_at");
    let unchanged = delivery(client, &attempt.delivery).await;
    assert!(unchanged.get("ends_at").is_none(), "{unchanged}");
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
#[tokio::test]
async fn a_delivery_carries_the_end_it_was_created_with() {
    let in_seconds = (OffsetDateTime::now_utc() + END_AFTER)
        .replace_nanosecond(0)
        .expect("a second starts at 0 nanoseconds");
    let ends_at = written(in_seconds);
    let attempt = CandidateAttempt::start_ending(&ends_at).await;
    let client = &attempt.tenant.client;
    assert_eq!(
        delivery(client, &attempt.delivery).await["ends_at"],
        json!(ends_at)
    );
    let listed = client
        .get(&format!(
            "/v1/deliveries?test={}",
            delivery(client, &attempt.delivery).await["test"]
                .as_str()
                .expect("a delivery names its test")
        ))
        .await
        .json();
    assert_eq!(listed["data"][0]["ends_at"], json!(ends_at));
}

/// kernel/deliveries#End moved later
#[tokio::test]
async fn an_attempt_continues_past_an_end_moved_later() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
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
    completed(client, &attempt.id).await;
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

#[tokio::test]
async fn an_end_moved_as_a_list_applies_it_holds_up_neither() {
    let attempt = ending().await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    let mut blocking = database.begin().await.expect("a transaction begins");
    let holder = server_process(&mut blocking).await;
    sqlx::query("SELECT FROM deliveries WHERE delivery_id = $1 FOR UPDATE")
        .bind(delivery_uuid(&attempt.delivery))
        .execute(&mut *blocking)
        .await
        .expect("the delivery is locked");
    let later = written(OffsetDateTime::now_utc() + 2 * END_AFTER);
    let path = format!("/v1/deliveries/{}", attempt.delivery);
    let body = json!({ "ends_at": later });
    let mut listed = None;
    let change = client.merge_patch(&path, &body);
    let (moved, waited) = met(&database, holder, change, async |moving| {
        let moving = moving.expect("the change waits for the delivery");
        // The end is due and no worker applies it, so that the list does.
        sqlx::query(
            "UPDATE delivery_ends SET due_at = now(), claimed_until = now() + interval '1 hour'",
        )
        .execute(&database)
        .await
        .expect("the end is due");
        listed = Some(
            met(
                &database,
                moving,
                client.get("/v1/deliveries"),
                async |_| blocking.rollback().await.expect("the delivery is released"),
            )
            .await,
        );
    })
    .await;
    assert!(waited);
    let (listed, waited) = listed.expect("the list is answered");
    assert!(waited, "the list waits behind the change");
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text());
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    let moved = delivery(client, &attempt.delivery).await;
    assert_eq!(
        (&moved["state"], &moved["ends_at"]),
        (&json!("open"), &json!(later))
    );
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

/// kernel/candidate-session#Delivery without an end
#[tokio::test]
async fn a_save_in_a_delivery_without_an_end_carries_no_time_until_one() {
    let attempt = started().await;
    attempt.view().await;
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK);
    assert!(saved.json().get("seconds_until_delivery_end").is_none());
}
