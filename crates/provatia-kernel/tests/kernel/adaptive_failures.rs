//! CAT engines that fail: the calls sent again, the time that stands still, and
//! the section cut short.

use std::sync::Arc;
use std::time::{Duration, Instant};

use provatia_test_cat_engine::{Injection, Operation, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::delivery_ends::written;
use crate::outages::{assert_left, outage};
use crate::support::adaptive::{
    AdaptiveSection, CAT_ENGINE_VARIABLES, CatKernel, adaptive_attempt, adaptive_delivery,
    adaptive_section, adaptive_tenant, answer_and_move, awaiting_second_stage, due_now, presented,
    two_stages,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    CANDIDATE, CandidateAttempt, Tenant, WAIT_SECONDS, attempt_uuid, kernel_time, pass_time, poll,
    poll_within, seconds_left,
};

/// The call the attempt `attempt` awaits a stage from, once it has failed
/// `failures` times in a row: how many times it has, when it is due, and
/// when it first failed; `None` while it has not.
async fn failed_call(
    attempt: &CandidateAttempt,
    failures: i32,
) -> Option<(i32, OffsetDateTime, OffsetDateTime)> {
    poll(
        async || stage_call(attempt).await,
        |call| call.is_some_and(|(failed, ..)| failed >= failures),
    )
    .await
}

/// How many times in a row the call the attempt `attempt` awaits a stage
/// from has failed, when it is due, and when it first failed, if it has.
async fn stage_call(attempt: &CandidateAttempt) -> Option<(i32, OffsetDateTime, OffsetDateTime)> {
    sqlx::query_as(
        "SELECT failures, due_at, first_failed_at FROM cat_engine_calls
         WHERE attempt_id = $1 AND first_failed_at IS NOT NULL",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_optional(&attempt.tenant.database())
    .await
    .expect("the call is read")
}

/// Has the call the attempt `attempt` awaits a stage from, due now, have failed
/// for `minutes`, as the clock would have it.
async fn failing_for(attempt: &CandidateAttempt, minutes: i32) {
    sqlx::query(
        "UPDATE cat_engine_calls
         SET first_failed_at = $3 - make_interval(mins => $2), due_at = $3
         WHERE attempt_id = $1",
    )
    .bind(attempt_uuid(&attempt.id))
    .bind(minutes)
    .bind(OffsetDateTime::now_utc())
    .execute(&attempt.tenant.database())
    .await
    .expect("the call is moved back");
}

/// The time of the last `cat_engine_failure` entry of the trail of
/// `attempt`, by the kernel's clock.
async fn last_failure(attempt: &CandidateAttempt) -> OffsetDateTime {
    sqlx::query_scalar(
        "SELECT max(occurred_at) FROM attempt_trail WHERE attempt_id = $1 AND kind = 'cat_engine_failure'",
    )
    .bind(attempt_uuid(&attempt.id))
    .fetch_one(&attempt.tenant.database())
    .await
    .expect("the trail is read")
}

/// The entries of the trail of `attempt` about its adaptive section `S1`,
/// in order.
async fn adaptive_trail(attempt: &CandidateAttempt) -> Vec<Value> {
    attempt
        .trail(100)
        .await
        .into_iter()
        .filter(|entry| entry.get("unit") == Some(&json!("S1")))
        .collect()
}

/// The kinds of `entries`, entries of an attempt's trail, in order.
fn kinds(entries: &[Value]) -> Vec<&Value> {
    entries.iter().map(|entry| &entry["kind"]).collect()
}

/// kernel/adaptive-delivery#Retries during an outage
#[tokio::test]
async fn a_failing_call_is_sent_again_after_1_2_4_8_16_and_30_seconds() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.inject_always(
        Operation::SubmitResults,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    // Each call is answered once released, so no failure follows another
    // before the test reads it.
    engine.hold(Operation::SubmitResults);
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let database = attempt.tenant.database();
    for (failures, seconds) in (1..=6).zip([1, 2, 4, 8, 16, 30]) {
        engine.release(Operation::SubmitResults);
        let (failed, due, _) = failed_call(&attempt, failures)
            .await
            .expect("the call failed");
        assert_eq!(failed, failures);
        // The failure is recorded on the trail at the time its wait counts
        // from.
        assert_eq!(
            due - last_failure(&attempt).await,
            time::Duration::seconds(seconds),
            "after failure {failures}"
        );
        due_now(&database).await;
    }
    assert_eq!(
        engine
            .received_until(Operation::SubmitResults, 7)
            .await
            .len(),
        7
    );
}

/// kernel/attempts#Answers that wait for a CAT engine
#[tokio::test]
async fn answers_that_wait_for_an_engine_are_not_sent_once_their_candidate_is_erased() {
    let engine = TestCatEngine::start().await;
    let mut kernel = CatKernel::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2", "Q3"]);
    let delivery = adaptive_delivery(&kernel.client, &[&engine], &[section]).await;
    let candidate = json!({ "candidate": CANDIDATE });
    let (id, token) = kernel
        .client
        .start_attempt_with(&delivery, &candidate)
        .await;
    let attempt = CandidateAttempt {
        tenant: &kernel.client,
        delivery,
        id,
        token,
    };
    presented(&attempt, None).await;
    engine.forget_access_tokens();
    engine.hold(Operation::Token);
    answer_and_move(&attempt, "Q1").await;
    let asked = engine.received_until(Operation::Token, 2).await;
    assert_eq!(asked.len(), 2, "the kernel asks for another token");
    // The removal of the data begins with the deadlines of the attempts, so it
    // waits for this transaction.
    let mut removal = kernel.database().begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE attempt_deadlines IN SHARE MODE")
        .execute(&mut *removal)
        .await
        .expect("the removal is held up");

    let erased = kernel
        .client
        .post_json("/v1/erasures", &candidate, None)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    // The token of the answers, and that of the end of the session.
    engine.release(Operation::Token);
    engine.release(Operation::Token);

    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "the engine is told of the end");
    removal.rollback().await.expect("the removal goes on");
    // Once it has stopped, the kernel has ended every call it had begun.
    kernel.stop().await;
    let sent = engine.received_for(Operation::SubmitResults);
    let answered: Vec<StatusCode> = sent.iter().map(|request| request.status).collect();
    assert_eq!(answered, [StatusCode::UNAUTHORIZED]);
}

/// kernel/adaptive-delivery#Item outside the pool from the engine
#[tokio::test]
async fn a_stage_naming_an_item_outside_the_pool_is_a_failure_and_the_call_is_sent_again() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.inject(
        Operation::SubmitResults,
        [Injection::Answer(
            json!({ "nextItems": { "itemIdentifiers": ["Q9"] } }),
        )],
    );
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let next = presented(&attempt, Some("Q1")).await;
    assert_eq!(next["position"], "Q2", "the stage of the call sent again");
    assert_eq!(engine.received_for(Operation::SubmitResults).len(), 2);
    assert_eq!(
        kinds(&adaptive_trail(&attempt).await),
        [
            &json!("adaptive_stage_received"),
            &json!("cat_engine_failure"),
            &json!("adaptive_stage_received"),
        ]
    );
}

/// kernel/adaptive-delivery#Stage of very many values
#[tokio::test]
async fn a_stage_of_more_than_2_000_values_is_a_failure_and_the_call_is_sent_again() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    // Each outcome variable is 3 values: the object and its two members.
    let outcome = json!({ "identifier": "THETA", "cardinality": "single" });
    engine.inject(
        Operation::SubmitResults,
        [Injection::Answer(json!({
            "nextItems": { "itemIdentifiers": ["Q2"] },
            "assessmentResult": {
                "testResult": { "outcomeVariables": vec![outcome; 1_000] }
            },
        }))],
    );
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let next = presented(&attempt, Some("Q1")).await;
    assert_eq!(next["position"], "Q2", "the stage of the call sent again");
    assert_eq!(engine.received_for(Operation::SubmitResults).len(), 2);
    assert_eq!(
        kinds(&adaptive_trail(&attempt).await),
        [
            &json!("adaptive_stage_received"),
            &json!("cat_engine_failure"),
            &json!("adaptive_stage_received"),
        ]
    );
}

/// An answer that names the session it created and is otherwise not one of
/// Create Session is a failure, and the session is ended; one whose session
/// has no identifier the kernel reads leaves nothing to end.
#[tokio::test]
async fn a_session_whose_first_stage_cannot_be_read_is_ended_and_the_call_sent_again() {
    let engine = TestCatEngine::start().await;
    engine.inject(
        Operation::CreateSession,
        ["session-9", "not an NCName"].map(|session| {
            Injection::Answer(json!({ "sessionIdentifier": session, "nextItems": 7 }))
        }),
    );
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let attempt = adaptive_attempt(&[&engine], &[section], None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    let ended: Vec<Option<String>> = engine
        .received_until(Operation::EndSession, 1)
        .await
        .into_iter()
        .map(|request| request.session)
        .collect();
    assert_eq!(ended, [Some("session-9".to_owned())]);
}

/// kernel/attempts#Adaptive stage in the trail
#[tokio::test]
async fn an_engine_failure_and_the_stage_that_follows_are_in_the_trail_with_their_times() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3", "Q4"];
    let mut section = adaptive_section("S1", engine.url().as_str(), &pool);
    section.settings = Some(SectionSettings {
        stages: vec![
            vec!["Q1".to_owned()],
            vec!["Q2".to_owned(), "Q3".to_owned(), "Q4".to_owned()],
        ],
        ..two_stages(&pool)
    });
    engine.inject(
        Operation::SubmitResults,
        [Injection::Status(StatusCode::INTERNAL_SERVER_ERROR)],
    );
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let trail = adaptive_trail(&attempt).await;
    assert_eq!(
        kinds(&trail),
        [
            &json!("adaptive_stage_received"),
            &json!("cat_engine_failure"),
            &json!("adaptive_stage_received"),
        ]
    );
    let times: Vec<OffsetDateTime> = trail
        .iter()
        .map(|entry| {
            let time = entry["occurred_at"].as_str().expect("a time");
            OffsetDateTime::parse(time, &Rfc3339).expect("the time is RFC 3339")
        })
        .collect();
    assert!(times.is_sorted(), "{times:?}");
}

/// kernel/adaptive-delivery#Engine outage
#[tokio::test]
async fn an_outage_shows_a_waiting_state_and_its_time_is_excluded_from_the_section() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = AdaptiveSection {
        max_time: Some(600),
        ..adaptive_section("S1", engine.url().as_str(), &pool)
    };
    engine.inject_always(
        Operation::SubmitResults,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    let (attempt, moved) = awaiting_second_stage(&engine, section).await;
    let left = seconds_left(&moved, "S1");
    let (.., failed_at) = failed_call(&attempt, 3).await.expect("the call failed");
    let listed = async || {
        let path = format!("/v1/deliveries/{}/attempts", attempt.delivery);
        attempt.tenant.client.get(&path).await.json()["data"][0].clone()
    };
    let failed_at = failed_at.format(&Rfc3339).expect("the time is written");
    assert_eq!(listed().await["cat_engine_failed_at"], json!(failed_at));
    let waiting = attempt.follow(None, 0).await;
    assert_eq!(
        (
            &waiting["state"],
            &waiting["awaiting_stage"],
            waiting.get("position")
        ),
        (&json!("in_progress"), &json!(true), None),
        "the candidate waits for the next item"
    );
    let version = waiting["version"].as_i64().expect("a version");
    engine.clear(Operation::SubmitResults);
    due_now(&attempt.tenant.database()).await;
    // The waiting request returns as the stage arrives, with the time left
    // then.
    let next = attempt.follow(Some(version), WAIT_SECONDS).await;
    let read_at = OffsetDateTime::now_utc();
    assert_eq!(next["position"], "Q2");
    assert_eq!(listed().await.get("cat_engine_failed_at"), None);
    let passed = left - seconds_left(&next, "S1");
    let calls = engine.received_for(Operation::SubmitResults);
    let answered = calls.last().expect("a call was answered").received_at;
    let outage = (answered - calls[0].received_at).as_seconds_f64();
    assert!(outage >= 3.0, "the engine failed for {outage} s");
    let since = (read_at - answered).as_seconds_f64();
    assert!(
        passed <= since + 0.001,
        "{passed} s of the section passed in an outage of {outage} s and {since} s after it"
    );
}

/// kernel/adaptive-delivery#Engine that never answers
#[tokio::test]
async fn a_call_the_engine_never_answers_fails_30_seconds_after_it_is_sent_and_is_sent_again() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.hold(Operation::SubmitResults);
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let sent = engine.received_until(Operation::SubmitResults, 1).await[0].received_at;
    let (failures, _, failed_at) = poll_within(
        Duration::from_secs(45),
        async || stage_call(&attempt).await,
        Option::is_some,
    )
    .await
    .expect("the call failed");
    assert_eq!(failures, 1);
    let waited = (failed_at - sent).as_seconds_f64();
    // The call fails at its answer timeout, 30 s after the engine received
    // it; the bound above leaves out its total timeout of 40 s, with room
    // for a loaded host.
    assert!(
        (29.5..38.0).contains(&waited),
        "failed {waited} s after the engine received it"
    );
    // The first answer goes to the call that failed, and the second to the
    // call sent again.
    engine.release(Operation::SubmitResults);
    engine.release(Operation::SubmitResults);
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
}

/// kernel/adaptive-delivery#Engine down for the whole retry period
#[tokio::test]
async fn an_engine_down_for_the_whole_retry_period_cuts_its_section_short_and_the_attempt_goes_on()
{
    let failing = TestCatEngine::start().await;
    let healthy = TestCatEngine::start().await;
    let (first, second) = (["Q1", "Q2", "Q3"], ["R1", "R2"]);
    let sections = [
        adaptive_section("S1", failing.url().as_str(), &first),
        adaptive_section("S2", healthy.url().as_str(), &second),
    ];
    failing.inject_always(
        Operation::SubmitResults,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    let attempt = adaptive_attempt(&[&failing, &healthy], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;
    failed_call(&attempt, 1).await.expect("the call failed");
    failing_for(&attempt, 9).await;
    failed_call(&attempt, 2)
        .await
        .expect("the call is made again within the period");
    failing_for(&attempt, 10).await;

    let next = presented(&attempt, Some("Q1")).await;
    assert_eq!(
        (&next["position"], &next["position_change"]),
        (&json!("R1"), &json!("section_cut_short")),
        "the attempt goes on past the section"
    );
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let ended = attempt.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    let result = result.json();
    assert_eq!(result["sections_cut_short"], json!(["S1"]));
    let keys: Vec<&Value> = result["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| &item["key"])
        .collect();
    assert_eq!(keys, [&json!("Q1"), &json!("R1")], "the items presented");
}

/// The time of the section rests while the stage is awaited, and that of the
/// scheduled part, which runs, during the outage alone.
///
/// kernel/outages#Stage awaited during an outage
#[tokio::test]
async fn an_outage_while_a_stage_is_awaited_takes_neither_time_nor_the_retry_period() {
    let engine = TestCatEngine::start().await;
    let section = AdaptiveSection {
        max_time: Some(1_200),
        ..adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2", "Q3"])
    };
    engine.inject_always(
        Operation::SubmitResults,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    let tenant = Tenant::with_own_clock(&EVERY_SCOPE, &CAT_ENGINE_VARIABLES).await;
    let database = tenant.database();
    let delivery = adaptive_delivery(&tenant.client, &[&engine], &[section]).await;
    let now = kernel_time(&database).await;
    let (opens_at, closes_at) = (written(now), written(now + Duration::from_hours(1)));
    let hours = json!([{ "test_part": "P1", "opens_at": opens_at, "closes_at": closes_at }]);
    let path = format!("/v1/deliveries/{delivery}");
    let scheduled = json!({ "part_schedule": hours });
    let scheduled = tenant.client.merge_patch(&path, &scheduled).await;
    assert_eq!(scheduled.status, StatusCode::OK, "{}", scheduled.text());
    let attempt = CandidateAttempt::start_through(Arc::new(tenant), &delivery, CANDIDATE).await;
    presented(&attempt, None).await;
    let waiting = answer_and_move(&attempt, "Q1").await;
    failed_call(&attempt, 1).await.expect("the call failed");

    pass_time(&database, Duration::from_mins(4)).await;
    outage(&database, Duration::from_mins(30)).await;
    pass_time(&database, Duration::from_mins(5)).await;
    let since = kernel_time(&database).await;
    let failed_at = poll(async || last_failure(&attempt).await, |at| *at >= since).await;
    assert!(failed_at >= since, "the call is made again");
    let state = attempt.follow(None, 0).await;
    assert_eq!(
        (&state["state"], &state["awaiting_stage"]),
        (&json!("in_progress"), &json!(true))
    );
    assert_eq!(seconds_left(&state, "S1"), seconds_left(&waiting, "S1"));
    assert_left(&state, "P1", seconds_left(&waiting, "P1") - 540.0);

    pass_time(&database, Duration::from_mins(2)).await;
    let ended = poll(
        async || attempt.follow(None, 0).await,
        |state| state["state"] == "completed",
    )
    .await;
    assert_eq!(ended["state"], "completed");
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let result = attempt.tenant.client.get(&path).await;
    assert_eq!(result.json()["sections_cut_short"], json!(["S1"]));
}

/// kernel/adaptive-delivery#Two engines, one silent
///
/// Calls to an engine that never answers occupy only the workers of that
/// engine, 8 at once, and delay no call to another.
#[tokio::test]
async fn an_engine_that_never_answers_delays_no_call_to_another_engine() {
    let silent = TestCatEngine::start().await;
    let answering = TestCatEngine::start().await;
    silent.hold(Operation::CreateSession);
    let tenant = Arc::new(adaptive_tenant().await);
    let stalled = adaptive_delivery(
        &tenant.client,
        &[&silent],
        &[adaptive_section("S1", silent.url().as_str(), &["Q1", "Q2"])],
    )
    .await;
    for candidate in 0..9 {
        let start = json!({ "candidate": format!("candidate-stalled-{candidate}") });
        tenant.client.start_attempt_with(&stalled, &start).await;
    }
    assert_eq!(
        silent
            .received_until(Operation::CreateSession, 8)
            .await
            .len(),
        8
    );
    // A second version of the test, whose section the other engine selects.
    let other = [adaptive_section(
        "S1",
        answering.url().as_str(),
        &["R1", "R2"],
    )];
    let delivery = adaptive_delivery(&tenant.client, &[&answering], &other).await;
    let (id, token) = tenant
        .client
        .start_attempt_with(&delivery, &json!({ "candidate": CANDIDATE }))
        .await;
    let attempt = CandidateAttempt {
        tenant: Arc::clone(&tenant),
        delivery,
        id,
        token,
    };
    let began = Instant::now();
    assert_eq!(presented(&attempt, None).await["position"], "R1");
    // The stalled calls hold their workers for the answer timeout, 30 s.
    assert!(
        began.elapsed() < Duration::from_secs(30),
        "presented after {:?}",
        began.elapsed()
    );
    // Those that failed at the timeout, 30 s after the first was sent, are
    // sent again.
    let calls = silent.received_for(Operation::CreateSession);
    let timeout = calls[0].received_at + Duration::from_secs(29);
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.received_at < timeout)
            .count(),
        8,
        "a worker sends 8 calls to one engine at once"
    );
}
