//! Following the kernel's event log: a completed attempt completes its
//! entry, revokes its candidate session tokens, and creates its responses
//! to mark, once whatever instance reads the event.

use std::time::Duration;

use provatia_kernel_client::{
    AttemptId, AttemptQuery, AttemptState, CandidateId, Client, CreateDelivery, EventQuery,
    ItemVersion, OutcomeScore, QtiValue, ReviewPolicy, StartAttempt, SupplyScores,
};
use provatia_kernel_testing::IssuedCredential;
use provatia_kernel_testing::recording::{Held, Recorded, RecordingProxy};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::instance::{Answer, Instance, wait_for_locks};
use crate::support::{
    LateFollower, Published, SCOPES, Unserved, answer_deleted, essay_package, from_now,
    hold_next_page, kernel, open_window, the_attempt, within, write_essay_and_end,
};

/// How soon after the kernel records a completion its entry is completed
/// (`specs/platform/admission` "Completion").
const COMPLETION_DEADLINE: Duration = Duration::from_secs(10);

/// Whether every one of the entries of `published` is `completed`.
async fn all_completed(published: &Published) -> bool {
    let open: i64 = sqlx::query_scalar("SELECT count(*) FROM entries WHERE state <> 'completed'")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries");
    open == 0
}

/// The candidate session token, and the attempt, that the admitted `entry`
/// of `published` takes, entered and admitted for it.
async fn admitted(
    published: &Published,
    entry: provatia_platform::id::EntryId,
) -> (String, String) {
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", &token)
        .await
        .json();
    (
        access["candidate_session_token"]
            .as_str()
            .expect("a candidate session token")
            .to_owned(),
        access["attempt"].as_str().expect("an attempt").to_owned(),
    )
}

/// platform/admission#Candidate ends the attempt
#[tokio::test]
async fn an_attempt_the_candidate_ends_completes_its_entry_and_its_tokens() {
    let published = Published::with_entries(1).await;
    let (token, attempt) = admitted(&published, published.entry()).await;

    provatia_kernel_testing::send_as_candidate(
        &token,
        Method::POST,
        &["v1", "attempts", &attempt, "end"],
        None,
    )
    .await;

    within(COMPLETION_DEADLINE, || all_completed(&published)).await;
    assert_eq!(
        provatia_kernel_testing::candidate_status(&token, &["v1", "attempts", &attempt, "state"])
            .await,
        StatusCode::UNAUTHORIZED
    );
    let listed = &published.entries().await[0];
    assert_eq!(listed["state"], "completed");
}

/// Whether `started`, the answer to a start whose attempt has ended since,
/// gives the attempt or says that it is completed.
fn answers(started: &Answer) -> bool {
    match started.status() {
        StatusCode::OK => true,
        StatusCode::CONFLICT => started.json::<Value>()["code"] == "entry_not_admitted",
        _ => false,
    }
}

/// Returns once the one entry of `published` is completed, within the
/// deadline, and checks that its attempt was started, completed, and
/// finalized once each.
async fn completed_once(published: &Published) {
    let happened = async || -> Vec<String> {
        sqlx::query_scalar(
            "SELECT type FROM events
             WHERE type IN ('attempt.started', 'entry.completed', 'result.finalized')
             ORDER BY sequence",
        )
        .fetch_all(&published.instance.database.pool)
        .await
        .expect("the events")
    };
    within(COMPLETION_DEADLINE, || all_completed(published)).await;
    within(COMPLETION_DEADLINE, async || {
        happened()
            .await
            .iter()
            .any(|kind| kind == "result.finalized")
    })
    .await;
    assert_eq!(
        happened().await,
        ["attempt.started", "entry.completed", "result.finalized"]
    );
}

/// An examination of one entry, admitted, whose start waits for the kernel's
/// answer until the test releases it.
struct Starting {
    proxy: RecordingProxy,
    published: Published,
    entry_token: String,
}

impl Starting {
    async fn new() -> Self {
        let proxy = RecordingProxy::start().await;
        let files = provatia_service_testing::content::files();
        let published = Published::through(proxy.url().as_str(), &files, 1).await;
        let entry = published.entry();
        let entry_token = published.enter(entry).await;
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
        Self {
            proxy,
            published,
            entry_token,
        }
    }

    /// Starts the attempt, does `meanwhile` with the kernel's answer, which
    /// is held back, and returns the platform's.
    async fn start(&self, meanwhile: impl AsyncFnOnce(Held)) -> Answer {
        let held = self.proxy.hold_answer("/attempts");
        let (started, ()) = tokio::join!(self.published.start(&self.entry_token), async {
            held.arrived().await;
            meanwhile(held).await;
        });
        started
    }

    /// Has the kernel end the one attempt of the delivery.
    async fn terminate(&self) {
        let kernel = &self.published.kernel;
        let listed = kernel
            .list_attempts(&self.published.delivery, &AttemptQuery::default())
            .await
            .expect("the delivery's attempts");
        kernel
            .terminate_attempt(&listed.data[0].id, "ended-at-once")
            .await
            .expect("the attempt ends");
    }

    /// Locks the entry until the transaction returned ends.
    async fn lock(&self) -> sqlx::Transaction<'static, sqlx::Postgres> {
        let pool = &self.published.instance.database.pool;
        let mut locking = pool.begin().await.expect("a transaction");
        sqlx::query("SELECT FROM entries FOR UPDATE")
            .execute(&mut *locking)
            .await
            .expect("the entry is locked");
        locking
    }
}

/// platform/admission#Attempt completed before its start is recorded
#[tokio::test]
async fn an_attempt_whose_completion_is_read_before_its_start_is_recorded_completes_its_entry() {
    let starting = Starting::new().await;
    let started = starting
        .start(async |answer| {
            starting.terminate().await;
            within(COMPLETION_DEADLINE, || all_completed(&starting.published)).await;
            answer.release();
        })
        .await;
    assert_eq!(started.status(), StatusCode::CONFLICT, "{}", started.text());
    assert!(answers(&started), "{}", started.text());
    completed_once(&starting.published).await;
}

/// platform/admission#Attempt completed before its start is recorded
#[tokio::test]
async fn an_attempt_whose_completion_is_read_after_its_start_is_recorded_completes_its_entry() {
    let starting = Starting::new().await;
    let started = starting.start(async |answer| answer.release()).await;
    assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
    starting.terminate().await;
    completed_once(&starting.published).await;
}

/// The start and the follower wait for the entry at the same moment, the
/// start first.
///
/// platform/admission#Attempt completed before its start is recorded
#[tokio::test]
async fn a_start_recorded_as_its_completion_is_read_completes_its_entry_once() {
    let starting = Starting::new().await;
    let started = starting
        .start(async |answer| {
            let pool = &starting.published.instance.database.pool;
            let locking = starting.lock().await;
            answer.release();
            wait_for_locks(pool, 1).await;
            starting.terminate().await;
            wait_for_locks(pool, 2).await;
            locking.commit().await.expect("the entry is unlocked");
        })
        .await;
    assert!(answers(&started), "{}", started.text());
    completed_once(&starting.published).await;
}

/// The follower and the start wait for the entry at the same moment, the
/// follower first.
///
/// platform/admission#Attempt completed before its start is recorded
#[tokio::test]
async fn a_completion_read_as_its_start_is_recorded_completes_its_entry_once() {
    let starting = Starting::new().await;
    let started = starting
        .start(async |answer| {
            let pool = &starting.published.instance.database.pool;
            let locking = starting.lock().await;
            starting.terminate().await;
            wait_for_locks(pool, 1).await;
            answer.release();
            wait_for_locks(pool, 2).await;
            locking.commit().await.expect("the entry is unlocked");
        })
        .await;
    assert!(answers(&started), "{}", started.text());
    completed_once(&starting.published).await;
}

/// Starts the attempt of the entry token `token` in the kernel, whose start
/// the platform fails to record.
async fn start_unrecorded(published: &Published, token: &str) {
    let database = &published.instance.database;
    database.fail_commits_writing("entry_attempts").await;
    let failed = published.start(token).await;
    database.allow_commits_writing("entry_attempts").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

/// platform/admission#Close after a start that failed
#[tokio::test]
async fn an_attempt_a_close_ends_before_its_start_is_recorded_is_none_of_its_entry() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let files = provatia_service_testing::content::files();
    let mut members = open_window();
    members["attempt_limit"] = json!(2);
    let published = Published::on(instance, (&files, 1), &members).await;
    let entry = published.entry();
    let (_, first) = admitted(&published, entry).await;
    let ended = published
        .kernel
        .terminate_attempt(&AttemptId::from(first.clone()), "first")
        .await;
    ended.expect("the first attempt ends");
    published.completed(1).await;
    let second = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    start_unrecorded(&published, &second).await;

    let terminated = proxy.hold_answer("/termination");
    let (closed, ()) = tokio::join!(published.close(), async {
        terminated.arrived().await;
        let log = published.kernel.read_events(&EventQuery::default()).await;
        let last = log.expect("the kernel's log").position;
        within(COMPLETION_DEADLINE, async || {
            applied(&published.instance).await.as_deref() == Some(last.as_str())
        })
        .await;
        terminated.release();
    });

    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(published.entries().await[0]["state"], "completed");
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let results = published.instance.read(&path, &administrator).await;
    let attempts = results["data"][0]["attempts"].as_array();
    let attempts: Vec<&Value> = attempts
        .expect("the attempts")
        .iter()
        .map(|attempt| &attempt["attempt"])
        .collect();
    assert_eq!(attempts, [&json!(first)]);
}

/// platform/admission#Close asked for during a start
#[tokio::test]
async fn a_start_the_kernel_answers_while_a_close_is_carried_out_is_refused() {
    let Starting {
        proxy,
        published,
        entry_token,
    } = Starting::new().await;
    let started = proxy.hold_answer("/attempts");
    let answered = Notify::new();

    let (start, closed) = tokio::join!(
        async {
            let start = published.start(&entry_token).await;
            answered.notify_one();
            start
        },
        async {
            started.arrived().await;
            let terminated = proxy.hold_answer("/termination");
            let meanwhile = async {
                terminated.arrived().await;
                started.release();
                answered.notified().await;
                terminated.release();
            };
            tokio::join!(published.close(), meanwhile).0
        }
    );

    assert_eq!(start.status(), StatusCode::CONFLICT, "{}", start.text());
    assert_eq!(start.json::<Value>()["code"], "admission_closed");
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(published.entries().await[0]["state"], "absent");
}

/// platform/admission#End of the delivery after a start that failed
#[tokio::test]
async fn an_attempt_that_ends_with_its_delivery_before_its_start_is_recorded_is_none_of_its_entry()
{
    end_unrecorded(async |page, _| page.release()).await;
}

/// platform/admission#End of the delivery after a start that failed: the
/// kernel has deleted the events of both.
#[tokio::test]
async fn an_attempt_found_completed_in_a_closed_delivery_is_none_of_its_entry() {
    end_unrecorded(async |page, kernel| {
        answer_deleted(&page, kernel).await;
    })
    .await;
}

/// Has the kernel end the delivery with an attempt whose start is not
/// recorded, before it answers the follower as `answer` says.
async fn end_unrecorded(answer: impl AsyncFnOnce(Held, &Client)) {
    let Starting {
        proxy,
        published,
        entry_token,
    } = Starting::new().await;
    start_unrecorded(&published, &entry_token).await;
    let page = hold_next_page(&proxy).await;
    let of_none = attempt_of_no_entry(&published).await;
    let ended = published.kernel.terminate_attempt(&of_none, "none").await;
    ended.expect("the attempt ends");
    page.arrived().await;
    let end = from_now(time::Duration::seconds(4));
    let ending = published
        .change(&json!({ "closes_at": end, "ends_at": end }))
        .await;
    assert_eq!(ending.status(), StatusCode::OK, "{}", ending.text());
    within(Duration::from_secs(30), async || {
        published.attempts(None).await == [AttemptState::Completed; 2]
    })
    .await;
    answer(page, &published.kernel).await;

    within(COMPLETION_DEADLINE, async || {
        published.read().await["state"] == "closed"
    })
    .await;
    assert_eq!(published.entries().await[0]["state"], "absent");
}

/// platform/marking#Essay in a completed attempt
#[tokio::test]
async fn each_completed_attempt_has_a_response_to_mark_of_its_essay() {
    let published = Published::of_package(&essay_package(), 30).await;
    let mut entry_tokens = Vec::new();
    for (entry, _) in &published.codes {
        entry_tokens.push(published.enter(*entry).await);
    }
    published
        .instance
        .post(
            &format!("/v1/examinations/{}/admission", published.examination),
            &published.session,
            None,
        )
        .await
        .json_with(StatusCode::OK);

    for entry_token in &entry_tokens {
        write_essay_and_end(&published, entry_token).await;
    }

    within(COMPLETION_DEADLINE * 3, || all_completed(&published)).await;
    let responses: Vec<(String, Vec<String>, String)> =
        sqlx::query_as("SELECT item_key, outcomes, state FROM responses")
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the responses to mark");
    assert_eq!(responses.len(), 30);
    assert!(
        responses.iter().all(|(key, outcomes, state)| key == "ESSAY"
            && outcomes == &["SCORE".to_owned()]
            && state == "awaiting_first"),
        "{responses:?}"
    );
    let created: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'response.created'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the events");
    assert_eq!(created, 30);
}

/// platform/operations#Event read twice
#[tokio::test]
async fn an_event_two_instances_read_has_one_effect() {
    let published = Published::with_entries(1).await;
    let entry = published.entry();
    let (_, attempt) = admitted(&published, entry).await;
    let second_instance = LateFollower::start(&published.instance).await;

    published
        .kernel
        .terminate_attempt(&AttemptId::from(attempt), "terminate")
        .await
        .expect("the attempt terminated");

    within(COMPLETION_DEADLINE, || all_completed(&published)).await;
    second_instance.read().await;
    let events: Vec<(String, Value)> = sqlx::query_as(
        "SELECT actor, state FROM events WHERE type = 'entry.completed' AND resource = $1",
    )
    .bind(entry.to_string())
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, "assessment_platform");
    assert_eq!(events[0].1["state"], json!("completed"));
}

/// Ends each of `attempts` in the kernel, all but the first once the
/// follower of `published`, which reaches the kernel through `proxy`, has
/// asked for the page after the first, which it reads once it is released.
async fn complete_in_a_page(
    published: &Published,
    proxy: &RecordingProxy,
    attempts: &[AttemptId],
) -> Held {
    let complete = async |attempt: &AttemptId| {
        published
            .kernel
            .terminate_attempt(attempt, attempt.as_str())
            .await
            .expect("the attempt terminated");
    };
    let page = hold_next_page(proxy).await;
    complete(&attempts[0]).await;
    page.arrived().await;
    for attempt in &attempts[1..] {
        complete(attempt).await;
    }
    page
}

#[tokio::test]
async fn a_completion_the_kernel_is_slow_to_serve_holds_back_no_other_of_its_page() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 4).await;
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        attempts.push(AttemptId::from(admitted(&published, *entry).await.1));
    }
    let page = complete_in_a_page(&published, &proxy, &attempts).await;
    let slow = proxy.hold("/candidate-session-tokens");
    page.release();

    slow.arrived().await;
    within(COMPLETION_DEADLINE, async || {
        let requests = proxy.recorded();
        let is_read = |request: &&Recorded| request.path.ends_with("/result");
        // That of the first completion, and those of two of the page's three.
        requests.iter().filter(is_read).count() == 3
    })
    .await;
    slow.release();

    within(COMPLETION_DEADLINE, || all_completed(&published)).await;
}

/// The kernel stops once it has said whose attempt the first event of a page
/// completes, which is no entry's: that event is not read again, and the
/// second is applied once the kernel answers.
#[tokio::test]
async fn the_events_before_one_the_kernel_fails_for_are_applied() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        attempts.push(AttemptId::from(admitted(&published, *entry).await.1));
    }
    let of_no_entry = attempt_of_no_entry(&published).await;
    attempts.insert(1, of_no_entry.clone());
    let page = complete_in_a_page(&published, &proxy, &attempts).await;
    let first = applied(&published.instance).await;
    proxy.stop_after(of_no_entry.as_str(), 1);
    page.release();

    within(Duration::from_secs(30), || async {
        applied(&published.instance).await != first
    })
    .await;
    assert!(!all_completed(&published).await);
    proxy.stop_after("/no-request", usize::MAX);

    within(Duration::from_secs(30), || all_completed(&published)).await;
}

/// The kernel answers, as after it has deleted its events, that the position
/// the follower stored has expired: the completion of one attempt of two and
/// the close of the delivery are read from the attempt and the delivery, and
/// the end of the other attempt from the log again.
///
/// platform/operations#Kernel events deleted before they are read
#[tokio::test]
async fn what_happened_in_the_kernel_is_read_again_once_its_events_are_deleted() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        attempts.push(AttemptId::from(admitted(&published, *entry).await.1));
    }
    let client = &published.kernel;
    let terminate = async |attempt: &AttemptId| {
        client
            .terminate_attempt(attempt, attempt.as_str())
            .await
            .expect("the attempt terminated");
    };
    // The first event has the follower store a position, after which its next
    // read is the one that comes too late.
    let page = hold_next_page(&proxy).await;
    terminate(&attempt_of_no_entry(&published).await).await;
    page.arrived().await;
    terminate(&attempts[0]).await;
    client
        .close_delivery(&published.delivery, "close")
        .await
        .expect("the delivery is closed");
    let last = answer_deleted(&page, client).await;

    let happened = async || -> Vec<String> {
        sqlx::query_scalar(
            "SELECT type FROM events
             WHERE type IN ('entry.completed', 'result.finalized', 'examination.closed')
             ORDER BY sequence",
        )
        .fetch_all(&published.instance.database.pool)
        .await
        .expect("the events")
    };
    within(COMPLETION_DEADLINE, async || {
        applied(&published.instance).await.as_deref() == Some(last.as_str())
    })
    .await;
    assert_eq!(
        happened().await,
        ["entry.completed", "result.finalized", "examination.closed"]
    );

    terminate(&attempts[1]).await;
    within(COMPLETION_DEADLINE, || all_completed(&published)).await;
    within(COMPLETION_DEADLINE, async || happened().await.len() == 5).await;
    assert_eq!(
        happened().await[3..],
        ["entry.completed", "result.finalized"]
    );
}

/// A score is corrected once the result is final, and the kernel deletes the
/// event of the correction before the platform reads it.
///
/// platform/operations#Score corrected in an event deleted before it is read
#[tokio::test]
async fn a_score_corrected_in_an_event_deleted_since_is_kept() {
    let proxy = RecordingProxy::start().await;
    let published = Published::through(proxy.url().as_str(), &essay_package(), 1).await;
    let (entry, _) = published.codes[0];
    let token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    write_essay_and_end(&published, &token).await;
    let attempt = the_attempt(&published).await;
    let kernel = &published.kernel;
    let supply = async |score: f64, key: &str| {
        let value = QtiValue(json!({ "base": { "float": score } }));
        let supplied = SupplyScores {
            scorer: "another client",
            explanation: None,
            scores: &[OutcomeScore {
                key: Some("ESSAY"),
                outcome: "SCORE",
                value: &value,
            }],
        };
        kernel
            .supply_external_scores(&attempt, &supplied, key)
            .await
            .expect("the kernel takes the score");
    };
    let kept = async || -> Option<(i32, f64, bool)> {
        sqlx::query_as(
            "SELECT result_revision, (numeric_outcomes ->> 'SCORE')::float8,
                    finalized_at IS NOT NULL
             FROM entry_attempts WHERE result_revision IS NOT NULL",
        )
        .fetch_optional(&published.instance.database.pool)
        .await
        .expect("what is kept of the result")
    };
    supply(4.0, "score").await;
    within(COMPLETION_DEADLINE, async || {
        kept().await == Some((2, 4.0, true))
    })
    .await;

    let page = hold_next_page(&proxy).await;
    let of_none = attempt_of_no_entry(&published).await;
    let ended = kernel.terminate_attempt(&of_none, "of-no-entry").await;
    ended.expect("the attempt ends");
    page.arrived().await;
    supply(5.0, "correction").await;
    answer_deleted(&page, kernel).await;

    within(COMPLETION_DEADLINE, async || {
        kept().await == Some((3, 5.0, true))
    })
    .await;
}

/// The instance that started an attempt stops before it records it, and the
/// kernel deletes the attempt's events before another reads them: the
/// attempt is found in its delivery.
///
/// platform/operations#Kernel events deleted before they are read
#[tokio::test]
async fn an_attempt_never_recorded_is_found_once_its_events_are_deleted() {
    let starting = Starting::new().await;
    let published = &starting.published;
    let kernel = &published.kernel;
    let page = hold_next_page(&starting.proxy).await;
    let of_none = attempt_of_no_entry(published).await;
    let ended = kernel.terminate_attempt(&of_none, "of-no-entry").await;
    ended.expect("the attempt ends");
    page.arrived().await;
    let candidate: String = sqlx::query_scalar("SELECT candidate FROM candidate_records")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the candidate");
    let candidate = CandidateId::from(candidate);
    let lost = kernel
        .start_attempt(&published.delivery, &StartAttempt::of(&candidate))
        .await
        .expect("an attempt");
    let ended = kernel.terminate_attempt(&lost.attempt.id, "lost").await;
    ended.expect("the attempt ends");
    answer_deleted(&page, kernel).await;
    completed_once(published).await;
}

/// An attempt of the delivery of `published` that no entry names.
pub(crate) async fn attempt_of_no_entry(published: &Published) -> AttemptId {
    let candidate = CandidateId::from("candidate-of-no-entry".to_owned());
    let started = published
        .kernel
        .start_attempt(&published.delivery, &StartAttempt::of(&candidate))
        .await;
    started.expect("an attempt").attempt.id
}

/// The position up to which the platform has applied the kernel's events.
async fn applied(instance: &Instance) -> Option<String> {
    sqlx::query_scalar("SELECT position FROM kernel_positions")
        .fetch_optional(&instance.database.pool)
        .await
        .expect("the position")
}

/// A tenant whose log says that a delivery was rescored, which has been
/// deleted since, is followed to the end of its log: the event is no
/// examination's.
#[tokio::test]
async fn the_rescoring_of_a_delivery_that_is_gone_is_passed_over() {
    let instance = Instance::start(provatia_kernel_testing::kernel_url().as_str()).await;
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let client = kernel(&credential);
    let import = async |key: &str, right: &str| {
        let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::files()
            .into_iter()
            .map(|(path, bytes)| {
                let text = String::from_utf8_lossy(&bytes);
                let keyed = text.replace("ChoiceB</qti-value>", &format!("{right}</qti-value>"));
                if path == "items/item-1.xml" {
                    (path, keyed.into_bytes())
                } else {
                    (path, bytes)
                }
            })
            .collect();
        client
            .import_package(provatia_service_testing::content::archive(&files), key)
            .await
            .expect("an import")
    };
    let imported = import("first", "ChoiceB").await;
    let corrected = import("second", "ChoiceA").await;
    let delivery = client
        .create_delivery(
            &CreateDelivery {
                test: &imported.tests[0].id,
                test_version: imported.tests[0].version,
                title: None,
                review_policy: ReviewPolicy::None,
                ends_at: None,
                end_waits_for_answers: false,
                answers_final_when_chosen: false,
                exposure_limit_percent: None,
                break_seconds: None,
                part_schedule: &[],
                time_warning_minutes: None,
                safe_exam_browser: None,
                cat_engine_credentials: &[],
            },
            "delivery",
        )
        .await
        .expect("a delivery");
    let item = corrected
        .items
        .iter()
        .find(|item| item.qti_identifier == "red-planet")
        .expect("the red planet item");
    let replacement = ItemVersion {
        item: item.id.clone(),
        version: item.version,
    };
    client
        .rescore_delivery(&delivery.id, &replacement, "rescore")
        .await
        .expect("a rescoring");
    let logged = async || {
        client
            .read_events(&EventQuery::default())
            .await
            .expect("the log")
    };
    within(Duration::from_secs(30), async || {
        let events = logged().await.data;
        events
            .iter()
            .any(|event| event.event_type == "delivery.rescored")
    })
    .await;
    client
        .delete_delivery(&delivery.id)
        .await
        .expect("the delivery is deleted");

    instance
        .database
        .bind_organization("Northfield Examinations Board", &credential.secret)
        .await;

    within(Duration::from_secs(30), async || {
        applied(&instance).await.as_deref() == Some(logged().await.position.as_str())
    })
    .await;
}
