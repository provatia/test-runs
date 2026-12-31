//! The last report of an adaptive section that an attempt left in the middle
//! of a stage: what its engine is told and answers, the result that awaits the
//! answer, and a report that fails, or that nothing may be told of any more.

use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;
use provatia_service_testing::wait_for_locks;
use provatia_test_cat_engine::{Injection, Operation, Received, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::outages::outage;
use crate::rescoring::{reader, rescore_accepted, revise_item_of};
use crate::support::adaptive::{
    AdaptiveSection, CAT_ENGINE_VARIABLES, CatKernel, adaptive_attempt_of,
    adaptive_attempt_of_package, adaptive_delivery, adaptive_package, adaptive_section,
    adaptive_tenant, answer_and_move, awaiting_second_stage_of, due_now, first_score_told,
    presented, scopes, two_stages,
};
use crate::support::documents::item;
use crate::support::{CANDIDATE, CandidateAttempt, Tenant, end_now, float, intervene, poll};

/// The items of the section, whose second stage holds the last two.
const POOL: [&str; 3] = ["Q1", "Q2", "Q3"];

/// What ends an attempt.
#[derive(Debug, Clone, Copy)]
enum Ended {
    ByCandidate,
    ByClient,
    ByTime,
    WithDelivery,
}

impl Ended {
    /// The reason that the kernel gives for the end.
    const fn reason(self) -> &'static str {
        match self {
            Self::ByCandidate => "ended",
            Self::ByClient => "terminated",
            Self::ByTime => "time_limit_elapsed",
            Self::WithDelivery => "delivery_ended",
        }
    }

    /// Ends `attempt`, whose section has a maximum time of 10 minutes.
    async fn end(self, attempt: &CandidateAttempt) {
        let client = &attempt.tenant.client;
        let ended = match self {
            Self::ByCandidate => attempt.end().await,
            Self::ByClient => intervene(client, &attempt.id, "termination", None).await,
            Self::ByTime => return attempt.pass(Duration::from_mins(10)).await,
            Self::WithDelivery => return end_delivery(&attempt.tenant, &attempt.delivery).await,
        };
        assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    }
}

/// Ends `delivery` of `tenant` now, with every attempt of it.
async fn end_delivery(tenant: &Tenant, delivery: &str) {
    let path = format!("/v1/deliveries/{delivery}");
    let ends = json!({ "ends_at": "2099-01-01T00:00:00Z" });
    let changed = tenant.client.merge_patch(&path, &ends).await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    end_now(&tenant.database(), delivery).await;
}

/// A tenant that reads events too, of a kernel that calls the test CAT engine
/// and whose clock the test moves.
async fn tenant_with_own_clock() -> Tenant {
    let scopes = [scopes(), vec!["events:read"]].concat();
    Tenant::with_own_clock(&scopes, &CAT_ENGINE_VARIABLES).await
}

/// The section `S1` of [`POOL`] on `engine`, with a maximum time of 10
/// minutes.
fn timed_section(engine: &TestCatEngine) -> AdaptiveSection<'_> {
    AdaptiveSection {
        max_time: Some(600),
        ..adaptive_section("S1", engine.url().as_str(), &POOL)
    }
}

/// Brings `attempt`, of a section of [`POOL`], to the middle of the second
/// stage: its candidate has answered `Q2` and not opened `Q3`.
async fn answer_up_to_q2(attempt: &CandidateAttempt) {
    assert_eq!(presented(attempt, None).await["position"], "Q1");
    answer_and_move(attempt, "Q1").await;
    assert_eq!(presented(attempt, Some("Q1")).await["position"], "Q2");
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("Q2", "save-Q2", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
}

/// An attempt of `tenant` of the test of `sections`, on `engines`, in the
/// middle of the second stage of the first ([`answer_up_to_q2`]).
async fn in_second_stage(
    tenant: Tenant,
    engines: &[&TestCatEngine],
    sections: &[AdaptiveSection<'_>],
) -> CandidateAttempt {
    let attempt = adaptive_attempt_of(tenant, engines, sections, None).await;
    answer_up_to_q2(&attempt).await;
    attempt
}

/// The answer of an engine that estimates `THETA` at 0.7 and names `next` as
/// the items of a further stage.
fn estimate(next: &[&str]) -> Injection {
    Injection::Answer(json!({
        "nextItems": { "itemIdentifiers": next },
        "assessmentResult": { "testResult": { "outcomeVariables": [{
            "identifier": "THETA",
            "cardinality": "single",
            "baseType": "float",
            "value": [{ "value": "0.7" }],
        }] } },
    }))
}

/// The items whose results `report` tells an engine.
fn told(report: &Received) -> Vec<&str> {
    let items = report.body["assessmentResult"]["itemResult"].as_array();
    items
        .expect("the report holds item results")
        .iter()
        .filter_map(|item| item["identifier"].as_str())
        .collect()
}

/// The result of `attempt` once it is at its revision `revision`.
async fn result_at(attempt: &CandidateAttempt, revision: u32) -> Value {
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let result = poll(
        async || attempt.tenant.client.get(&path).await.json(),
        |result| result["revision"] == revision,
    )
    .await;
    assert_eq!(result["revision"], revision, "{result}");
    result
}

/// What `result` says of `THETA`: whether the result is final, what the test
/// awaits, and the value.
fn standing(result: &Value) -> (&Value, &Value, &Value) {
    (
        &result["status"],
        &result["awaiting_scores"],
        &result["test_outcomes"]["THETA"],
    )
}

/// The number of calls of `operation` queued in `database`.
async fn queued(database: &PgPool, operation: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM cat_engine_calls WHERE operation = $1")
        .bind(operation)
        .fetch_one(database)
        .await
        .expect("the calls are counted")
}

/// How many times in a row the last report queued in `database` has failed,
/// once that is more than `seen` times.
async fn failures_after(database: &PgPool, seen: i32) -> i32 {
    let failures = poll(
        async || {
            sqlx::query_scalar(
                "SELECT failures FROM cat_engine_calls WHERE attempt_id IS NOT NULL AND NOT awaited",
            )
            .fetch_optional(database)
            .await
            .expect("the report is read")
            .unwrap_or(0)
        },
        |failures| *failures > seen,
    )
    .await;
    assert!(failures > seen, "the last report fails again: {failures}");
    failures
}

/// Makes `engine` answer every Submit Results from now on with `status`.
fn refuse_results(engine: &TestCatEngine, status: StatusCode) {
    engine.inject_always(Operation::SubmitResults, Injection::Status(status));
}

/// An attempt that a client terminated in the middle of a stage, and whose
/// last report its engine refuses.
async fn refused_report() -> (TestCatEngine, CandidateAttempt) {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let attempt = in_second_stage(tenant, &[&engine], &[timed_section(&engine)]).await;
    refuse_results(&engine, StatusCode::SERVICE_UNAVAILABLE);
    Ended::ByClient.end(&attempt).await;
    failures_after(&attempt.tenant.database(), 0).await;
    (engine, attempt)
}

/// Ends an attempt in the middle of a stage as `ended` says, whose engine
/// answers the last report only once the result of the attempt was read.
async fn end_in_the_middle_of_a_stage(ended: Ended) {
    let engine = TestCatEngine::start().await;
    let tenant = tenant_with_own_clock().await;
    let attempt = in_second_stage(tenant, &[&engine], &[timed_section(&engine)]).await;
    engine.inject(Operation::SubmitResults, [estimate(&["Q3"])]);
    engine.hold(Operation::SubmitResults);
    ended.end(&attempt).await;

    let completed = result_at(&attempt, 1).await;
    assert_eq!(
        standing(&completed),
        (
            &json!("pending_external_scoring"),
            &json!(["THETA"]),
            &float(0.4)
        ),
        "{ended:?}"
    );
    let reports = engine.received_until(Operation::SubmitResults, 2).await;
    assert_eq!(told(&reports[1]), ["Q2"], "{ended:?}");
    engine.release(Operation::SubmitResults);
    let revised = result_at(&attempt, 2).await;
    assert_eq!(
        standing(&revised),
        (&json!("final"), &json!([]), &float(0.7)),
        "{ended:?}"
    );
    assert_eq!(
        (&revised["reason"], &revised["change"]),
        (
            &json!("last_report"),
            &json!({ "kind": "last_report", "section": "S1" })
        ),
        "{ended:?}"
    );
    let sessions = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(sessions.len(), 1, "{ended:?}: nobody is given Q3");
    let trail = attempt.trail(50).await;
    let last = trail.last().map(|entry| &entry["kind"]);
    assert_eq!(last, Some(&json!("attempt_completed")), "{ended:?}");
    let client = &attempt.tenant.client;
    let completions = client
        .events("attempt.completed", |events| !events.is_empty())
        .await;
    assert_eq!(completions[0]["state"]["reason"], ended.reason());
}

/// The test of interpretation INT-156 of the conformance suite.
/// kernel/adaptive-delivery#Attempt ended in the middle of a stage
/// kernel/results#Answer of a CAT engine after the completion
/// kernel/events#What ended an attempt
#[tokio::test]
async fn whoever_ends_an_attempt_in_the_middle_of_a_stage_its_last_answers_reach_the_engine() {
    let ends = [
        Ended::ByCandidate,
        Ended::ByClient,
        Ended::ByTime,
        Ended::WithDelivery,
    ];
    join_all(ends.map(end_in_the_middle_of_a_stage)).await;
}

/// The test declares `THETA` as an outcome of its own, which no engine sets.
///
/// kernel/adaptive-delivery#Engine that only chooses the items
#[tokio::test]
async fn a_result_awaits_nothing_of_an_engine_that_only_chooses_the_items() {
    let engine = TestCatEngine::start().await;
    let mut files = adaptive_package(&[timed_section(&engine)]);
    for (_, bytes) in files.iter_mut().filter(|(path, _)| path == "test.xml") {
        let test = String::from_utf8(bytes.clone()).expect("the test is text");
        *bytes = test
            .replace(r#" external-scored="externalMachine""#, "")
            .into_bytes();
    }
    let tenant = adaptive_tenant().await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    answer_up_to_q2(&attempt).await;
    engine.inject(Operation::SubmitResults, [estimate(&["Q3"])]);
    engine.hold(Operation::SubmitResults);
    Ended::ByClient.end(&attempt).await;

    let of_the_test = (&json!("final"), &json!([]), &float(0.0));
    assert_eq!(standing(&result_at(&attempt, 1).await), of_the_test);
    let reports = engine.received_until(Operation::SubmitResults, 2).await;
    assert_eq!(told(&reports[1]), ["Q2"]);
    engine.release(Operation::SubmitResults);
    let sessions = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(sessions.len(), 1, "the answer is taken");
    let result = result_at(&attempt, 1).await;
    assert_eq!(standing(&result), of_the_test, "it changes nothing");
}

/// kernel/adaptive-delivery#Section left while the attempt goes on
#[tokio::test]
async fn a_section_that_its_time_ends_is_reported_while_the_attempt_goes_on() {
    let engine = TestCatEngine::start().await;
    let next = TestCatEngine::start().await;
    let following = ["R1", "R2"];
    let sections = [
        timed_section(&engine),
        AdaptiveSection {
            settings: Some(SectionSettings {
                outcomes: Vec::new(),
                ..two_stages(&following)
            }),
            ..adaptive_section("S2", next.url().as_str(), &following)
        },
    ];
    let tenant = tenant_with_own_clock().await;
    let attempt = in_second_stage(tenant, &[&engine, &next], &sections).await;
    engine.inject(Operation::SubmitResults, [estimate(&[])]);
    attempt.pass(Duration::from_mins(10)).await;

    assert_eq!(presented(&attempt, Some("Q2")).await["position"], "R1");
    let reports = engine.received_until(Operation::SubmitResults, 2).await;
    assert_eq!(told(&reports[1]), ["Q2"]);
    let database = attempt.tenant.database();
    let left = poll(
        async || queued(&database, "submit_results").await,
        |left| *left == 0,
    )
    .await;
    assert_eq!(left, 0, "the attempt took the answer");
    Ended::ByCandidate.end(&attempt).await;
    assert_eq!(
        standing(&result_at(&attempt, 1).await),
        (&json!("final"), &json!([]), &float(0.7))
    );
    assert_eq!(
        engine.received_for(Operation::EndSession),
        Vec::<Received>::new(),
        "the engine ended the session with its answer"
    );
}

/// kernel/adaptive-delivery#Engine down as a delivery ends
#[tokio::test]
async fn a_section_ends_on_its_engine_once_the_last_report_of_it_is_answered() {
    let engine = TestCatEngine::start().await;
    let tenant = adaptive_tenant().await;
    let attempt = in_second_stage(tenant, &[&engine], &[timed_section(&engine)]).await;
    let database = attempt.tenant.database();
    refuse_results(&engine, StatusCode::SERVICE_UNAVAILABLE);
    Ended::WithDelivery.end(&attempt).await;
    let delivery = format!("/v1/deliveries/{}", attempt.delivery);
    let closed = poll(
        async || attempt.tenant.client.get(&delivery).await.json(),
        |delivery| delivery["state"] == "closed",
    )
    .await;
    assert_eq!(closed["state"], "closed");
    failures_after(&database, 0).await;
    assert_eq!(
        result_at(&attempt, 1).await["status"],
        "pending_external_scoring"
    );
    assert_eq!(queued(&database, "end_section").await, 0);
    assert_eq!(
        engine.received_for(Operation::EndSection),
        Vec::<Received>::new()
    );

    engine.clear(Operation::SubmitResults);
    due_now(&database).await;
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(result_at(&attempt, 2).await["status"], "final");
}

/// The engine refuses the last report before and after an outage of the
/// kernel, which is no part of the 10 minutes.
///
/// kernel/adaptive-delivery#Engine that recovers after its section was cut short
/// kernel/candidate-session#Last section of a test ended by its engine, or cut short
#[tokio::test]
async fn an_engine_that_recovers_scores_the_section_it_had_cut_short() {
    let engine = TestCatEngine::start().await;
    refuse_results(&engine, StatusCode::NOT_FOUND);
    let tenant = tenant_with_own_clock().await;
    let (attempt, _) = awaiting_second_stage_of(tenant, &engine, timed_section(&engine)).await;
    let failures = async || {
        let trail = attempt.trail(100).await;
        let failures = trail.iter();
        failures
            .filter(|entry| entry["kind"] == "cat_engine_failure")
            .count()
    };
    assert!(poll(&failures, |count| *count > 0).await > 0);
    attempt.pass(Duration::from_mins(10)).await;

    let cut_short = result_at(&attempt, 1).await;
    let ended = attempt.follow(None, 0).await;
    assert_eq!(ended["position_change"], "section_cut_short");
    assert_eq!(cut_short["sections_cut_short"], json!(["S1"]));
    assert_eq!(
        (&cut_short["status"], &cut_short["awaiting_scores"]),
        (&json!("pending_external_scoring"), &json!(["THETA"]))
    );
    let recorded = failures().await;
    let database = attempt.tenant.database();
    let refused = failures_after(&database, 0).await;
    outage(&database, Duration::from_mins(30)).await;
    failures_after(&database, refused).await;
    engine.clear(Operation::SubmitResults);
    due_now(&database).await;
    let recovered = result_at(&attempt, 2).await;
    assert_eq!(
        standing(&recovered),
        (&json!("final"), &json!([]), &float(0.4))
    );
    assert_eq!(recovered["sections_cut_short"], json!(["S1"]));
    assert_eq!(failures().await, recorded, "no candidate waited any more");
}

/// kernel/adaptive-delivery#Key corrected while a last report waits
#[tokio::test]
async fn a_last_report_that_waits_tells_the_scores_as_a_rescoring_leaves_them() {
    let (engine, attempt) = refused_report().await;
    let database = attempt.tenant.database();
    let reader = reader(&attempt).await;
    let other_key = item("Q2", "Red planet", None).replace(
        "<qti-value>ChoiceB</qti-value>",
        "<qti-value>ChoiceA</qti-value>",
    );
    let (item, version) = revise_item_of("Q2", &attempt, &reader, "items/Q2.xml", &other_key).await;
    rescore_accepted(&attempt, &item, version).await;
    let rescored = result_at(&attempt, 2).await;
    assert_eq!(rescored["items"][1]["outcomes"]["SCORE"], float(0.0));
    assert_eq!(rescored["awaiting_scores"], json!(["THETA"]));
    assert_eq!(rescored["outdated_outcomes"], json!([]));

    engine.clear(Operation::SubmitResults);
    due_now(&database).await;
    let answered = result_at(&attempt, 3).await;
    assert_eq!(answered["status"], "final");
    assert_eq!(answered["outdated_outcomes"], json!([]));
    let reports = engine.received_for(Operation::SubmitResults);
    let report = reports.last().expect("the engine receives the report");
    assert_eq!(told(report), ["Q2"]);
    assert_eq!(first_score_told(report), "0");
}

/// Makes the last report queued in `database` have failed, and been refused,
/// for as long as `passed` more, and due now.
async fn let_pass(database: &PgPool, passed: time::Duration) {
    sqlx::query(
        "UPDATE cat_engine_calls SET first_failed_at = first_failed_at - $1,
             first_refused_at = first_refused_at - $1, due_at = now()",
    )
    .bind(passed)
    .execute(database)
    .await
    .expect("the first failure is moved back");
}

/// kernel/adaptive-delivery#Engine that refuses a last report as it comes back
#[tokio::test]
async fn a_last_report_refused_after_an_hour_of_failures_is_sent_until_the_engine_takes_it() {
    let (engine, attempt) = refused_report().await;
    let database = attempt.tenant.database();
    let_pass(&database, time::Duration::hours(1)).await;
    let mut failures = failures_after(&database, 0).await;
    refuse_results(&engine, StatusCode::NOT_FOUND);
    // The first may be of a call sent before.
    for _ in 0..2 {
        due_now(&database).await;
        failures = failures_after(&database, failures).await;
    }

    engine.clear(Operation::SubmitResults);
    due_now(&database).await;
    assert_eq!(result_at(&attempt, 2).await["status"], "final");
}

/// The call that an attempt awaits a stage from, refused for 9 minutes, is its
/// last report once a client ends it, and is refused for 2 minutes more.
///
/// kernel/adaptive-delivery#Engine that refuses a last report as it comes back
#[tokio::test]
async fn the_refusals_of_a_call_count_anew_once_it_is_the_last_report() {
    let engine = TestCatEngine::start().await;
    refuse_results(&engine, StatusCode::NOT_FOUND);
    let tenant = adaptive_tenant().await;
    let (attempt, _) = awaiting_second_stage_of(tenant, &engine, timed_section(&engine)).await;
    let database = attempt.tenant.database();
    let refused = poll(
        async || {
            let trail = attempt.trail(100).await;
            trail
                .iter()
                .any(|entry| entry["kind"] == "cat_engine_failure")
        },
        |refused| *refused,
    )
    .await;
    assert!(refused, "the engine refuses the call");
    let_pass(&database, time::Duration::minutes(9)).await;
    Ended::ByClient.end(&attempt).await;
    let failures = failures_after(&database, 0).await;
    let_pass(&database, time::Duration::minutes(2)).await;
    failures_after(&database, failures).await;

    engine.clear(Operation::SubmitResults);
    due_now(&database).await;
    assert_eq!(result_at(&attempt, 2).await["status"], "final");
}

/// Has an engine answer the last report of an attempt with `statuses` in turn,
/// which the kernel then gives up `period` after its first failure, and not
/// before.
async fn give_a_last_report_up((statuses, period): (&[StatusCode], time::Duration)) {
    let engine = TestCatEngine::start().await;
    let refusals = statuses.iter().cycle().take(100);
    engine.inject(
        Operation::SubmitResults,
        refusals.map(|status| Injection::Status(*status)),
    );
    let mut kernel = CatKernel::start().await;
    let delivery = adaptive_delivery(&kernel.client, &[&engine], &[timed_section(&engine)]).await;
    let attempt = CandidateAttempt::start_through(&kernel.client, &delivery, CANDIDATE).await;
    presented(&attempt, None).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let terminated = intervene(&kernel.client, &attempt.id, "termination", None).await;
    assert_eq!(terminated.status, StatusCode::OK, "{}", terminated.text());
    let database = kernel.database();
    let mut failures = failures_after(&database, 0).await;
    let_pass(&database, period - time::Duration::minutes(1)).await;
    for _ in statuses {
        failures = failures_after(&database, failures).await;
        due_now(&database).await;
    }
    let_pass(&database, time::Duration::minutes(1)).await;

    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "{statuses:?}: {ended:?}");
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let result = kernel.client.get(&path).await.json();
    assert_eq!(
        (&result["revision"], &result["awaiting_scores"]),
        (&json!(1), &json!(["THETA"]))
    );
    let id = attempt.id.clone();
    let records = kernel.stop().await;
    let errors: Vec<&Value> = records
        .iter()
        .filter(|record| record["level"] == "error")
        .collect();
    assert_eq!(errors.len(), 1, "{statuses:?}: {errors:?}");
    for (member, value) in [
        ("call", json!("Submit Results")),
        ("engine", json!(engine.url().as_str())),
        ("delivery", json!(delivery)),
        ("attempt", json!(id)),
        ("engine_section", json!(ended[0].section)),
        ("engine_session", json!(ended[0].session)),
    ] {
        assert_eq!(errors[0][member], value, "{statuses:?}: {member}");
    }
}

/// kernel/adaptive-delivery#Engine that never takes a last report
#[tokio::test]
async fn a_last_report_that_no_engine_takes_is_given_up_and_logged() {
    const FAILS: StatusCode = StatusCode::SERVICE_UNAVAILABLE;
    const REFUSES: StatusCode = StatusCode::NOT_FOUND;
    let given_up: [(&[StatusCode], _); 3] = [
        (&[FAILS], time::Duration::days(7)),
        (&[REFUSES], time::Duration::minutes(10)),
        (&[REFUSES, FAILS], time::Duration::days(7)),
    ];
    join_all(given_up.map(give_a_last_report_up)).await;
}

/// kernel/adaptive-delivery#Candidate erased while a last report waits
#[tokio::test]
async fn nothing_more_is_reported_of_an_attempt_once_its_candidate_is_erased() {
    let (engine, attempt) = refused_report().await;
    let candidate = json!({ "candidate": CANDIDATE });
    let client = &attempt.tenant.client;
    let erased = client.post_json("/v1/erasures", &candidate, None).await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());

    assert_eq!(
        queued(&attempt.tenant.database(), "submit_results").await,
        0
    );
    let ended = engine.received_until(Operation::EndSession, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
}

/// kernel/adaptive-delivery#Delivery deleted while a last report waits
#[tokio::test]
async fn nothing_more_is_reported_of_the_attempts_of_a_delivery_deleted() {
    let (engine, attempt) = refused_report().await;
    let delivery = format!("/v1/deliveries/{}", attempt.delivery);
    let deleted = attempt.tenant.client.delete(&delivery).await;
    assert_eq!(deleted.status, StatusCode::ACCEPTED, "{}", deleted.text());

    assert_eq!(
        queued(&attempt.tenant.database(), "submit_results").await,
        0
    );
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
}

/// kernel/adaptive-delivery#Room that ends beside one that starts
#[tokio::test]
async fn a_candidate_who_starts_waits_for_no_last_report_of_a_room_that_has_ended() {
    let engine = TestCatEngine::start().await;
    let tenant = Arc::new(adaptive_tenant().await);
    let url = engine.url().as_str();
    let deliver = async |pool: &[&str]| {
        let section = adaptive_section("S1", url, pool);
        adaptive_delivery(&tenant.client, &[&engine], &[section]).await
    };
    let room = deliver(&POOL).await;
    let later = deliver(&["R1", "R2"]).await;
    let start = async |delivery: &str, candidate: String| {
        CandidateAttempt::start_through(Arc::clone(&tenant), delivery, &candidate).await
    };
    join_all((0..9).map(async |place| {
        let attempt = start(&room, format!("candidate-{place}")).await;
        presented(&attempt, None).await;
        assert_eq!(attempt.item().await.status, StatusCode::OK);
    }))
    .await;
    engine.hold(Operation::SubmitResults);
    end_delivery(&tenant, &room).await;
    let database = tenant.database();
    let reports = poll(
        async || queued(&database, "submit_results").await,
        |reports| *reports == 9,
    )
    .await;
    assert_eq!(reports, 9, "every attempt owes a report");
    let held = engine.received_until(Operation::SubmitResults, 8).await;
    assert_eq!(held.len(), 8, "an engine is sent 8 calls at once");

    let attempt = start(&later, CANDIDATE.to_owned()).await;
    engine.release(Operation::SubmitResults);
    assert_eq!(presented(&attempt, None).await["position"], "R1");
    let received = engine.received();
    let started = received
        .iter()
        .rposition(|call| call.operation == Operation::CreateSession)
        .expect("the first stage was asked for");
    let reported = received[..started].iter();
    let reported = reported.filter(|call| call.operation == Operation::SubmitResults);
    assert_eq!(reported.count(), 8, "the ninth report goes after it");
}

/// The files of the test of [`POOL`] on `engine`, whose items have no response
/// processing.
fn unprocessed_package(engine: &TestCatEngine) -> Vec<(String, Vec<u8>)> {
    let mut files = adaptive_package(&[adaptive_section("S1", engine.url().as_str(), &POOL)]);
    for (path, bytes) in &mut files {
        if path.starts_with("items/") {
            let item = String::from_utf8_lossy(bytes);
            let (item, _) = item
                .split_once("<qti-response-processing")
                .expect("the item has response processing");
            *bytes = format!("{item}</qti-assessment-item>").into_bytes();
        }
    }
    files
}

/// Makes the answer that the attempt of `database` holds furthest on one that
/// the kernel cannot read.
async fn spoil_last_answer(database: &PgPool) {
    let spoilt = "UPDATE item_sessions SET session = '{}'
                  WHERE plan_index = (SELECT max(plan_index) FROM item_sessions WHERE revision > 0)";
    sqlx::query(spoilt)
        .execute(database)
        .await
        .expect("what is stored is spoilt");
}

/// The engine would count that nothing was answered, and the result be final.
///
/// kernel/adaptive-delivery#Last answer that could not be read
#[tokio::test]
async fn an_engine_is_told_nothing_of_an_answer_that_could_not_be_read() {
    let engine = TestCatEngine::start().await;
    let files = unprocessed_package(&engine);
    let tenant = adaptive_tenant().await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    answer_up_to_q2(&attempt).await;
    spoil_last_answer(&attempt.tenant.database()).await;

    Ended::ByClient.end(&attempt).await;

    engine.received_until(Operation::EndSession, 1).await;
    let received = engine.received();
    let reports = (received.iter()).filter(|call| call.operation == Operation::SubmitResults);
    assert_eq!(reports.map(told).collect::<Vec<_>>(), [["Q1"]]);
    assert_eq!(
        standing(&result_at(&attempt, 1).await),
        (
            &json!("pending_external_scoring"),
            &json!(["THETA"]),
            &float(0.4)
        )
    );
}

/// The report was written as the candidate moved on, when the kernel could read
/// the answer.
///
/// kernel/adaptive-delivery#Rescoring beside a last answer that could not be read
#[tokio::test]
async fn a_rescoring_withdraws_a_last_report_of_an_answer_that_could_not_be_read() {
    let engine = TestCatEngine::start().await;
    refuse_results(&engine, StatusCode::SERVICE_UNAVAILABLE);
    let tenant = adaptive_tenant().await;
    let (attempt, _) = awaiting_second_stage_of(tenant, &engine, timed_section(&engine)).await;
    let database = attempt.tenant.database();
    spoil_last_answer(&database).await;
    Ended::WithDelivery.end(&attempt).await;
    let completed = result_at(&attempt, 1).await;
    assert_eq!(completed["awaiting_scores"], json!(["THETA"]));
    assert_eq!(queued(&database, "submit_results").await, 1);

    let reader = reader(&attempt).await;
    let retitled = item("Q1", "Red planet", None);
    let (item, version) = revise_item_of("Q1", &attempt, &reader, "items/Q1.xml", &retitled).await;
    rescore_accepted(&attempt, &item, version).await;
    let rescored = result_at(&attempt, 2).await;
    assert_eq!(rescored["awaiting_scores"], json!(["THETA"]));
    assert_eq!(queued(&database, "submit_results").await, 0);
    // The two are sent at once.
    for operation in [Operation::EndSession, Operation::EndSection] {
        let ended = engine.received_until(operation, 1).await;
        assert_eq!(ended.len(), 1, "{ended:?}");
    }
    for report in engine.received_for(Operation::SubmitResults) {
        let told = &report.body["assessmentResult"]["itemResult"][0]["sessionStatus"];
        assert_eq!(told, "final", "the answer was given");
    }
}

/// The completion waits for the row of the delivery, which the rescoring has
/// changed, before the sections, which the rescoring waits for: in the other
/// order each would hold what the other needs.
#[tokio::test]
async fn a_report_withdrawn_as_the_last_attempt_completes_ends_the_sections_once() {
    let engine = TestCatEngine::start().await;
    engine.hold(Operation::SubmitResults);
    let tenant = adaptive_tenant().await;
    let (attempt, _) = awaiting_second_stage_of(tenant, &engine, timed_section(&engine)).await;
    let client = &attempt.tenant.client;
    let database = attempt.tenant.database();
    // The report is under way until the end of the test.
    engine.received_until(Operation::SubmitResults, 1).await;
    spoil_last_answer(&database).await;
    Ended::ByClient.end(&attempt).await;
    let last = attempt.start_for("candidate-2").await;
    assert_eq!(presented(&last, None).await["position"], "Q1");
    let closed = client.close_delivery(&attempt.delivery, None).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    let reader = reader(&attempt).await;
    let retitled = item("Q1", "Red planet", None);
    let (item, version) = revise_item_of("Q1", &attempt, &reader, "items/Q1.xml", &retitled).await;

    let mut sections = database.begin().await.expect("a transaction begins");
    sqlx::query("SELECT FROM adaptive_sections FOR UPDATE")
        .execute(&mut *sections)
        .await
        .expect("the sections are locked");
    rescore_accepted(&attempt, &item, version).await;
    wait_for_locks(&database, 1).await;
    let (completed, ()) = tokio::join!(intervene(client, &last.id, "termination", None), async {
        wait_for_locks(&database, 2).await;
        sections.rollback().await.expect("the sections are free");
    });
    assert_eq!(completed.status, StatusCode::OK, "{}", completed.text());
    result_at(&attempt, 2).await;
    let ended = engine.received_until(Operation::EndSection, 1).await;
    assert_eq!(ended.len(), 1, "{ended:?}");
}
