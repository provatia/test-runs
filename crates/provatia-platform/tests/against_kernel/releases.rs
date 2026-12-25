//! The release of results against a kernel: of every entry whose results
//! are final or of those a request names, and what the first release asks
//! of the kernel, so that a candidate of no released entry reviews nothing.

use provatia_kernel_client::{AttemptId, EarlierTokens, ReviewPolicy};
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::finding_content::page_by_page;
use crate::instance::SendChecked;
use crate::release_at_completion::read_results;
use crate::support::{
    Published, essay_package, open_window, read, three_essays, three_final, write_essay_and_end,
};

/// The entries `published` was released for, as the database holds them.
async fn released(published: &Published) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM entries WHERE released_at IS NOT NULL")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the entries")
}

/// The review policy of the delivery of `published`.
async fn review_policy(published: &Published) -> ReviewPolicy {
    published
        .kernel
        .get_delivery(&published.delivery)
        .await
        .expect("the delivery")
        .review_policy
}

/// platform/results#Releasing every final result
/// platform/results#Absent entry
/// platform/results#Examination still published
/// platform/results#One essay not marked
#[tokio::test]
async fn every_final_result_is_released_and_the_one_awaiting_a_mark_named() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let early = published.release(&administrator, None).await;
    assert_eq!(early.status(), StatusCode::CONFLICT);
    assert_eq!(early.json::<Value>()["code"], "examination_not_closed");
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let answer: Value = published.release(&administrator, None).await.json();

    assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
    let not_released = answer["not_released"]
        .as_array()
        .expect("the entries not released");
    assert_eq!(not_released.len(), 1);
    assert_eq!(not_released[0]["reason"], "result_not_final");
    let results = read(
        &published.instance,
        &administrator,
        &format!("/v1/examinations/{}/results", published.examination),
    )
    .await;
    let attempts: Vec<&Value> = results["data"]
        .as_array()
        .expect("a page of results")
        .iter()
        .map(|entry| &entry["attempts"][0])
        .collect();
    assert_eq!(attempts.len(), 3, "the absent entry is not listed");
    let with_status = |status: &str| {
        attempts
            .iter()
            .filter(|attempt| attempt["status"] == status)
            .collect::<Vec<_>>()
    };
    assert_eq!(with_status("awaiting_marking").len(), 1);
    let finals = with_status("final");
    assert_eq!(finals.len(), 2);
    assert_eq!(
        finals[0]["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 12.0 }])
    );
}

/// platform/access#Results read and released, and not changed
/// platform/access#Results of every room
#[tokio::test]
async fn the_results_role_reads_and_releases_the_results_of_every_room_and_changes_none() {
    let published = three_essays().await;
    published.mark_essays(3).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let instance = &published.instance;
    let examination = &published.examination;
    for (place, (entry, _)) in published.codes.iter().enumerate() {
        let path = format!("/v1/examinations/{examination}/entries/{entry}");
        let room = json!({ "room": if place == 0 { "Lab 2" } else { "Lab 3" } });
        let given = instance.patch(&path, &administrator, &room).await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    let closed = instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{examination}/close"),
            &administrator,
        )
        .send_checked()
        .await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    let member = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    let invigilator = published
        .staff_session("wayan@example.org", &[Role::Invigilator, Role::Results])
        .await;

    let listed = read(instance, &member, "/v1/examinations").await;
    let path = format!("/v1/examinations/{examination}/results");
    let results = read(instance, &member, &path).await;
    let in_no_room = read(instance, &invigilator, &path).await;
    let attempt = results["data"][0]["attempts"][0]["attempt"]
        .as_str()
        .expect("an attempt");
    let result = read(instance, &member, &format!("/v1/attempts/{attempt}/result")).await;
    let response = result["items"]
        .as_array()
        .and_then(|items| items.iter().find_map(|item| item["response"].as_str()))
        .expect("the response to the essay");
    let marks = read(
        instance,
        &member,
        &format!("/v1/responses/{response}/marks"),
    )
    .await;
    let released = published.release(&member, None).await;
    let refused = async |path: &str, body: &Value| {
        let answer = instance
            .with_session(Method::POST, path, &member)
            .json(body)
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{path}");
        let problem: Value = answer.json();
        assert_eq!(problem["code"], "missing_scope", "{path}");
        assert!(
            problem["detail"]
                .as_str()
                .is_some_and(|detail| detail.contains("results:write")),
            "{path}: {problem}"
        );
    };

    assert_eq!(listed["data"][0]["id"], json!(examination));
    assert_eq!(results["data"].as_array().map(Vec::len), Some(3));
    assert_eq!(in_no_room["data"].as_array().map(Vec::len), Some(3));
    assert_eq!(marks["marks"].as_array().map(Vec::len), Some(1));
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    assert_eq!(
        released.json::<Value>()["released"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    refused(
        &format!("/v1/responses/{response}/corrections"),
        &json!({ "outcome": "SCORE", "value": 2, "reason": "Marked again" }),
    )
    .await;
    refused(
        &format!("/v1/examinations/{examination}/rescoring"),
        &json!({ "item": result["items"][0]["item"], "version": 1 }),
    )
    .await;
}

/// platform/results#Counted before and after
///
/// The counts a release is confirmed with, before any and after one.
#[tokio::test]
async fn a_release_is_counted_before_it_is_made() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/release", published.examination);

    let before = read(&published.instance, &administrator, &path).await;
    let released = published.release(&administrator, None).await;
    let after = read(&published.instance, &administrator, &path).await;

    assert_eq!(released.status(), StatusCode::OK);
    let released: Value = released.json();
    let counts = |releasable: &Value, not_final: i32, released: i32| {
        json!({
            "releasable": releasable.as_array().map_or(0, Vec::len),
            "releasable_entries": releasable,
            "not_final": not_final,
            "released": released,
            "results": 3,
            "not_rescored": 0,
        })
    };
    assert_eq!(before, counts(&released["released"], 1, 0));
    assert_eq!(after, counts(&json!([]), 1, 2));
}

/// platform/results#Result found by name or reference
#[tokio::test]
async fn results_are_found_by_the_start_of_a_reference_or_a_name() {
    let published = three_essays().await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let found = async |text: &str| -> Vec<Value> {
        let path = format!(
            "/v1/examinations/{}/results?starts_with={}",
            published.examination,
            text.replace(' ', "%20")
        );
        let listed = read(&published.instance, &administrator, &path).await;
        listed["data"]
            .as_array()
            .expect("a page of results")
            .iter()
            .map(|entry| entry["reference"].clone())
            .collect()
    };

    assert_eq!(found("2027-0002").await, [json!("2027-0002")]);
    assert_eq!(found("candidate 3").await, [json!("2027-0003")]);

    let list = format!("/v1/examinations/{}/results", published.examination);
    let whole = read(&published.instance, &administrator, &list).await;
    let paged = page_by_page(&published.instance, &administrator, &list).await;
    assert_eq!((paged.len(), &json!(paged)), (3, &whole["data"]));
}

/// platform/results#Result under investigation
#[tokio::test]
async fn named_entries_are_released_and_the_one_left_out_reads_nothing() {
    let (published, administrator) = three_final("score").await;
    let [first, second, held_back, _] =
        [0, 1, 2, 3].map(|position: usize| published.codes[position].0);

    let answer: Value = published
        .release(&administrator, Some(&[second, first]))
        .await
        .json();

    assert_eq!(
        answer,
        json!({ "released": [second, first], "not_released": [] })
    );
    let (entry, token) = published.entered(held_back).await;
    assert_eq!(entry["results_readable"], false);
    let refused = published
        .as_candidate(Method::GET, "/v1/entry/results", &token)
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "results_not_released");
    assert_eq!(published.entered(first).await.0["results_readable"], true);
}

/// platform/results#Named entry awaiting marking
#[tokio::test]
async fn a_release_that_names_an_entry_without_a_final_result_releases_none() {
    let published = three_essays().await;
    published.mark_essays(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let awaiting: String =
        sqlx::query_scalar("SELECT entry_id::text FROM responses WHERE state <> 'settled'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the response that awaits its mark");
    let position = entries
        .iter()
        .position(|entry| entry.uuid().to_string() == awaiting)
        .expect("an entry of the examination");

    let refused = published.release(&administrator, Some(&entries)).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "result_not_final");
    let named: Vec<&Value> = problem["errors"]
        .as_array()
        .expect("the entries at fault")
        .iter()
        .map(|error| &error["field"])
        .collect();
    assert_eq!(
        named,
        [&json!(format!("/entries/{position}")), &json!("/entries/3")],
        "the entry that awaits its mark, and the one that made no attempt"
    );
    assert_eq!(released(&published).await, 0);

    let unknown = published
        .release(&administrator, Some(&[entries[0], EntryId::generate()]))
        .await;
    assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        unknown.json::<Value>()["errors"][0]["field"],
        "/entries/1",
        "an entry the examination does not have"
    );
    assert_eq!(released(&published).await, 0);
}

/// platform/results#Examination whose candidates read the score alone
#[tokio::test]
async fn a_release_of_the_score_alone_shows_no_review() {
    let (published, administrator) = three_final("score").await;

    let answer = published.release(&administrator, None).await;

    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(review_policy(&published).await, ReviewPolicy::None);
    let (_, token) = published.entered(published.entry()).await;
    let refused = published
        .as_candidate(Method::POST, "/v1/entry/candidate-session-tokens", &token)
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert!(
        !refused.text().contains("candidate_session_token"),
        "{}",
        refused.text()
    );
}

/// platform/results#Examination whose candidates read their responses
/// platform/results#Release while a completion is not applied
#[tokio::test]
async fn the_first_release_lets_the_released_review_and_ends_every_earlier_token() {
    for (reads, policy) in [
        ("score_and_responses", ReviewPolicy::Responses),
        ("score", ReviewPolicy::None),
    ] {
        let (published, administrator) = three_final(reads).await;
        let left_out = published.codes[2].0;
        // What the assessment platform holds of an attempt that completed
        // while it was stopped, which no request can stage: the attempt
        // open, and a candidate session token the kernel accepts.
        let attempt: String = sqlx::query_scalar(
            "UPDATE entry_attempts SET completed_at = NULL, completed_by = NULL WHERE entry_id = $1
             RETURNING attempt_id",
        )
        .bind(left_out.uuid())
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the attempt of the entry left out");
        let token = published
            .kernel
            .issue_candidate_session_token(
                &AttemptId::from(attempt.clone()),
                EarlierTokens::Revoked,
            )
            .await
            .expect("a candidate session token")
            .token;
        let review = async || {
            provatia_kernel_testing::candidate_status(
                &token,
                &["v1", "attempts", &attempt, "review"],
            )
            .await
        };
        assert_ne!(review().await, StatusCode::UNAUTHORIZED);

        let answer: Value = published.release(&administrator, None).await.json();

        assert_eq!(answer["released"].as_array().map(Vec::len), Some(2));
        assert_eq!(answer["not_released"][0]["entry"], json!(left_out));
        assert_eq!(review_policy(&published).await, policy, "{reads}");
        assert_eq!(review().await, StatusCode::UNAUTHORIZED, "{reads}");
    }
}

#[tokio::test]
async fn a_first_release_repeated_after_a_failed_commit_releases_once() {
    let (published, administrator) = three_final("score_responses_and_solutions").await;
    let request = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &administrator,
            )
            .header("Idempotency-Key", "release-january")
            .send_checked()
    };
    let database = &published.instance.database;
    database.fail_commits_writing("entries").await;
    assert_eq!(request().await.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(released(&published).await, 0);
    database.allow_commits_writing("entries").await;

    let repeated = request().await;
    let again = request().await;

    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(repeated.json::<Value>(), again.json::<Value>());
    assert_eq!(released(&published).await, 3);
    assert_eq!(
        review_policy(&published).await,
        ReviewPolicy::ResponsesAndSolutions
    );
    assert_eq!(recorded(&published).await, (1, 1));
}

/// An entry released at its completion, whose essay awaits its mark, is among
/// those a release names as released, as the counts have it.
#[tokio::test]
async fn an_entry_released_before_its_mark_is_named_as_released() {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    let published = Published::by_administrator((&essay_package(), 1), &members).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    write_essay_and_end(&published, &entry_token).await;
    read_results(&published, &entry_token).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let answer = published.release(&published.session, None).await;

    assert_eq!(
        answer.json::<Value>(),
        json!({ "released": [published.entry()], "not_released": [] })
    );
}

/// platform/results#Entry moved before the release
#[tokio::test]
async fn a_release_and_its_repeat_name_no_withdrawn_entry() {
    let published = three_essays().await;
    published.mark_essays(3).await;
    let withdrawn = published.codes[0].0;
    let withdrawal = published
        .act(&format!("entries/{withdrawn}/withdrawal"))
        .await;
    assert_eq!(withdrawal.status(), StatusCode::OK);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let release = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!("/v1/examinations/{}/release", published.examination),
                &administrator,
            )
            .header("Idempotency-Key", "release-january")
            .send_checked()
    };

    let first: Value = release().await.json();
    let repeated: Value = release().await.json();

    assert_eq!(first["released"].as_array().map(Vec::len), Some(2));
    assert_eq!(first["not_released"], json!([]));
    assert_eq!(repeated, first);
}

/// The audit records of releases, and the events.
pub(crate) async fn recorded(published: &Published) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM audit_records WHERE action = 'results.release'),
                (SELECT count(*) FROM events WHERE type = 'results.released')",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the records")
}

/// A release that finds no final result, and one of results released
/// before, change nothing, so neither has a record.
#[tokio::test]
async fn a_release_that_releases_nothing_leaves_no_record() {
    let published = three_essays().await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;

    let nothing = published.release(&administrator, None).await;

    assert_eq!(nothing.status(), StatusCode::OK);
    assert_eq!(nothing.json::<Value>()["released"], json!([]));
    assert_eq!(recorded(&published).await, (0, 0));
    published.mark_essays(3).await;
    let released = published.release(&administrator, None).await;
    let again = published.release(&administrator, None).await;
    assert_eq!(released.json::<Value>(), again.json::<Value>());
    assert_eq!(recorded(&published).await, (1, 1));
}
