//! The breaks a candidate takes by themselves, where the attempt's PNP
//! document grants them: what a break stops and keeps, what ends it, and
//! what the kernel records of it.

use std::time::Duration;

use provatia_service_testing::database_now;
use provatia_test_cat_engine::{Operation, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::support::adaptive::{adaptive_attempt, adaptive_section, answer_and_move, presented};
use crate::support::documents::timed_planets;
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Checked, Tenant, TenantClient, WAIT_SECONDS, attempt_uuid, choice,
    end_now, intervene, pass_time, poll, seconds_left, without_status,
};

/// A PNP document whose `environment` gives `breaks` as `breaks`.
pub(crate) fn pnp_document(breaks: bool) -> String {
    format!(
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
  <environment><breaks>{breaks}</breaks></environment>
</access-for-all-pnp>"#
    )
}

/// The planets package, its test allowing 30 minutes and its section 10.
fn timed() -> Vec<(String, Vec<u8>)> {
    timed_planets(
        r#"<qti-time-limits max-time="1800"/>"#,
        r#"<qti-time-limits max-time="600"/>"#,
    )
}

/// An attempt of [`timed`] whose candidate is granted breaks, in a delivery
/// created with `members` besides its test, by `client`.
pub(crate) async fn granted_by<'c>(
    client: &'c TenantClient,
    members: &Value,
) -> CandidateAttempt<&'c TenantClient> {
    let (_, delivery) = client.deliver_with(&timed(), members).await;
    let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
    let (id, token) = client.start_attempt_with(&delivery, &start).await;
    CandidateAttempt {
        tenant: client,
        delivery,
        id,
        token,
    }
}

/// `answer`, which must succeed.
fn accepted(answer: &Checked) -> Value {
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    answer.json()
}

/// Fails unless `answer` refuses with `status` and `code`.
fn assert_refused(answer: &Checked, status: StatusCode, code: &str) {
    assert_eq!(
        (answer.status, answer.code()),
        (status, json!(code)),
        "{}",
        answer.text()
    );
}

/// The entries of the trail of `attempt` that suspend or resume it, each its
/// kind, the kind of its actor, its item, and its reason.
async fn interruptions(client: &TenantClient, attempt: &str) -> Vec<Value> {
    let trail = client
        .get(&format!("/v1/attempts/{attempt}/trail?limit=100"))
        .await
        .json();
    trail["data"]
        .as_array()
        .expect("the trail is a list")
        .iter()
        .filter(|entry| entry["kind"] == "suspended" || entry["kind"] == "resumed")
        .map(|entry| {
            json!([
                entry["kind"],
                entry["actor"]["kind"],
                entry["item"],
                entry["reason"]
            ])
        })
        .collect()
}

/// The seconds of breaks left that `state`, an attempt's state, carries.
fn breaks_left(state: &Value) -> f64 {
    state["breaks"]["seconds_left"]
        .as_f64()
        .unwrap_or_else(|| panic!("{state} carries the seconds of breaks left"))
}

/// kernel/breaks#Break and return
/// kernel/breaks#Item requested during a break
/// kernel/breaks#Section and test
#[tokio::test]
async fn a_break_stops_the_time_and_leaves_every_response_attempt_and_the_place() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    for (item, response) in [("I1", "ChoiceB"), ("I2", "ChoiceC"), ("I3", "ChoiceA")] {
        attempt.view().await;
        let saved = attempt
            .save(item, &format!("save-{item}"), 0, response)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        if item != "I3" {
            accepted(&attempt.move_from(item, "next").await);
        }
    }
    let before = attempt.view().await;

    let on_break = accepted(&attempt.take_break("break-1").await);
    assert_eq!(
        (&on_break["state"], &on_break["breaks"]),
        (&json!("suspended"), &json!({ "current": "break-1" })),
        "the delivery states no limit"
    );
    let observed = tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await
        .json();
    assert_eq!(observed["suspension_reason"], "break");
    assert_eq!(observed["break"].get("seconds_left"), None);
    let started = OffsetDateTime::parse(
        observed["break"]["started_at"]
            .as_str()
            .expect("the break has a start"),
        &time::format_description::well_known::Rfc3339,
    )
    .expect("an RFC 3339 time");
    let database = tenant.database();
    assert!((database_now(&database).await - started) < time::Duration::minutes(1));
    for refused in [
        attempt.item().await,
        attempt.save("I1", "late", 0, "ChoiceB").await,
    ] {
        assert_refused(&refused, StatusCode::CONFLICT, "attempt_suspended");
    }

    pass_time(&database, Duration::from_hours(1)).await;
    let later = attempt.follow(None, 0).await;
    for unit in ["planets", "S1"] {
        assert_eq!(
            seconds_left(&later, unit),
            seconds_left(&on_break, unit),
            "the time of {unit} stands still"
        );
    }
    let returning = database_now(&database).await;
    let returned = accepted(&attempt.return_from("break-1").await);
    let since = (database_now(&database).await - returning).as_seconds_f64();
    assert_eq!(
        (
            &returned["state"],
            &returned["position"],
            &returned["breaks"]
        ),
        (&json!("in_progress"), &json!("I3"), &json!({}))
    );
    for unit in ["planets", "S1"] {
        let passed = seconds_left(&on_break, unit) - seconds_left(&returned, unit);
        assert!(
            (0.0..=since + 0.001).contains(&passed),
            "{passed} s of {unit} passed in {since} s"
        );
    }
    let mut after = without_status(attempt.view().await);
    let mut before = without_status(before);
    // The assets' URLs may be of another window.
    for view in [&mut after, &mut before] {
        let view = view.as_object_mut().expect("a view");
        view.retain(|member, _| member != "markup" && member != "asset_urls_valid_seconds");
    }
    assert_eq!(after, before);
    for (item, response) in [("I1", "ChoiceB"), ("I2", "ChoiceC")] {
        let at = attempt.view().await["position"].clone();
        accepted(
            &attempt
                .move_to(at.as_str().expect("a position"), item)
                .await,
        );
        assert_eq!(attempt.view().await["responses"], choice(response));
    }
}

/// kernel/breaks#Break while a stage is awaited
#[tokio::test]
async fn a_candidate_back_from_a_break_continues_at_the_stage_that_arrived_during_it() {
    let engine = TestCatEngine::start().await;
    let sections = [adaptive_section(
        "S1",
        engine.url().as_str(),
        &["Q1", "Q2", "Q3"],
    )];
    let document = pnp_document(true);
    let attempt = adaptive_attempt(&[&engine], &sections, Some(&document)).await;
    presented(&attempt, None).await;
    engine.hold(Operation::SubmitResults);
    answer_and_move(&attempt, "Q1").await;
    let on_break = accepted(&attempt.take_break("break-1").await);
    assert_eq!(
        (&on_break["state"], &on_break["awaiting_stage"]),
        (&json!("suspended"), &json!(true))
    );
    engine.release(Operation::SubmitResults);
    let arrived = attempt
        .follow(on_break["version"].as_i64(), WAIT_SECONDS)
        .await;
    assert_eq!(
        (&arrived["state"], &arrived["awaiting_stage"]),
        (&json!("suspended"), &json!(false))
    );
    let returned = accepted(&attempt.return_from("break-1").await);
    assert_eq!(
        (&returned["state"], &returned["position"]),
        (&json!("in_progress"), &json!("Q2"))
    );
    let submissions = engine.received_for(Operation::SubmitResults);
    assert_eq!(submissions.len(), 1);
    assert!(
        !submissions[0].body.to_string().contains("break"),
        "the engine is told nothing of the break"
    );
}

/// kernel/breaks#PNP document without breaks
/// kernel/breaks#Candidate without breaks
#[tokio::test]
async fn a_break_that_the_pnp_document_does_not_grant_is_refused_and_not_told_of() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let (_, delivery) = tenant.client.deliver(&timed()).await;
    for (candidate, document) in [
        ("candidate-1", None),
        ("candidate-2", Some(pnp_document(false))),
    ] {
        let mut start = json!({ "candidate": candidate });
        if let Some(document) = document {
            start["pnp_document"] = json!(document);
        }
        let (id, token) = tenant.client.start_attempt_with(&delivery, &start).await;
        let attempt = CandidateAttempt {
            tenant: &tenant.client,
            delivery: delivery.clone(),
            id,
            token,
        };
        let before = attempt.follow(None, 0).await;
        assert_refused(
            &attempt.take_break("break-1").await,
            StatusCode::FORBIDDEN,
            "breaks_not_granted",
        );
        let after = attempt.follow(None, 0).await;
        assert_eq!(
            (&after["state"], &after["version"]),
            (&json!("in_progress"), &before["version"])
        );
        assert!(seconds_left(&after, "planets") < seconds_left(&before, "planets"));
        assert_eq!(after.get("breaks"), None, "{after}");
        assert_eq!(attempt.view().await.get("breaks"), None);
    }
}

/// kernel/breaks#Time of breaks left
/// kernel/breaks#Sum of several breaks
#[tokio::test]
async fn the_breaks_of_an_attempt_add_up_to_the_limit_of_its_delivery() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 600 })).await;
    for (save, minutes, left) in [("break-1", 4, 360.0), ("break-2", 5, 60.0)] {
        accepted(&attempt.take_break(save).await);
        pass_time(&tenant.database(), Duration::from_mins(minutes)).await;
        let on_break = attempt.follow(None, 0).await;
        let returned = accepted(&attempt.return_from(save).await);
        for state in [on_break, returned.clone(), attempt.follow(None, 0).await] {
            assert!(
                (left - 30.0..=left).contains(&breaks_left(&state)),
                "{left} s of breaks are left, but for the time of the requests: {state}"
            );
        }
        assert_eq!(returned["state"], "in_progress");
    }
    let left = breaks_left(&attempt.follow(None, 0).await);
    accepted(&attempt.take_break("break-3").await);
    let ends_after: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM deadline.due_at - attempt.break_started_at)::float8
         FROM attempt_deadlines deadline JOIN attempts attempt USING (attempt_id)",
    )
    .fetch_one(&tenant.database())
    .await
    .expect("the third break has a deadline");
    assert!(
        (ends_after - left).abs() < 0.002,
        "the third break ends after {ends_after} s, with {left} s left"
    );
}

/// kernel/breaks#Return in another browser
#[tokio::test]
async fn a_candidate_returns_from_a_break_with_another_token() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    accepted(&attempt.take_break("break-1").await);
    let issued = tenant.client.issue_token_revoking(&attempt.id).await;
    let token = issued.json()["token"].as_str().expect("a token").to_owned();
    let elsewhere = attempt.with_token(token);
    let state = elsewhere.follow(None, 0).await;
    let current = state["breaks"]["current"]
        .as_str()
        .expect("the state names the break");
    let returned = accepted(&elsewhere.return_from(current).await);
    assert_eq!(
        (&returned["state"], &returned["position"]),
        (&json!("in_progress"), &json!("I1"))
    );
}

/// kernel/breaks#Suspended by a client
/// kernel/breaks#Suspended during a break
#[tokio::test]
async fn a_client_that_suspends_an_attempt_on_a_break_takes_the_suspension_over() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 600 })).await;
    let on_break = accepted(&attempt.take_break("break-1").await);
    pass_time(&tenant.database(), Duration::from_mins(2)).await;
    let (waited, suspended) = tokio::join!(
        attempt.follow(on_break["version"].as_i64(), WAIT_SECONDS),
        intervene(&tenant.client, &attempt.id, "suspension", None)
    );
    let suspended = accepted(&suspended);
    assert_eq!(suspended["state"], "suspended");
    assert_eq!(
        (
            suspended.get("suspension_reason"),
            suspended.get("break"),
            waited["breaks"].get("current")
        ),
        (None, None, None),
        "the waiting candidate learns that the break is over"
    );
    for refused in [
        attempt.return_from("break-1").await,
        attempt.take_break("break-2").await,
    ] {
        assert_refused(&refused, StatusCode::CONFLICT, "attempt_suspended");
    }
    let deadlines: i64 = sqlx::query_scalar("SELECT count(*) FROM attempt_deadlines")
        .fetch_one(&tenant.database())
        .await
        .expect("the deadlines are counted");
    assert_eq!(
        deadlines, 0,
        "no limit resumes what the client holds suspended"
    );
    accepted(&intervene(&tenant.client, &attempt.id, "resumption", None).await);
    let resumed = attempt.follow(None, 0).await;
    assert_eq!(resumed["state"], "in_progress");
    assert!(
        (450.0..=480.0).contains(&breaks_left(&resumed)),
        "{resumed}"
    );
    assert_eq!(
        interruptions(&tenant.client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["suspended", "credential", null, null]),
            json!(["resumed", "credential", null, null]),
        ]
    );
}

/// Resumes `attempt` as a client that keeps its candidate's break, with the
/// idempotency key `key` when given.
async fn resume_keeping_break(client: &TenantClient, attempt: &str, key: Option<&str>) -> Checked {
    let path = format!("/v1/attempts/{attempt}/resumption");
    let body = json!({ "keeps_break": true });
    client.post_json(&path, &body, key).await
}

/// kernel/breaks#Break given back after a suspension
#[tokio::test]
async fn a_client_gives_back_the_break_that_its_suspension_took_over() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let client = &tenant.client;
    let attempt = granted_by(client, &json!({ "break_seconds": 600 })).await;
    attempt.view().await;
    let on_break = accepted(&attempt.take_break("break-1").await);
    pass_time(&tenant.database(), Duration::from_mins(2)).await;
    let suspended = accepted(&intervene(client, &attempt.id, "suspension", None).await);
    assert_eq!(suspended["break_held"], true);
    let again = intervene(client, &attempt.id, "suspension", None).await;
    assert_refused(&again, StatusCode::CONFLICT, "attempt_suspended");
    accepted(&attempt.save("I1", "save-0", 0, "ChoiceA").await);
    pass_time(&tenant.database(), Duration::from_mins(10)).await;

    let held = attempt.follow(None, 0).await;
    let (waited, given_back) = tokio::join!(
        attempt.follow(held["version"].as_i64(), WAIT_SECONDS),
        resume_keeping_break(client, &attempt.id, Some("resume-1"))
    );
    let given_back = accepted(&given_back);
    assert_eq!(
        ["state", "suspension_reason", "break_held"].map(|name| given_back[name].clone()),
        [json!("suspended"), json!("break"), json!(false)]
    );
    assert_eq!(
        (&waited["state"], &waited["breaks"]["current"]),
        (&json!("suspended"), &json!("break-1")),
        "the waiting candidate learns that they are on their break again"
    );
    let left = breaks_left(&waited);
    assert!((450.0..=480.0).contains(&left), "{waited}");
    assert_eq!(
        seconds_left(&waited, "planets"),
        seconds_left(&on_break, "planets"),
        "no time of the test passed"
    );
    accepted(&resume_keeping_break(client, &attempt.id, Some("resume-1")).await);
    let other = resume_keeping_break(client, &attempt.id, None).await;
    assert_refused(&other, StatusCode::CONFLICT, "attempt_not_suspended");
    assert_eq!(
        attempt.follow(None, 0).await["version"],
        waited["version"],
        "neither the repeat nor another such resumption ends the break"
    );
    // As in any break, and unlike in the pause before it.
    let saved = attempt.save("I1", "save-1", 1, "ChoiceB").await;
    assert_refused(&saved, StatusCode::CONFLICT, "attempt_suspended");

    pass_time(&tenant.database(), Duration::from_mins(3)).await;
    accepted(&intervene(client, &attempt.id, "suspension", None).await);
    pass_time(&tenant.database(), Duration::from_mins(10)).await;
    accepted(&resume_keeping_break(client, &attempt.id, None).await);
    let left = breaks_left(&attempt.follow(None, 0).await);
    assert!(
        (270.0..=300.0).contains(&left),
        "{left} s are left once it is given back a second time"
    );

    let returned = accepted(&attempt.return_from("break-1").await);
    assert_eq!(returned["state"], "in_progress");
    assert_eq!(
        interruptions(client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["suspended", "credential", null, null]),
            json!(["suspended", "credential", "I1", "break"]),
            json!(["suspended", "credential", null, null]),
            json!(["suspended", "credential", "I1", "break"]),
            json!(["resumed", "candidate", null, "break"]),
        ]
    );
}

/// kernel/breaks#Break taken over and given back out of order
#[tokio::test]
async fn a_break_is_taken_over_and_given_back_as_the_last_asked_for_says() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let client = &tenant.client;
    let attempt = granted_by(client, &json!({ "break_seconds": 600 })).await;
    attempt.view().await;
    let ask = async |action: &str, order: i64| {
        let path = format!("/v1/attempts/{}/{action}", attempt.id);
        let mut body = json!({ "order": order });
        if action == "resumption" {
            body["keeps_break"] = json!(true);
        }
        client.post_json(&path, &body, None).await
    };
    let breaks = async || {
        let read = client.get(&format!("/v1/attempts/{}", attempt.id)).await;
        let read = accepted(&read);
        (
            read["suspension_reason"].clone(),
            read["break_held"].clone(),
        )
    };
    let (on_break, held) = ((json!("break"), json!(false)), (json!(null), json!(true)));
    accepted(&attempt.take_break("break-1").await);

    // A resumption that keeps the break, and the suspension before it.
    let keeps = ask("resumption", 2).await;
    assert_refused(&keeps, StatusCode::CONFLICT, "attempt_not_suspended");
    let late = ask("suspension", 1).await;
    assert_refused(&late, StatusCode::CONFLICT, "stale_order");
    assert_eq!(breaks().await, on_break);

    // A suspension that takes it over, and the resumption before it.
    accepted(&ask("suspension", 4).await);
    let late = ask("resumption", 3).await;
    assert_refused(&late, StatusCode::CONFLICT, "stale_order");
    assert_eq!(breaks().await, held);

    accepted(&ask("resumption", 5).await);
    assert_eq!(breaks().await, on_break);
}

/// kernel/breaks#Break given back that reaches its limit
#[tokio::test]
async fn a_break_given_back_ends_once_the_time_of_breaks_is_used_up() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let client = &tenant.client;
    let attempt = granted_by(client, &json!({ "break_seconds": 600 })).await;
    let on_break = accepted(&attempt.take_break("break-1").await);
    pass_time(&tenant.database(), Duration::from_mins(2)).await;
    accepted(&intervene(client, &attempt.id, "suspension", None).await);
    pass_time(&tenant.database(), Duration::from_mins(30)).await;
    accepted(&resume_keeping_break(client, &attempt.id, None).await);
    pass_time(&tenant.database(), Duration::from_mins(9)).await;

    let resumed = attempt.follow(None, 0).await;
    assert_eq!(resumed["state"], "in_progress");
    assert_eq!(breaks_left(&resumed), 0.0);
    let passed = seconds_left(&on_break, "planets") - seconds_left(&resumed, "planets");
    assert!(
        (30.0..=90.0).contains(&passed),
        "{passed} s of the test passed: those since the limit"
    );
}

/// An attempt that no break was taken over in goes on, and so does one that a
/// client resumes without keeping its break.
#[tokio::test]
async fn a_resumption_has_an_attempt_go_on_unless_it_keeps_a_break() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let client = &tenant.client;
    let attempt = granted_by(client, &json!({})).await;
    let suspend = async || accepted(&intervene(client, &attempt.id, "suspension", None).await);
    assert_eq!(suspend().await["break_held"], false);
    let resumed = accepted(&resume_keeping_break(client, &attempt.id, None).await);
    assert_eq!(resumed["state"], "in_progress");

    accepted(&attempt.take_break("break-1").await);
    suspend().await;
    let resumed = accepted(&intervene(client, &attempt.id, "resumption", None).await);
    assert_eq!(
        (&resumed["state"], &resumed["break_held"]),
        (&json!("in_progress"), &json!(false))
    );
    // The break that ended is none to give back.
    suspend().await;
    let resumed = accepted(&resume_keeping_break(client, &attempt.id, None).await);
    assert_eq!(resumed["state"], "in_progress");
}

/// kernel/breaks#End of the delivery while a client holds a break
#[tokio::test]
async fn an_attempt_whose_break_a_client_holds_is_completed_at_the_end_of_its_delivery() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let client = &tenant.client;
    let database = tenant.database();
    let ends_at = database_now(&database).await + Duration::from_mins(30);
    let written = ends_at
        .format(&time::format_description::well_known::Rfc3339)
        .expect("a time is written as RFC 3339");
    let attempt = granted_by(client, &json!({ "ends_at": written })).await;
    accepted(&attempt.take_break("break-1").await);
    accepted(&intervene(client, &attempt.id, "suspension", None).await);
    end_now(&database, &attempt.delivery).await;
    let refused = resume_keeping_break(client, &attempt.id, None).await;
    assert_refused(&refused, StatusCode::CONFLICT, "attempt_not_in_progress");
    assert_eq!(attempt.follow(None, 0).await["state"], "completed");
}

/// kernel/breaks#Break ended by a client
#[tokio::test]
async fn a_client_that_resumes_an_attempt_on_a_break_ends_the_break() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    accepted(&attempt.take_break("break-1").await);
    let resumed = accepted(&intervene(&tenant.client, &attempt.id, "resumption", None).await);
    assert_eq!(resumed["state"], "in_progress");
    let state = attempt.follow(None, 0).await;
    assert_eq!(state["breaks"], json!({}));
    let later = poll(
        async || attempt.follow(None, 0).await,
        |later| seconds_left(later, "planets") < seconds_left(&state, "planets"),
    )
    .await;
    assert!(seconds_left(&later, "planets") < seconds_left(&state, "planets"));
    assert_eq!(
        interruptions(&tenant.client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["resumed", "credential", null, "break"]),
        ]
    );
}

/// A termination completes an attempt on a break with the responses
/// recorded.
#[tokio::test]
async fn an_attempt_terminated_on_a_break_holds_the_responses_recorded() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 600 })).await;
    attempt.view().await;
    accepted(&attempt.save("I1", "save-1", 0, "ChoiceB").await);
    accepted(&attempt.take_break("break-1").await);
    let terminated = accepted(&intervene(&tenant.client, &attempt.id, "termination", None).await);
    assert_eq!(
        (&terminated["state"], terminated.get("break")),
        (&json!("completed"), None)
    );
    let result = tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(result["items"][0]["responses"], choice("ChoiceB"));
    assert_refused(
        &attempt.return_from("break-1").await,
        StatusCode::CONFLICT,
        "attempt_not_in_progress",
    );
    assert_refused(
        &attempt.take_break("break-2").await,
        StatusCode::CONFLICT,
        "attempt_not_in_progress",
    );
}

/// kernel/breaks#Break that reached its limit
/// kernel/breaks#Limit reached while away
#[tokio::test]
async fn a_break_ends_at_its_limit_while_nobody_asks_and_no_further_one_starts() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 600 })).await;
    let on_break = accepted(&attempt.take_break("break-1").await);
    let observed = tenant
        .client
        .get(&format!("/v1/attempts/{}", attempt.id))
        .await
        .json();
    assert!(
        observed["break"]["seconds_left"]
            .as_f64()
            .is_some_and(|left| (570.0..=600.0).contains(&left)),
        "{observed}"
    );
    pass_time(&tenant.database(), Duration::from_mins(15)).await;
    let state = poll(
        async || {
            sqlx::query_scalar::<_, String>("SELECT state FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&attempt.id))
                .fetch_one(&tenant.database())
                .await
                .expect("the attempt is read")
        },
        |state| state == "in_progress",
    )
    .await;
    assert_eq!(state, "in_progress", "the kernel resumes it by itself");
    assert_eq!(
        interruptions(&tenant.client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["resumed", "kernel", null, "break"]),
        ]
    );
    let lasted: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM max(occurred_at) - min(occurred_at))::float8
         FROM attempt_trail WHERE kind IN ('suspended', 'resumed')",
    )
    .fetch_one(&tenant.database())
    .await
    .expect("the trail is read");
    assert!(
        (lasted - 600.0).abs() < 0.002,
        "the break ends at its limit, whenever the kernel looks: after {lasted} s"
    );
    let resumed = attempt.follow(None, 0).await;
    assert_eq!(breaks_left(&resumed), 0.0);
    let passed = seconds_left(&on_break, "planets") - seconds_left(&resumed, "planets");
    assert!(
        (300.0..=330.0).contains(&passed),
        "{passed} s of the test passed, not those since the limit"
    );
    assert!(resumed["version"].as_i64() > on_break["version"].as_i64());
    assert_eq!(
        (&on_break["position_change"], &resumed["position_change"]),
        (&json!("started"), &json!("started")),
        "the end of a break changes no position"
    );
    // The return the candidate sends as the limit is reached changes nothing.
    assert_eq!(
        accepted(&attempt.return_from("break-1").await)["version"],
        resumed["version"]
    );
    assert_refused(
        &attempt.take_break("break-2").await,
        StatusCode::CONFLICT,
        "breaks_used_up",
    );
    let events = tenant
        .client
        .events("attempt.suspended,attempt.resumed", |events| {
            events.len() == 2
        })
        .await;
    let recorded: Vec<Value> = events
        .iter()
        .map(|event| {
            json!([
                event["type"],
                event["actor"]["kind"],
                event["state"]["reason"]
            ])
        })
        .collect();
    assert_eq!(
        recorded,
        [
            json!(["attempt.suspended", "candidate", "break"]),
            json!(["attempt.resumed", "kernel", "break"]),
        ]
    );
}

/// An attempt whose break reached its limit, and whose time then ran out,
/// before the kernel looked, is completed.
#[tokio::test]
async fn an_attempt_whose_time_ran_out_after_the_limit_of_a_break_is_completed() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (_, delivery) = tenant
        .client
        .deliver_with(&timed(), &json!({ "break_seconds": 600 }))
        .await;
    let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
    let (id, token) = tenant.client.start_attempt_with(&delivery, &start).await;
    let attempt = CandidateAttempt {
        tenant: &tenant.client,
        delivery,
        id,
        token,
    };
    accepted(&attempt.take_break("break-1").await);
    // The deadline is held, as by an instance that stopped while it held it.
    sqlx::query("UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'")
        .execute(&tenant.database())
        .await
        .expect("the deadline is held");
    pass_time(&tenant.database(), Duration::from_mins(45)).await;
    let state = attempt.follow(None, 0).await;
    assert_eq!(
        (&state["state"], &state["position_change"]),
        (&json!("completed"), &json!("time_limit_elapsed"))
    );
    assert_eq!(
        interruptions(&tenant.client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["resumed", "kernel", null, "break"]),
        ]
    );
}

/// kernel/deliveries#Limit of 0
#[tokio::test]
async fn a_delivery_whose_limit_is_0_allows_no_break() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 0 })).await;
    assert_eq!(breaks_left(&attempt.follow(None, 0).await), 0.0);
    assert_refused(
        &attempt.take_break("break-1").await,
        StatusCode::CONFLICT,
        "breaks_used_up",
    );
    assert_eq!(attempt.follow(None, 0).await["state"], "in_progress");
}

/// kernel/breaks#End of the delivery during a break
#[tokio::test]
async fn an_attempt_on_a_break_at_the_end_of_its_delivery_is_completed_then() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let database = tenant.database();
    let ends_at = database_now(&database).await + Duration::from_mins(30);
    let written = ends_at
        .format(&time::format_description::well_known::Rfc3339)
        .expect("a time is written as RFC 3339");
    let members = json!({ "ends_at": written, "break_seconds": 600 });
    let attempt = granted_by(&tenant.client, &members).await;
    attempt.view().await;
    accepted(&attempt.save("I1", "save-1", 0, "ChoiceB").await);
    accepted(&attempt.take_break("break-1").await);
    let left = async || (ends_at - database_now(&database).await).as_seconds_f64();
    let before = left().await;
    let state = attempt.follow(None, 0).await;
    let after = left().await;
    let until = state["seconds_until_delivery_end"]
        .as_f64()
        .expect("the state carries the seconds until the end");
    assert!(
        (after - 0.001..=before + 0.001).contains(&until),
        "{until} s until the end, of which {before} were left before the request and {after} after"
    );
    end_now(&database, &attempt.delivery).await;
    let ended = attempt.follow(None, 0).await;
    assert_eq!(
        (&ended["state"], &ended["position_change"]),
        (&json!("completed"), &json!("delivery_ended"))
    );
    let result = tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    assert_eq!(result["items"][0]["responses"], choice("ChoiceB"));
}

/// kernel/breaks#Break asked for twice
/// kernel/breaks#Request that arrives after the return
/// kernel/breaks#Request of another tab that arrives after the return
/// kernel/breaks#Return that arrives late
#[tokio::test]
async fn a_repeated_or_late_request_neither_starts_a_break_nor_ends_one() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    let first = accepted(&attempt.take_break("break-1").await);
    let second = accepted(&attempt.take_break("break-1").await);
    // From another tab, whose request the break already answers.
    let other = accepted(&attempt.take_break("break-other").await);
    for state in [&second, &other] {
        assert_eq!(
            (&state["state"], &state["version"], &state["breaks"]),
            (&first["state"], &first["version"], &first["breaks"])
        );
    }
    assert_eq!(interruptions(&tenant.client, &attempt.id).await.len(), 1);

    let returned = accepted(&attempt.return_from("break-1").await);
    for save in ["break-1", "break-other"] {
        let late = accepted(&attempt.take_break(save).await);
        assert_eq!(
            (&late["state"], &late["version"]),
            (&json!("in_progress"), &returned["version"]),
            "a late copy of {save} starts no second break"
        );
    }
    accepted(&attempt.take_break("break-2").await);
    let late = accepted(&attempt.return_from("break-1").await);
    assert_eq!(
        (&late["state"], &late["breaks"]["current"]),
        (&json!("suspended"), &json!("break-2")),
        "a late copy ends no later break"
    );
    assert_eq!(interruptions(&tenant.client, &attempt.id).await.len(), 3);
}

/// kernel/breaks#Two tabs
#[tokio::test]
async fn two_tabs_that_ask_at_once_start_one_break_and_end_it_once() {
    let tenant = Tenant::new(&EVERY_SCOPE).await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    let (one, two) = tokio::join!(attempt.take_break("tab-1"), attempt.take_break("tab-2"));
    let (one, two) = (accepted(&one), accepted(&two));
    assert_eq!(one["breaks"], two["breaks"], "one break is started");
    let current = one["breaks"]["current"].as_str().expect("a break");
    let (one, two) = tokio::join!(attempt.return_from(current), attempt.return_from(current));
    for returned in [one, two] {
        assert_eq!(accepted(&returned)["state"], "in_progress");
    }
    assert_eq!(
        interruptions(&tenant.client, &attempt.id).await,
        [
            json!(["suspended", "candidate", "I1", "break"]),
            json!(["resumed", "candidate", null, "break"]),
        ]
    );
}

/// kernel/breaks#Result after a break
#[tokio::test]
async fn the_result_of_an_attempt_says_nothing_of_a_break() {
    /// How long the break lasts: longer than the whole test may take.
    const BREAK: Duration = Duration::from_hours(1);
    let document = pnp_document(true);
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({})).await;
    let other = {
        let start = json!({ "candidate": "candidate-other", "pnp_document": document });
        let (id, token) = tenant
            .client
            .start_attempt_with(&attempt.delivery, &start)
            .await;
        CandidateAttempt {
            tenant: &tenant.client,
            delivery: attempt.delivery.clone(),
            id,
            token,
        }
    };
    let mut results = Vec::new();
    // The one without a break ends first, since the hour passes for both.
    for (attempt, breaks) in [(&other, false), (&attempt, true)] {
        attempt.view().await;
        accepted(&attempt.save("I1", "save-1", 0, "ChoiceB").await);
        if breaks {
            accepted(&attempt.take_break("break-1").await);
            pass_time(&tenant.database(), BREAK).await;
            accepted(&attempt.return_from("break-1").await);
        }
        accepted(&attempt.end().await);
        let mut result = tenant
            .client
            .get(&format!("/v1/attempts/{}/result", attempt.id))
            .await
            .json();
        let members = result.as_object_mut().expect("a result");
        assert_eq!(members.remove("pnp_document"), Some(json!(document)));
        assert!(!result.to_string().contains("break"), "{result}");
        let duration = result["items"][0]["duration"].take();
        results.push((
            result["test_outcomes"].clone(),
            result["items"].clone(),
            duration.as_f64().expect("the item has a duration"),
        ));
    }
    let [untaken, (outcomes, items, duration)] = &results[..] else {
        panic!("two results")
    };
    assert_eq!((outcomes, items), (&untaken.0, &untaken.1));
    assert!(
        (duration - untaken.2).abs() < BREAK.as_secs_f64(),
        "the break counts as no time spent: {duration} s, and {} s without one",
        untaken.2
    );
}

/// Staff end an attempt whose stored position is none of its test's, so that
/// it cannot continue, also once a break of its candidate has reached its
/// limit, and the limit is then no longer due.
#[tokio::test]
async fn an_attempt_that_cannot_continue_is_terminated_after_the_limit_of_its_break() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let attempt = granted_by(&tenant.client, &json!({ "break_seconds": 600 })).await;
    attempt.view().await;
    accepted(&attempt.take_break("break-1").await);
    let database = tenant.database();
    sqlx::query(
        "UPDATE attempts SET test_session = jsonb_set(test_session, '{state,position}', '9')",
    )
    .execute(&database)
    .await
    .expect("the position is changed");
    pass_time(&database, Duration::from_mins(15)).await;
    let terminated = accepted(&intervene(&tenant.client, &attempt.id, "termination", None).await);
    assert_eq!(terminated["state"], "completed");
    let due = poll(
        async || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM attempt_deadlines")
                .fetch_one(&database)
                .await
                .expect("the deadlines are counted")
        },
        |due| *due == 0,
    )
    .await;
    assert_eq!(due, 0);
}
