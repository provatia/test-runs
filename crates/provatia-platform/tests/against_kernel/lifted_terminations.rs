//! The measure for misconduct taken back: the attempt has its rank, its row of
//! the score board, its score report, and its part in the scale of the cohort
//! scores, and the termination stays on record beside who lifted it.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_service_testing::content;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::annulment::annulment;
use crate::assembled_tests::planets_of_three_points;
use crate::candidate_exports::{document, exported};
use crate::cohort_scores::{
    PU_STD, cohort_package, computed, results, standardised, take, written,
};
use crate::instance::Answer;
use crate::interventions::{lose, settle};
use crate::release_at_completion::{answer, at_completion, read_results, started};
use crate::score_board::board;
use crate::score_reports::{issued, look_up, reports_once, with_reports};
use crate::support::{
    MISCONDUCT, Published, Unserved, attempts, end, hold_next_page, open_window, taken_attempt,
    within,
};
use crate::withdrawals::listed;

/// Why a termination is lifted.
const CLEARED: &str = "The telephone was the invigilator's own";

/// The answer to lifting the termination of `entry` with `session`, for
/// `reason`.
async fn lift(published: &Published, session: &str, entry: EntryId, reason: &str) -> Answer {
    let path = format!(
        "/v1/examinations/{}/entries/{entry}/termination-lifting",
        published.examination
    );
    let body = json!({ "reason": reason });
    published.instance.post(&path, session, &body).await
}

/// The members of an examination that gives its results at completion, with
/// ranks that candidates read, a score board, and score reports.
fn with_everything() -> Value {
    let mut members = with_reports();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    members["score_board"] = json!(true);
    members
}

/// The closed examination [`with_everything`] on an instance that reaches the
/// kernel at `kernel_url`, whose three candidates hold 2, 1, and no points; the
/// attempt of the first was terminated.
async fn closed(kernel_url: &str) -> Published {
    let instance = Unserved::new(kernel_url).await;
    let content = (&planets_of_three_points()[..], 3);
    let staff = &[Role::Administrator];
    let published = Published::as_staff(instance, content, &with_everything(), staff).await;
    for ((entry, _), correct) in published.codes.iter().zip([2, 1, 0]) {
        let entry_token = published.enter(*entry).await;
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        for (key, choice) in &[("I1", "ChoiceB"), ("I2", "ChoiceC")][..correct] {
            answer(&token, &attempt, key, choice).await;
        }
        if correct == 2 {
            let ended = published.act(&format!("entries/{entry}/termination")).await;
            assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
        } else {
            end(&token, &attempt).await;
        }
    }
    published.final_results(3).await;
    let closed = published.close().await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    published
}

/// The rank of each entry with how many are ranked, once they are computed.
async fn ranks(published: &Published) -> Vec<(Option<u64>, Option<u64>)> {
    published.compute_ranks().await;
    let ranks = listed(published, &published.session, "rank").await;
    ranks
        .iter()
        .map(|rank| (rank["rank"].as_u64(), rank["ranked"].as_u64()))
        .collect()
}

/// Whether each entry's first attempt is read as terminated.
async fn terminated(published: &Published) -> Vec<bool> {
    let attempts = listed(published, &published.session, "attempts").await;
    attempts
        .iter()
        .map(|attempts| attempts[0]["terminated"] == true)
        .collect()
}

/// What `happenings` tells of a termination and of its lifting, each with its
/// actor and its reason.
fn told(happenings: &Value) -> Vec<Value> {
    let kinds = [
        "terminated",
        "attempt.terminated",
        "attempt.termination_lifted",
    ];
    let happenings = happenings.as_array().expect("the happenings");
    happenings
        .iter()
        .filter(|told| kinds.contains(&told["type"].as_str().expect("a type")))
        .map(|told| json!([told["type"], told["actor"], told["stated_reason"]]))
        .collect()
}

/// What the report of the examination tells of terminations.
async fn reported(published: &Published) -> Vec<Value> {
    let path = format!("/v1/examinations/{}/report", published.examination);
    let report = published.instance.read(&path, &published.session).await;
    told(&report["happenings"])
}

/// How many audit records and events say that a termination was lifted, and
/// how many of all hold `reason`.
async fn recorded(published: &Published, reason: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM audit_records WHERE action = 'attempt.lift_termination'),
                (SELECT count(*) FROM events WHERE type = 'attempt.termination_lifted'),
                (SELECT count(*) FROM events WHERE strpos(state::text, $1) > 0)
                + (SELECT count(*) FROM audit_records AS record
                   WHERE strpos(record::text, $1) > 0)",
    )
    .bind(reason)
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records")
}

/// platform/invigilation#Candidate cleared after the release
/// platform/invigilation#Lifted by who held the examination
/// platform/invigilation#Lifted without a reason
/// platform/invigilation#Who lifted a termination, and why
/// platform/results#Attempt terminated and cleared
#[tokio::test]
async fn a_candidate_cleared_after_the_close_has_the_rank_the_report_and_the_page_of_the_others() {
    let published = closed(provatia_kernel_testing::kernel_url().as_str()).await;
    let (first, _) = published.codes[0];
    let (instance, administrator) = (&published.instance, &published.session);
    let entry_token = published.enter(first).await;
    let before = read_results(&published, &entry_token).await;
    assert_eq!(before["results"][0]["report_absence"], "terminated");
    assert_eq!(published.attempt_end(&entry_token).await, "terminated");
    let others = [(None, None), (Some(1), Some(2)), (Some(2), Some(2))];
    assert_eq!(ranks(&published).await, others);
    let invigilator = published
        .staff_session("joko@example.org", &[Role::Invigilator])
        .await;
    let refused = lift(&published, &invigilator, first, CLEARED).await;
    let refused = refused.json_with(StatusCode::FORBIDDEN);
    assert_eq!(refused["code"], "missing_scope");
    let detail = refused["detail"].as_str().expect("a detail");
    assert!(detail.contains("results:release"), "{detail}");
    let silent = lift(&published, administrator, first, "").await;
    assert_eq!(silent.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(terminated(&published).await, [true, false, false]);

    let lifted = lift(&published, administrator, first, CLEARED).await;

    assert_eq!(lifted.status(), StatusCode::OK, "{}", lifted.text());
    assert_eq!(terminated(&published).await, [false; 3]);
    let every = [1, 2, 3].map(|rank| (Some(rank), Some(3)));
    assert_eq!(ranks(&published).await, every);
    let number = issued(&published, administrator, first).await;
    let entry_token = published.enter(first).await;
    let read = read_results(&published, &entry_token).await;
    assert_eq!(read["results"][0]["report_number"], number, "{read}");
    assert!(read["results"][0].get("report_absence").is_none());
    assert_eq!(read["rank"]["rank"], 1, "{read}");
    assert_eq!(published.attempt_end(&entry_token).await, "delivery_ended");
    within(Duration::from_secs(15), || async {
        let (_, shown) = board(instance, &published.examination, 1).await;
        shown["rows"].as_array().is_some_and(|rows| rows.len() == 3)
    })
    .await;

    let again = lift(&published, administrator, first, "Another reason").await;

    assert_eq!(again.status(), StatusCode::OK, "{}", again.text());
    let me = instance.read("/v1/me", administrator).await;
    let of = |kind: &str| {
        [
            json!([kind, me["id"], MISCONDUCT]),
            json!(["attempt.termination_lifted", me["id"], CLEARED]),
        ]
    };
    assert_eq!(reported(&published).await, of("attempt.terminated"));
    let of_entry = format!("/v1/examinations/{}/entries/{first}", published.examination);
    let record = instance
        .read(&format!("{of_entry}/record"), administrator)
        .await;
    assert_eq!(told(&record["happenings"]), of("terminated"));
    let entry = instance.read(&of_entry, administrator).await;
    let attempt = &attempts(&published).await[0];
    let result = instance
        .read(&format!("/v1/attempts/{attempt}/result"), administrator)
        .await;
    let terminations = result["terminations"].as_array().expect("terminations");
    let terminations =
        (terminations.iter()).map(|done| json!([done["type"], done["actor"], done["reason"]]));
    assert_eq!(Vec::from_iter(terminations), of("attempt.terminated"));
    let candidate = entry["candidate_record"].as_str().expect("a record");
    let copy = document(&exported(&published, administrator, candidate).await);
    let copied = &copy["examinations"][0]["record"]["happenings"];
    assert_eq!(told(copied), of("terminated"));
    assert_eq!(recorded(&published, CLEARED).await, (1, 1, 0));
}

/// platform/invigilation#Lifted by two at once
/// platform/invigilation#Lifted during a rescoring
#[tokio::test]
async fn a_termination_lifted_by_two_at_once_during_a_rescoring_is_lifted_once() {
    let proxy = RecordingProxy::start().await;
    let published = closed(proxy.url().as_str()).await;
    let administrator = &published.session;
    let (first, _) = published.codes[0];
    let colleague = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    let attempts = listed(&published, administrator, "attempts").await;
    let attempt = attempts[0][0]["attempt"].as_str().expect("an attempt");
    let result = format!("/v1/attempts/{attempt}/result");
    let held = published.instance.read(&result, administrator).await;
    assert_eq!(held["terminated"], true, "{held}");
    let unanswered = held["items"][2]["item"].as_str().expect("an item");
    let page = hold_next_page(&proxy).await;
    let path = format!("/v1/examinations/{}", published.examination);
    let rescored = published
        .instance
        .post(
            &format!("{path}/rescoring"),
            administrator,
            &annulment(unanswered),
        )
        .await;
    assert_eq!(
        rescored.status(),
        StatusCode::ACCEPTED,
        "{}",
        rescored.text()
    );

    let (one, other) = tokio::join!(
        lift(&published, administrator, first, CLEARED),
        lift(&published, &colleague, first, CLEARED)
    );

    for lifted in [one, other] {
        assert_eq!(lifted.status(), StatusCode::OK, "{}", lifted.text());
    }
    let examination = published.instance.read(&path, administrator).await;
    assert!(examination.get("rescoring").is_some(), "{examination}");
    assert_eq!(recorded(&published, CLEARED).await, (1, 1, 0));
    assert_eq!(reported(&published).await.len(), 2);
    page.release();
    within(Duration::from_secs(30), || async {
        let examination = published.instance.read(&path, administrator).await;
        examination.get("rescoring").is_none()
    })
    .await;
    let every = [1, 2, 3].map(|rank| (Some(rank), Some(3)));
    assert_eq!(ranks(&published).await, every);
    let number = issued(&published, administrator, first).await;
    let (_, looked_up) = look_up(&published, &number).await;
    let score = &looked_up["outcomes"][0]["value"]["base"]["float"];
    assert_eq!(score.as_f64(), Some(3.0), "{looked_up}");
    let reports = reports_once(&published, administrator, first, |_| true).await;
    assert_eq!(reports.len(), 1, "{reports:?}");
}

/// The kernel never received the second termination, of which the platform
/// learns later.
///
/// platform/invigilation#Lifted while a second termination is unanswered
#[tokio::test]
async fn a_termination_asked_for_twice_and_received_once_is_lifted_and_told_once() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let staff = &[Role::Administrator];
    let content = (&content::files()[..], 1);
    let published = Published::as_staff(instance, content, &with_everything(), staff).await;
    let entry = published.entry();
    let entry_token = published.enter(entry).await;
    taken_attempt(&published, &entry_token).await;
    let page = hold_next_page(&proxy).await;
    let path = format!("entries/{entry}/termination");
    let ended = published.act(&path).await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    lose(&published, &path, &proxy.hold("/termination")).await;
    let early = lift(&published, &published.session, entry, CLEARED).await;
    assert_eq!(early.conflict(), "attempt_open");
    page.release();
    published.completed(1).await;

    let lifted = lift(&published, &published.session, entry, CLEARED).await;

    assert_eq!(lifted.status(), StatusCode::OK, "{}", lifted.text());
    assert_eq!(terminated(&published).await, [false]);
    settle(&published).await;
    assert_eq!(terminated(&published).await, [false]);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    assert_eq!(reported(&published).await.len(), 2);
    assert_eq!(ranks(&published).await, [(Some(1), Some(1))]);
}

/// platform/invigilation#Attempt after the lifting
#[tokio::test]
async fn a_candidate_cleared_before_the_close_makes_the_attempt_left_whose_termination_stands() {
    let published = Published::with_two_attempts().await;
    let entry = published.entry();
    published.started(entry).await;
    let termination = format!("entries/{entry}/termination");
    let ended = published.act(&termination).await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    published.completed(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let lifted = lift(&published, &administrator, entry, CLEARED).await;

    assert_eq!(lifted.status(), StatusCode::OK, "{}", lifted.text());
    published.started(entry).await;
    let ended = published.act(&termination).await;
    assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
    published.completed(1).await;
    let refused = published.instance.enter(&published.codes[0].1).await;
    assert_eq!(refused.conflict(), "attempt_terminated");
    let attempts = listed(&published, &administrator, "attempts").await;
    let terminated = [0, 1].map(|number| attempts[0][number]["terminated"].clone());
    assert_eq!(terminated, [json!(false), json!(true)]);
}

/// platform/cohort-scoring#Termination lifted before and after the release
#[tokio::test]
async fn a_cleared_candidate_shapes_the_scale_until_a_result_is_released() {
    for (is_released, expected) in [
        (false, [622.47, 500.0, 377.53]),
        (true, [600.0, 400.0, 200.0]),
    ] {
        let mut members = open_window();
        members["cohort_scores"] = json!([standardised(500.0)]);
        let package = cohort_package(PU_STD);
        let published = Published::by_administrator((&package, 3), &members).await;
        let administrator = &published.session;
        take(&published, 0, 2).await;
        take(&published, 1, 1).await;
        let (last, _) = published.codes[2];
        published.started(last).await;
        let ended = published.act(&format!("entries/{last}/termination")).await;
        assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
        published.completed(3).await;
        assert_eq!(published.close().await.status(), StatusCode::OK);
        computed(&published, administrator).await;
        let over_two = written(&[600.0, 400.0, 200.0]);
        assert_eq!(results(&published, administrator).await, over_two);
        if is_released {
            let released = published.release(administrator, None).await;
            assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
        }

        let lifted = lift(&published, administrator, last, CLEARED).await;

        assert_eq!(lifted.status(), StatusCode::OK, "{}", lifted.text());
        computed(&published, administrator).await;
        let read = results(&published, administrator).await;
        assert_eq!(read, written(&expected), "released: {is_released}");
    }
}

/// platform/results#Export of a terminated attempt without ranks
/// platform/results-release#Result of an attempt ended for misconduct
#[tokio::test]
async fn an_ending_for_misconduct_is_told_with_the_result_where_nothing_is_ranked_or_reported() {
    let members = at_completion("score");
    let published = Published::by_administrator((&content::files(), 2), &members).await;
    let mut told = Vec::new();
    for (place, (entry, _)) in published.codes.iter().enumerate() {
        let (entry_token, token, attempt) = started(&published, place).await;
        if place == 0 {
            let ended = published.act(&format!("entries/{entry}/termination")).await;
            assert_eq!(ended.status(), StatusCode::OK, "{}", ended.text());
        } else {
            end(&token, &attempt).await;
        }
        let read = read_results(&published, &entry_token).await;
        told.push(read["results"][0]["terminated"].clone());
    }
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let exported = published.instance.get(&path, &published.session).await;

    assert_eq!(told, [true, false]);
    assert_eq!(exported.columns(["terminated"]), [["true"], ["false"]]);
}
