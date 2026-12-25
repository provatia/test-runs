//! What a candidate reads with the access code after the close: nothing
//! before the release, and then what the examination lets its candidates
//! read, the score alone or with a review of their attempts.

use provatia_kernel_client::{AttemptId, OutcomeScore, QtiValue, SupplyScores};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::Answer;
use crate::support::{
    Published, SUBJECTS_TAKEN, chosen_subjects, end, examination_package, section_scores,
    taken_attempt, three_final,
};

/// The text of the member `name` of `value`.
fn text<'v>(value: &'v Value, name: &str) -> &'v str {
    value[name].as_str().expect("a member")
}

/// The results the entry of the entry token `token` reads.
async fn results(published: &Published, token: &str) -> Value {
    let answer = published
        .as_candidate(Method::GET, "/v1/entry/results", token)
        .await;
    assert_eq!(answer.status(), StatusCode::OK);
    answer.json()
}

/// The answer to the request of the entry of the entry token `token` to
/// review `attempt`.
async fn review_token(published: &Published, token: &str, attempt: &str) -> Answer {
    published
        .as_candidate(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/candidate-session-tokens"),
            token,
        )
        .await
}

/// The kernel's review of the attempt of the first entry of 3 released, in
/// an examination whose candidates read `candidates_read`.
async fn review(candidates_read: &str) -> Value {
    let (published, administrator) = three_final(candidates_read).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let (_, token) = published.entered(published.entry()).await;
    let read = results(&published, &token).await;
    assert_eq!(read["reviewable"], true);

    let attempt = text(&read["results"][0], "attempt");
    let access: Value = review_token(&published, &token, attempt).await.json();

    assert_eq!(access["attempt"], attempt);
    provatia_kernel_testing::send_as_candidate(
        text(&access, "candidate_session_token"),
        Method::GET,
        &["v1", "attempts", attempt, "review"],
        None,
    )
    .await
}

/// The item `key` of the review `review`.
fn reviewed<'r>(review: &'r Value, key: &str) -> &'r Value {
    review["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["item"] == key)
        .unwrap_or_else(|| panic!("the review shows {key}"))
}

/// The result a candidate reads once it is released, of an attempt ended
/// without a response at the test of `package`, whose examination `change`
/// gives its candidates what they read.
async fn released_result(package: &[(String, Vec<u8>)], change: &Value) -> Value {
    let published = Published::of_package(package, 1).await;
    let changed = published.change(change).await;
    assert_eq!(changed.status(), StatusCode::OK);
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);

    let read = results(&published, &entry_token).await;
    read["results"][0].clone()
}

/// platform/results-release#Released result
/// platform/results-release#Score corrected after release
/// platform/results-release#Access code entered after the examination
/// `specs/platform/operations#Installation without an object store`: the
/// instance's configuration names its database and the kernel, and no
/// object store, mail server, or cache.
#[tokio::test]
async fn a_released_candidate_reads_the_title_the_completion_and_the_score_of_its_maximum() {
    let (published, administrator) = three_final("score").await;
    let released_entry = published.codes[0].0;
    let absent_entry = published.codes[3].0;

    let (held, held_token) = published.entered(released_entry).await;
    assert_eq!(held["results_readable"], false);
    let held_back = published
        .as_candidate(Method::GET, "/v1/entry/results", &held_token)
        .await;
    assert_eq!(held_back.status(), StatusCode::CONFLICT);
    let problem: Value = held_back.json();
    assert_eq!(problem["code"], "results_not_released");

    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);

    let (entry, token) = published.entered(released_entry).await;
    assert_eq!(entry["state"], "completed");
    assert_eq!(entry["examination_state"], "closed");
    assert_eq!(entry["results_readable"], true);
    let read = results(&published, &token).await;
    assert_eq!(read["reviewable"], false);
    let result = &read["results"][0];
    assert_eq!(result["examination_title"], "Planets, January");
    assert!(result["completed_at"].is_string(), "{read}");
    assert_eq!(result["status"], "final");
    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 12.0 }])
    );

    let attempt = AttemptId::from(text(result, "attempt").to_owned());
    published
        .kernel
        .supply_external_scores(
            &attempt,
            &SupplyScores {
                scorer: "stf_01m9tjr2q8e4yv5s0w7n3xkc6b",
                explanation: None,
                scores: &[OutcomeScore {
                    key: Some("ESSAY"),
                    outcome: "SCORE",
                    value: &QtiValue(json!({ "base": { "float": 5.0 } })),
                }],
            },
            "correction",
        )
        .await
        .expect("the kernel takes the corrected score");
    let corrected = results(&published, &token).await;
    assert_eq!(
        corrected["results"][0]["outcomes"][0]["value"],
        json!({ "base": { "float": 5.0 } })
    );

    let (absent, _) = published.entered(absent_entry).await;
    assert_eq!(absent["state"], "absent");
    assert_eq!(absent["examination_state"], "closed");
    assert_eq!(absent["results_readable"], false);
}

/// platform/results-release#Examination whose candidates read nothing
#[tokio::test]
async fn a_released_candidate_of_an_examination_that_shows_nothing_reads_no_score() {
    let (published, administrator) = three_final("nothing").await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);

    let (entry, token) = published.entered(published.entry()).await;

    assert_eq!(entry["examination_state"], "closed");
    assert_eq!(entry["results_readable"], false);
    let attempt: String = sqlx::query_scalar("SELECT attempt_id FROM entries WHERE entry_id = $1")
        .bind(published.entry().uuid())
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the attempt");
    let refusals = [
        published
            .as_candidate(Method::GET, "/v1/entry/results", &token)
            .await,
        review_token(&published, &token, &attempt).await,
    ];
    for refused in refusals {
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "results_not_released");
    }
}

#[tokio::test]
async fn a_candidate_who_reads_the_score_alone_reviews_no_attempt() {
    let (published, administrator) = three_final("score").await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let (_, token) = published.entered(published.entry()).await;
    let read = results(&published, &token).await;

    let refused = review_token(&published, &token, text(&read["results"][0], "attempt")).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "attempt_not_reviewable");
}

/// platform/results-release#Review of responses
#[tokio::test]
async fn a_candidate_who_reads_their_responses_reviews_each_item_without_its_solution() {
    let review = review("score_and_responses").await;

    let essay = reviewed(&review, "ESSAY");
    assert_eq!(
        essay["responses"]["RESPONSE"],
        json!({ "base": { "string": "Iron oxide in its dust" } })
    );
    let moons = reviewed(&review, "MOONS");
    assert!(moons["correct_responses"].is_null(), "{moons}");
}

/// platform/results-release#Release by staff with solutions
#[tokio::test]
async fn a_candidate_who_reads_the_solutions_reviews_each_item_with_its_correct_response() {
    let review = review("score_responses_and_solutions").await;

    let moons = reviewed(&review, "MOONS");
    assert!(
        moons["correct_responses"]["RESPONSE"].is_object(),
        "{moons}"
    );
}

/// platform/results-release#Unreleased entry of a released examination
#[tokio::test]
async fn a_token_of_the_examination_reviews_nothing_once_another_entry_is_released() {
    let published = Published::with_entries(2).await;
    let changed = published
        .change(&json!({ "candidates_read": "score_and_responses" }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK);
    let mut sessions = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.enter(*entry).await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        let session = taken_attempt(&published, &entry_token).await;
        end(&session.0, &session.1).await;
        sessions.push(session);
    }
    published.completed(2).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let released = published
        .release(&administrator, Some(&[published.codes[0].0]))
        .await;
    assert_eq!(released.status(), StatusCode::OK);
    let (token, attempt) = &sessions[1];

    let status =
        provatia_kernel_testing::candidate_status(token, &["v1", "attempts", attempt, "review"])
            .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, entry_token) = published.entered(published.codes[1].0).await;
    let refused = review_token(&published, &entry_token, attempt).await;
    assert_eq!(refused.json::<Value>()["code"], "results_not_released");
    let (_, released_token) = published.entered(published.codes[0].0).await;
    let of_another = review_token(&published, &released_token, attempt).await;
    assert_eq!(of_another.status(), StatusCode::NOT_FOUND);
}

/// platform/results-release#Test without a declared maximum
#[tokio::test]
async fn a_score_without_a_declared_maximum_is_read_without_one() {
    let package = examination_package(&[(r#" normal-maximum="12""#, "")]);
    let result = released_result(&package, &json!({ "candidates_read": "score" })).await;

    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 0.0 } } }])
    );
}

#[tokio::test]
async fn a_result_of_a_test_without_a_score_is_read_without_one() {
    let renamed = examination_package(&[
        (
            r#"<qti-outcome-declaration identifier="SCORE""#,
            r#"<qti-outcome-declaration identifier="TOTAL""#,
        ),
        (
            r#"<qti-set-outcome-value identifier="SCORE""#,
            r#"<qti-set-outcome-value identifier="TOTAL""#,
        ),
    ]);

    let result = released_result(&renamed, &json!({ "candidates_read": "score" })).await;

    assert!(result["completed_at"].is_string(), "{result}");
    assert_eq!(result["outcomes"], json!([]));
}

/// platform/results-release#Section scores
/// platform/results-release#Section scores of SKD CPNS
/// The test of interpretation INT-102 of the conformance suite.
#[tokio::test]
async fn a_released_candidate_reads_the_outcomes_the_test_declares_for_them_in_order_with_their_labels()
 {
    let change = json!({ "candidates_read": "score" });

    let result = released_result(&section_scores(), &change).await;

    let read = |identifier: &str, label: &str, value: f64, maximum: f64| {
        json!({
            "identifier": identifier,
            "label": label,
            "value": { "base": { "float": value } },
            "maximum": maximum,
        })
    };
    assert_eq!(
        result["outcomes"],
        json!([
            read("SCORE", "Total", 412.0, 550.0),
            read("TWK", "Tes Wawasan Kebangsaan", 95.0, 150.0),
            read("TIU", "Tes Intelegensia Umum", 115.0, 175.0),
            read("TKP", "Tes Karakteristik Pribadi", 202.0, 225.0),
        ])
    );
}

/// platform/results-release#Subjects a candidate chose
#[tokio::test]
async fn a_released_candidate_reads_the_scores_that_hold_a_value_of_more_than_twenty_declared() {
    let change = json!({ "candidates_read": "score" });

    let result = released_result(&chosen_subjects(), &change).await;

    assert_eq!(result["status"], "final");
    let read: Vec<&str> = result["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .map(|outcome| text(outcome, "identifier"))
        .collect();
    assert_eq!(read, SUBJECTS_TAKEN);
}

/// platform/results-release#Test that declares no outcome for candidates
#[tokio::test]
async fn candidates_of_a_test_that_declares_no_outcome_for_them_read_the_score_alone() {
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let package = examination_package(&[(
        score,
        &format!(
            r#"<qti-outcome-declaration identifier="LULUS_PG" cardinality="single" base-type="boolean"/>{score}"#
        ),
    )]);

    let result = released_result(&package, &json!({ "candidates_read": "score" })).await;

    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 0.0 } }, "maximum": 12.0 }]),
        "{result}"
    );
}
