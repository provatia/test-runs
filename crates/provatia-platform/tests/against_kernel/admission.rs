//! Admission against a kernel: a waiting entry admitted with no attempt,
//! every waiting entry admitted at once, the candidate's waiting request
//! answered at the admission and at the close, the attempt the candidate
//! starts, and the candidate session token an admitted entry token obtains.

use std::pin::pin;
use std::time::{Duration, Instant};

use provatia_kernel_client::{AttemptId, AttemptState, CandidateId};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_kernel_testing::send_as_candidate;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_service_testing::database_now;
use provatia_test_cat_engine::{CLIENT_SECRET, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::wait_for_locks;
use crate::instance::waiting::told_of;
use crate::left_out_outcomes::presented;
use crate::publications::{Draft, credentials};
use crate::release_at_completion::started;
use crate::support::{
    Published, adaptive_package, end, from_now, open_window, pass, taken_attempt, timed_package,
    within,
};

/// platform/admission#Time of a candidate with additional time
#[tokio::test]
async fn a_candidate_reads_until_when_they_may_start_and_what_an_attempt_allows() {
    let mut members = open_window();
    members["attempt_limit"] = json!(2);
    let content = timed_package(1..=2, 3_000);
    let published = Published::by_administrator((&content, 1), &members).await;
    let entry = published.entry();
    let path = format!("/v1/examinations/{}/entries/{entry}", published.examination);
    let given = json!({ "room": "Lab 2", "additional_seconds": { "timed": 1_500 } });
    let changed = (published.instance)
        .patch(&path, &published.session, &given)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let closes_at = from_now(time::Duration::hours(1));
    let hours = json!([
        { "name": "Lab 2", "opens_at": members["opens_at"], "closes_at": closes_at },
    ]);
    let changed = published.change(&json!({ "rooms": hours })).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let token = published.enter(entry).await;
    let read = published
        .as_candidate(Method::GET, "/v1/entry", &token)
        .await;

    let read: Value = read.json();
    assert_eq!(read["maximum_seconds"], 4_500);
    assert_eq!(read["questions"], 2);
    assert_eq!(read["closes_at"], closes_at);
    assert_eq!(read["examination_closes_at"], members["closes_at"]);
    assert_eq!([&read["attempts"], &read["attempt_limit"]], [0, 2]);
    // What staff work out the end of a room from is without that addition.
    assert_eq!(published.read().await["maximum_seconds"], 3_000);
}

/// platform/admission#First admission
#[tokio::test]
async fn a_first_admission_starts_no_attempt_until_the_candidate_presses_start() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    published.enter(entry).await;

    let admitted = published.admit(entry).await;

    assert_eq!(admitted.status(), StatusCode::OK);
    let admitted: Value = admitted.json();
    assert_eq!(admitted["state"], "admitted");
    assert_eq!(admitted["attempt_count"], 0);
    assert_eq!(admitted.get("attempt"), None);
    assert_eq!(published.attempts(None).await, []);
    let listed = &published.entries().await[0];
    assert_eq!(listed["state"], "admitted");
    assert_eq!(listed["attempt_count"], 0);
}

/// platform/admission#Time starts at the press
#[tokio::test]
async fn the_attempt_starts_at_the_press_of_start_with_the_whole_time() {
    let files = timed_package(1..=2, 5400);
    let published = Published::of_package(&files, 1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let admitted_at = database_now(&published.instance.database.pool).await;

    let started = published.start(&token).await;

    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    let access: Value = started.json();
    let attempt = published
        .kernel
        .get_attempt(&AttemptId::from(
            access["attempt"].as_str().expect("an attempt").to_owned(),
        ))
        .await
        .expect("the attempt");
    assert_eq!(attempt.state, AttemptState::InProgress);
    assert!(attempt.created_at >= admitted_at.replace_nanosecond(0).expect("a time"));
    let remaining = attempt.remaining_times[0].seconds;
    assert!(
        (5340.0..=5400.0).contains(&remaining),
        "{remaining} seconds left"
    );
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
}

/// platform/admission#Admission during the wait
#[tokio::test]
async fn a_waiting_request_returns_at_the_admission() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    let waiting = published.as_candidate(Method::GET, "/v1/entry?seen=waiting&wait=55", &token);
    let admitting = async {
        let admitted = published.admit(entry).await;
        assert_eq!(admitted.status(), StatusCode::OK);
        Instant::now()
    };

    let pool = &published.instance.database.pool;
    let (answered, admitted_at) = told_of(pool, waiting, admitting).await;

    let returned_at = Instant::now();
    let answered: Value = answered.json();
    assert_eq!(answered["state"], "admitted");
    assert_eq!(answered["attempt_open"], false);
    assert!(returned_at.duration_since(admitted_at) < Duration::from_secs(2));
}

/// platform/admission#Close during the wait
#[tokio::test]
async fn a_waiting_request_of_a_completed_entry_returns_at_the_close() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (session, attempt) = taken_attempt(&published, &token).await;
    end(&session, &attempt).await;
    within(Duration::from_secs(60), || async {
        let read: Value = published
            .as_candidate(Method::GET, "/v1/entry", &token)
            .await
            .json();
        read["state"] == "completed"
    })
    .await;
    let waiting = published.as_candidate(Method::GET, "/v1/entry?seen=completed&wait=55", &token);
    let closing = async {
        assert_eq!(published.close().await.status(), StatusCode::OK);
        Instant::now()
    };

    let pool = &published.instance.database.pool;
    let (answered, closed_at) = told_of(pool, waiting, closing).await;

    let returned_at = Instant::now();
    let answered: Value = answered.json();
    assert_eq!(answered["state"], "completed");
    assert_eq!(answered["examination_state"], "closed");
    assert!(returned_at.duration_since(closed_at) < Duration::from_secs(2));
}

/// platform/admission#Time that elapses while the page asks nothing
/// platform/admission#Termination while the page asks nothing
#[tokio::test]
async fn an_entry_token_reads_whether_the_candidate_staff_or_the_time_ended_the_attempt() {
    let published = Published::of_package(&timed_package(1..=2, 15), 3).await;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let mut tokens = Vec::new();
    for entry in &entries {
        tokens.push(published.started(*entry).await);
    }

    let (session, attempt) = taken_attempt(&published, &tokens[0]).await;
    end(&session, &attempt).await;
    let terminated = published
        .act(&format!("entries/{}/termination", entries[1]))
        .await;

    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    assert_eq!(published.attempt_end(&tokens[0]).await, "ended");
    assert_eq!(published.attempt_end(&tokens[1]).await, "terminated");
    assert_eq!(
        published.attempt_end(&tokens[2]).await,
        "time_limit_elapsed"
    );
}

/// platform/admission#Test that its CAT engine ends
#[tokio::test]
async fn an_entry_token_reads_that_the_engine_ended_the_attempt() {
    let engine = TestCatEngine::start().await;
    let published = Draft::of(&adaptive_package(&engine))
        .await
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    for item in ["A1", "A2", "A3"] {
        presented(&token, &attempt, item).await;
        let next = json!({ "save": format!("after-{item}"), "from": item, "move": "next" });
        let path = ["v1", "attempts", attempt.as_str(), "moves"];
        send_as_candidate(&token, Method::POST, &path, Some(next)).await;
    }

    assert_eq!(published.attempt_end(&entry_token).await, "section_ended");
}

/// platform/admission#Start of an examination
#[tokio::test]
async fn every_waiting_entry_is_admitted_and_none_has_an_attempt_until_its_start() {
    let published = Published::with_entries(200).await;
    for (entry, _) in &published.codes {
        published.enter(*entry).await;
    }

    let answer = published
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", published.examination),
            &published.session,
            None,
        )
        .await
        .json_with(StatusCode::OK);

    assert_eq!(answer, json!({ "admitted": 200, "not_admitted": [] }));
    assert_eq!(published.attempts(None).await, []);
    let admitted: i64 = sqlx::query_scalar("SELECT count(*) FROM entries WHERE state = 'admitted'")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries");
    assert_eq!(admitted, 200);
}

/// platform/admission#Candidate who comes as everyone is admitted
#[tokio::test]
async fn an_admission_that_names_entries_admits_those_alone() {
    let published = Published::with_entries(4).await;
    let entries: Vec<_> = published.codes.iter().map(|(entry, _)| *entry).collect();
    for entry in &entries[..3] {
        published.enter(*entry).await;
    }

    let answer = published
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", published.examination),
            &published.session,
            &json!({ "entries": [entries[0], entries[1], entries[3]] }),
        )
        .await
        .json_with(StatusCode::OK);

    assert_eq!(answer["admitted"], 2);
    let refused = answer["not_admitted"].as_array().expect("the refusals");
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["entry"], json!(entries[3]));
    assert_eq!(refused[0]["reason"], "entry_not_waiting");
    let waiting: Vec<String> =
        sqlx::query_scalar("SELECT state::text FROM entries WHERE state = 'waiting'")
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the entries");
    assert_eq!(waiting.len(), 1);
}

/// platform/admission#Answer of the start lost
#[tokio::test]
async fn a_start_repeated_after_its_answer_was_lost_continues_the_attempt_it_started() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let lost: Value = published.start(&token).await.json();

    let repeated = published.start(&token).await;

    assert_eq!(repeated.status(), StatusCode::OK);
    let repeated: Value = repeated.json();
    assert_eq!(repeated["attempt"], lost["attempt"]);
    assert_eq!(attempt_state(&repeated).await, StatusCode::OK);
    assert_eq!(attempt_state(&lost).await, StatusCode::UNAUTHORIZED);
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// platform/admission#Two presses at once
#[tokio::test]
async fn two_starts_at_once_are_answered_with_one_attempt() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    let (first, second) = tokio::join!(published.start(&token), published.start(&token));

    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    assert_eq!(second.status(), StatusCode::OK, "{}", second.text());
    assert_eq!(
        first.json::<Value>()["attempt"],
        second.json::<Value>()["attempt"]
    );
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// platform/admission#Start while waiting
#[tokio::test]
async fn a_waiting_entry_starts_no_attempt() {
    let published = Published::with_entries(1).await;
    let token = published.enter(published.entry()).await;

    let refused = published.start(&token).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "entry_not_admitted");
    assert_eq!(published.attempts(None).await, []);
}

/// platform/admission#Start after the end of admission
#[tokio::test]
async fn a_start_after_the_end_of_admission_is_refused_and_starts_no_attempt() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    pass(
        &published.instance,
        time::Duration::hours(4) + time::Duration::seconds(1),
    )
    .await;

    let refused = published.start(&token).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "admission_closed");
    assert_eq!(published.attempts(None).await, []);
}

/// Whether the entry of `token` reads that its examination is suspended.
async fn is_told_suspended(published: &Published, token: &str) -> bool {
    let read = published
        .as_candidate(Method::GET, "/v1/entry", token)
        .await;
    read.json::<Value>()["examination_suspended"] == true
}

/// platform/admission#Start during a suspension of the examination
/// platform/admission#Examination suspended before the start
#[tokio::test]
async fn a_start_during_a_suspension_is_refused_until_the_resumption() {
    let files = timed_package(1..=2, 5400);
    let published = Published::of_package(&files, 2).await;
    let (writing, late) = (published.codes[0].0, published.codes[1].0);
    let writer = published.enter(writing).await;
    let token = published.enter(late).await;
    for entry in [writing, late] {
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    }
    assert_eq!(published.start(&writer).await.status(), StatusCode::OK);
    assert_eq!(published.act("suspension").await.status(), StatusCode::OK);

    let refused = published.start(&token).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "examination_suspended");
    assert!(is_told_suspended(&published, &token).await);
    assert_eq!(published.attempts(None).await, [AttemptState::Suspended]);
    assert_eq!(published.act("resumption").await.status(), StatusCode::OK);
    assert!(!is_told_suspended(&published, &token).await);
    let started = published.start(&token).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    let access: Value = started.json();
    let attempt = published
        .kernel
        .get_attempt(&AttemptId::from(
            access["attempt"].as_str().expect("an attempt").to_owned(),
        ))
        .await
        .expect("the attempt");
    assert_eq!(attempt.state, AttemptState::InProgress);
    let remaining = attempt.remaining_times[0].seconds;
    assert!(
        (5340.0..=5400.0).contains(&remaining),
        "{remaining} seconds left"
    );
}

/// An examination of one timed attempt, whose start the kernel makes while
/// an invigilator suspends the examination, and which the kernel is then
/// unreachable to suspend; with the entry token of its candidate.
async fn started_in_a_suspension(proxy: &RecordingProxy) -> (Published, String) {
    let files = timed_package(1..=2, 5400);
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let held = proxy.hold("/attempts");
    let (started, ()) = tokio::join!(published.start(&token), async {
        held.arrived().await;
        assert_eq!(published.act("suspension").await.status(), StatusCode::OK);
        proxy.stop_after("/never", 0);
        held.release();
    });
    assert_eq!(
        started.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        started.text()
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    (published, token)
}

/// platform/invigilation#Kernel lost after a start in a suspension
#[tokio::test]
async fn a_start_sent_again_after_its_suspension_failed_takes_a_suspended_attempt() {
    let proxy = RecordingProxy::start().await;
    let (published, token) = started_in_a_suspension(&proxy).await;

    let still_lost = published.start(&token).await;
    proxy.restart();
    let started_again = published.start(&token).await;

    assert_eq!(still_lost.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        started_again.status(),
        StatusCode::OK,
        "{}",
        started_again.text()
    );
    assert_eq!(published.attempts(None).await, [AttemptState::Suspended]);
    assert_eq!(published.act("resumption").await.status(), StatusCode::OK);
    assert_eq!(published.start(&token).await.status(), StatusCode::OK);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// The kernel suspends the attempt after the resumption, which the assessment
/// platform then makes again: the record of the entry names it for both, and
/// the invigilator for the suspension they ask for later.
///
/// platform/invigilation#Resumed before the suspension reached the kernel
#[tokio::test]
async fn a_suspension_the_resumption_overtook_leaves_the_attempt_in_progress() {
    let proxy = RecordingProxy::start().await;
    let (published, token) = started_in_a_suspension(&proxy).await;
    proxy.restart();
    published.act("resumption").await;

    let started_again = published.start(&token).await;

    assert_eq!(
        started_again.status(),
        StatusCode::OK,
        "{}",
        started_again.text()
    );
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
    let entry = format!("entries/{}", published.entry());
    let suspended = published.act(&format!("{entry}/suspension")).await;
    assert_eq!(suspended.status(), StatusCode::OK, "{}", suspended.text());
    let path = format!("/v1/examinations/{}/{entry}/record", published.examination);
    let record = published.instance.read(&path, &published.session).await;
    let invigilator = &published.instance.read("/v1/me", &published.session).await["id"];
    let interventions: Vec<(&Value, &Value)> = record["happenings"]
        .as_array()
        .expect("the record")
        .iter()
        .filter(|happening| {
            ["suspended", "resumed"]
                .map(Value::from)
                .contains(&happening["type"])
        })
        .map(|happening| (&happening["type"], &happening["actor"]))
        .collect();
    let platform = &json!("assessment_platform");
    assert_eq!(
        interventions,
        [
            (&json!("suspended"), platform),
            (&json!("resumed"), platform),
            (&json!("suspended"), invigilator),
        ]
    );
}

/// The suspension of every attempt lists them in the transaction that
/// records it. One not committed yet, which lists no attempt of a start
/// recorded meanwhile, is seen by the start.
#[tokio::test]
async fn a_start_recorded_while_the_suspension_commits_is_suspended() {
    let published = Published::of_package(&timed_package(1..=2, 5400), 1).await;
    let token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let pool = &published.instance.database.pool;
    let mut suspending = pool.begin().await.expect("a transaction");
    // As a suspension updates it, whose lock lets a start read what it
    // starts with.
    sqlx::query("UPDATE examinations SET suspended = true")
        .execute(&mut *suspending)
        .await
        .expect("the examination suspended");

    let (started, ()) = tokio::join!(published.start(&token), async {
        wait_for_locks(pool, 1).await;
        suspending.commit().await.expect("the suspension commits");
    });

    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    assert_eq!(published.attempts(None).await, [AttemptState::Suspended]);
}

/// The kernel has started the attempt, and its start waits to be recorded,
/// as an invigilator suspends the examination.
#[tokio::test]
async fn a_suspension_asked_while_a_start_is_recorded_suspends_its_attempt() {
    let published = Published::of_package(&timed_package(1..=2, 5400), 1).await;
    let token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let pool = &published.instance.database.pool;
    let mut held = pool.begin().await.expect("a transaction");
    // Whoever holds the entry lets a start read it, and not record it.
    sqlx::query("SELECT FROM entries FOR SHARE")
        .execute(&mut *held)
        .await
        .expect("the entry held");

    let (started, suspended) = tokio::join!(published.start(&token), async {
        wait_for_locks(pool, 1).await;
        let mut suspending = pin!(published.act("suspension"));
        // The suspension is answered beside the start, or waits as it does.
        let answered = tokio::select! {
            answered = &mut suspending => Some(answered),
            () = wait_for_locks(pool, 2) => None,
        };
        held.commit().await.expect("the entry let go");
        match answered {
            Some(answered) => answered,
            None => suspending.await,
        }
    });

    assert_eq!(suspended.status(), StatusCode::OK, "{}", suspended.text());
    assert!(
        [StatusCode::OK, StatusCode::CONFLICT].contains(&started.status()),
        "{}",
        started.text()
    );
    assert!(
        !published
            .attempts(None)
            .await
            .contains(&AttemptState::InProgress),
        "no attempt goes on in a suspended examination: {}",
        started.text()
    );
}

/// The kernel starts the attempt, and its answer is lost.
#[tokio::test]
async fn a_start_whose_kernel_answer_is_lost_has_one_attempt_once_repeated() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let answer = proxy.hold_answer("/attempts");
    let (lost, ()) = tokio::join!(published.start(&token), async {
        answer.arrived().await;
        answer.refuse(json!({
            "type": "about:blank", "title": "Internal Server Error", "status": 500,
            "code": "internal_error", "detail": "the answer is lost",
        }));
    });
    assert!(lost.status().is_server_error(), "{}", lost.text());

    let repeated = published.start(&token).await;

    assert_eq!(repeated.status(), StatusCode::OK, "{}", repeated.text());
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// platform/admission#Page reloaded
#[tokio::test]
async fn a_second_candidate_session_token_revokes_the_first() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    let early = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
        .await;
    assert_eq!(early.status(), StatusCode::CONFLICT);
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    assert_eq!(published.start(&token).await.status(), StatusCode::OK);

    let mut issued = Vec::new();
    for _ in 0..2 {
        let answer = published
            .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
            .await;
        assert_eq!(answer.status(), StatusCode::OK);
        issued.push(answer.json::<Value>());
    }

    let kernel_url = provatia_kernel_testing::kernel_url();
    assert_eq!(issued[0]["kernel_url"], kernel_url.as_str());
    assert_eq!(issued[0]["attempt"], issued[1]["attempt"]);
    assert_eq!(attempt_state(&issued[0]).await, StatusCode::UNAUTHORIZED);
    assert_eq!(attempt_state(&issued[1]).await, StatusCode::OK);
}

/// platform/admission#Before the start
#[tokio::test]
async fn an_admitted_entry_obtains_no_candidate_session_token_before_its_start() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
        .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "attempt_not_started");
    assert_eq!(published.attempts(None).await, []);
}

/// platform/admission#Code entered again before the start
#[tokio::test]
async fn a_code_entered_again_before_the_start_ends_the_entry_token_that_would_start() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let first = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    let (entered, second) = published.entered(entry).await;

    assert_eq!(entered["state"], "waiting");
    let refused = published.start(&first).await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(published.attempts(None).await, []);
    let waiting = published
        .as_candidate(Method::GET, "/v1/entry", &second)
        .await;
    assert_eq!(waiting.json::<Value>()["state"], "waiting");
}

/// The status of the kernel's answer to the candidate's read of the
/// attempt's state with the candidate session token of `access`.
async fn attempt_state(access: &Value) -> StatusCode {
    let attempt = access["attempt"].as_str().expect("an attempt");
    let token = access["candidate_session_token"]
        .as_str()
        .expect("a candidate session token");
    provatia_kernel_testing::candidate_status(token, &["v1", "attempts", attempt, "state"]).await
}

/// platform/api-conventions#Failure after the kernel acted
#[tokio::test]
async fn a_start_repeated_after_a_failed_commit_has_the_one_attempt() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);

    published
        .instance
        .database
        .fail_commits_writing("entry_attempts")
        .await;
    let failed = published.start(&token).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    published
        .instance
        .database
        .allow_commits_writing("entry_attempts")
        .await;
    let repeated = published.start(&token).await;

    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
    let candidate: String = sqlx::query_scalar("SELECT candidate FROM candidate_records")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the candidate identifier");
    assert_eq!(
        published
            .attempts(Some(&CandidateId::from(candidate)))
            .await,
        [AttemptState::InProgress]
    );
}

/// platform/api-conventions#Kernel busy for a moment
#[tokio::test]
async fn a_start_the_kernel_is_too_busy_for_once_is_sent_again_and_starts_one_attempt() {
    let proxy = RecordingProxy::start().await;
    let published = Published::through(
        proxy.url().as_str(),
        &provatia_service_testing::content::files(),
        1,
    )
    .await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let held = proxy.hold("/attempts");

    let (started, ()) = tokio::join!(published.start(&token), async {
        held.arrived().await;
        held.refuse_once(json!({
            "type": "about:blank", "title": "Service Unavailable", "status": 503,
            "code": "temporarily_unavailable", "detail": "the database did not answer in time",
        }));
    });

    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// The follower revokes the candidate session tokens of a completed
/// attempt; a token asked for afterwards is refused, and none survives.
#[tokio::test]
async fn a_completed_attempt_is_given_no_candidate_session_token() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let access: Value = published.start(&token).await.json();
    let attempt = access["attempt"].as_str().expect("an attempt");
    send_as_candidate(
        access["candidate_session_token"]
            .as_str()
            .expect("a candidate session token"),
        Method::POST,
        &["v1", "attempts", attempt, "end"],
        None,
    )
    .await;

    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
        .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "entry_not_admitted");
    assert_eq!(attempt_state(&access).await, StatusCode::UNAUTHORIZED);
}

/// platform/audit#Admission by an invigilator
#[tokio::test]
async fn an_admission_is_recorded_with_its_time_its_invigilator_and_its_entry() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    published.enter(entry).await;
    let invigilator = published
        .staff_session("budi@example.org", &[Role::Invigilator])
        .await;
    let before = database_now(&published.instance.database.pool).await;

    let admitted = published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/entries/{entry}/admission",
                published.examination
            ),
            &invigilator,
            None,
        )
        .await;
    let after = database_now(&published.instance.database.pool).await;

    assert_eq!(admitted.status(), StatusCode::OK);
    let me = published
        .instance
        .get("/v1/me", &invigilator)
        .await
        .json_with(StatusCode::OK);
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let records = published
        .instance
        .get("/v1/audit-records?action=entry.admit", &administrator)
        .await
        .json_with(StatusCode::OK);
    let record = &records["data"][0];
    assert_eq!(record["actor"], me["id"]);
    assert_eq!(record["resource"], entry.to_string());
    let recorded_at =
        OffsetDateTime::parse(record["recorded_at"].as_str().expect("a time"), &Rfc3339)
            .expect("an RFC 3339 time");
    assert!(
        (before..=after).contains(&recorded_at),
        "{before} {recorded_at} {after}"
    );
}

/// An examination of the planets test with `entries` entries, admitted
/// automatically, published.
async fn admitting_automatically(entries: usize) -> Published {
    let mut members = open_window();
    members["admitted_by"] = json!("automatic");
    Published::of_members(
        (&provatia_service_testing::content::files(), entries),
        &members,
    )
    .await
}

/// platform/admission#Examination taken when the candidate chooses
/// platform/admission#Examination that admits automatically
/// platform/events#Automatic admission
#[tokio::test]
async fn an_access_code_of_an_examination_that_admits_automatically_admits_its_entry() {
    let published = admitting_automatically(1).await;
    let entry = published.entry();

    let (entered, token) = published.entered(entry).await;

    assert_eq!(entered["state"], "admitted");
    assert_eq!(entered["admitted_by"], "automatic");
    assert_eq!(entered["attempt_open"], false);
    assert_eq!(published.attempts(None).await, []);
    let events: Vec<(String, String)> =
        sqlx::query_as("SELECT type, actor FROM events WHERE resource = $1 ORDER BY sequence")
            .bind(entry.to_string())
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the events");
    let named = |kind: &str, actor: &str| (kind.to_owned(), actor.to_owned());
    assert_eq!(
        events,
        [
            named("entry.added", "staff_member"),
            named("entry.admitted", "candidate"),
        ]
    );
    let started = published.start(&token).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    assert_eq!(published.entries().await[0]["attempt_count"], 1);
}

/// platform/admission#Candidate moves to another computer in an examination that admits automatically
#[tokio::test]
async fn a_candidate_who_moves_under_automatic_admission_goes_on_at_once_and_the_first_browser_stops()
 {
    let published = admitting_automatically(1).await;
    let entry = published.entry();
    let first = published.enter(entry).await;
    let access: Value = published.start(&first).await.json();

    let (entered, second) = published.entered(entry).await;

    assert_eq!(entered["state"], "admitted");
    assert_eq!(entered["attempt_open"], true);
    let taken = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &second)
        .await;
    assert_eq!(taken.status(), StatusCode::OK, "{}", taken.text());
    let taken: Value = taken.json();
    assert_eq!(taken["attempt"], access["attempt"]);
    assert_eq!(attempt_state(&taken).await, StatusCode::OK);
    assert_eq!(attempt_state(&access).await, StatusCode::UNAUTHORIZED);
    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &first)
        .await;
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(published.attempts(None).await, [AttemptState::InProgress]);
}

/// platform/entries#Another candidate let in with the code during the attempt
#[tokio::test]
async fn a_replaced_code_shuts_out_whom_it_admitted_to_the_attempt_of_another() {
    let published = admitting_automatically(1).await;
    let entry = published.entry();
    let first = published.enter(entry).await;
    let access: Value = published.start(&first).await.json();
    let other = published.enter(entry).await;

    let code = published.replace_code(entry).await;

    let refused = published.start(&other).await;
    assert_eq!(
        refused.status(),
        StatusCode::UNAUTHORIZED,
        "{}",
        refused.text()
    );
    assert_eq!(attempt_state(&access).await, StatusCode::OK);
    let entered = published.instance.enter(&code).await;
    let entered = entered.json_with(StatusCode::CREATED);
    let again = entered["entry_token"].as_str().expect("an entry token");
    let taken: Value = published.start(again).await.json();
    assert_eq!(taken["attempt"], access["attempt"]);
}
