//! Results released as each attempt is completed, in an examination that
//! says so: read at the end of the attempt and again with the access code
//! before the close, the reviews the first release opens, and the solutions
//! each candidate reads as their result is released.

use std::time::Duration;

use provatia_kernel_client::ReviewPolicy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::SendChecked;
use crate::support::{
    Published, end, essay_package, examination_package, open_window, read, send, signed_in,
    taken_attempt, within, write_essay_and_end,
};

/// How soon an entry is released once its attempt is completed: the 10
/// seconds of `specs/platform/results` "Release at completion".
const RELEASE_DEADLINE: Duration = Duration::from_secs(10);

/// The members of an examination open now whose results are released as each
/// attempt is completed, and whose candidates read `candidates_read`.
fn at_completion(candidates_read: &str) -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!(candidates_read);
    members
}

/// The planets examination released at completion with `entries` entries,
/// conducted by an administrator.
async fn planets(entries: usize, candidates_read: &str) -> Published {
    Published::by_administrator(
        (&provatia_service_testing::content::files(), entries),
        &at_completion(candidates_read),
    )
    .await
}

/// The entry token and the attempt's candidate session token and identifier
/// of `entry`, entered and admitted.
pub(crate) async fn started(published: &Published, entry: usize) -> (String, String, String) {
    let entry_token = published.enter(published.codes[entry].0).await;
    let admitted = published.admit(published.codes[entry].0).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(published, &entry_token).await;
    (entry_token, token, attempt)
}

/// The kernel's answer to the choice `choice` of the item `key`, saved as the
/// candidate of `attempt`, who holds `token`.
pub(crate) async fn answer(token: &str, attempt: &str, key: &str, choice: &str) -> Value {
    let item = provatia_kernel_testing::move_to_item(token, attempt, key).await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", key, "responses"],
        Some(json!({
            "save": format!("{key}-{choice}"),
            "revision": item["revision"],
            "responses": { "RESPONSE": { "base": { "identifier": choice } } },
        })),
    )
    .await
}

/// The results the entry token `token` reads, once they are released.
pub(crate) async fn read_results(published: &Published, token: &str) -> Value {
    let started = std::time::Instant::now();
    loop {
        let answer = published
            .as_candidate(Method::GET, "/v1/entry/results", token)
            .await;
        if answer.status() == StatusCode::OK {
            return answer.json();
        }
        assert!(
            started.elapsed() < RELEASE_DEADLINE,
            "not released within {RELEASE_DEADLINE:?}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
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

/// platform/examinations#Results released at completion
/// platform/results#Score at the end
/// platform/results#First release at completion
/// platform/results#Code entered again after the attempt
/// platform/results#Told of the score at the end
/// platform/events#Release at completion
#[tokio::test]
async fn a_result_is_released_as_its_attempt_is_completed_while_another_goes_on() {
    let published = planets(2, "score_and_responses").await;
    assert_eq!(published.read().await["results_released"], "at_completion");
    let (entry, _) = published.entered(published.codes[0].0).await;
    assert_eq!(
        (&entry["candidates_read"], &entry["results_released"]),
        (&json!("score_and_responses"), &json!("at_completion"))
    );
    let (first, first_token, first_attempt) = started(&published, 0).await;
    let (_, second_token, second_attempt) = started(&published, 1).await;
    answer(&first_token, &first_attempt, "I1", "ChoiceB").await;

    end(&first_token, &first_attempt).await;

    let released_read = read_results(&published, &first).await;
    let result = &released_read["results"][0];
    assert_eq!(result["status"], "final");
    assert_eq!(
        result["outcomes"],
        json!([{ "identifier": "SCORE", "value": { "base": { "float": 1.0 } }, "maximum": 3.0 }])
    );
    assert_eq!(released_read["reviewable"], true);
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);
    // The kernel refuses a save it does not record, which fails the request.
    answer(&second_token, &second_attempt, "I2", "ChoiceC").await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let events = read(&published.instance, &administrator, "/v1/events").await;
    let released: Vec<&Value> = events["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|event| event["type"] == "results.released")
        .collect();
    assert_eq!(released.len(), 1, "{events}");
    assert_eq!(released[0]["actor"], "assessment_platform");
    assert_eq!(
        released[0]["state"]["entries"],
        json!([published.codes[0].0])
    );

    let (again, again_token) = published.entered(published.codes[0].0).await;
    assert_eq!(
        (&again["state"], &again["results_readable"]),
        (&json!("completed"), &json!(true))
    );
    assert_eq!(read_results(&published, &again_token).await, released_read);
}

/// platform/results#Open attempt asked for as a review
#[tokio::test]
async fn an_open_attempt_is_not_reviewed_with_the_token_of_a_browser_that_waits() {
    let mut members = at_completion("score_and_responses");
    members["attempt_limit"] = json!(2);
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 1), &members)
            .await;
    let (first, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    read_results(&published, &first).await;
    let (_, _, second_attempt) = started(&published, 0).await;
    let waiting = published.enter(published.entry()).await;

    let refused = published
        .as_candidate(
            Method::POST,
            &format!("/v1/entry/attempts/{second_attempt}/candidate-session-tokens"),
            &waiting,
        )
        .await;

    assert_eq!(
        refused.status(),
        StatusCode::NOT_FOUND,
        "{}",
        refused.text()
    );
    let reviewed = published
        .as_candidate(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/candidate-session-tokens"),
            &waiting,
        )
        .await;
    assert_eq!(reviewed.status(), StatusCode::OK, "{}", reviewed.text());
}

/// platform/results#Result released before its mark
#[tokio::test]
async fn a_result_awaiting_a_mark_is_released_at_the_completion_and_read_final_after_it() {
    let published =
        Published::by_administrator((&essay_package(), 1), &at_completion("score")).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );

    write_essay_and_end(&published, &entry_token).await;

    let awaiting = read_results(&published, &entry_token).await;
    assert_eq!(awaiting["results"][0]["status"], "awaiting_marking");
    published.mark_essays(1).await;
    within(Duration::from_secs(30), || async {
        read_results(&published, &entry_token).await["results"][0]["status"] == "final"
    })
    .await;
    let marked = read_results(&published, &entry_token).await;
    assert_eq!(
        marked["results"][0]["outcomes"][0]["value"],
        json!({ "base": { "float": 4.0 } })
    );
}

/// The test of the examination package without its drawing, which declares
/// for candidates `READING`, always 5, and `WRITING`, the mark of its essay.
fn reading_and_writing() -> Vec<(String, Vec<u8>)> {
    let total = r#"normal-maximum="12"/>"#;
    let declared = |identifier: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float" view="candidate" interpretation="{identifier}"/>"#
        )
    };
    examination_package(&[
        (
            r#"<qti-assessment-item-ref identifier="DRAWING" href="items/drawing.xml"/>"#,
            "",
        ),
        (
            total,
            &format!("{total}{}{}", declared("READING"), declared("WRITING")),
        ),
        (
            "<qti-outcome-processing>",
            r#"<qti-outcome-processing>
    <qti-set-outcome-value identifier="READING"><qti-base-value base-type="float">5</qti-base-value></qti-set-outcome-value>
    <qti-set-outcome-value identifier="WRITING"><qti-variable identifier="ESSAY.SCORE"/></qti-set-outcome-value>"#,
        ),
    ])
}

/// platform/results#Score that awaits its mark
#[tokio::test]
async fn a_score_that_awaits_its_mark_is_read_by_its_label_and_with_its_value_after_the_mark() {
    let published =
        Published::by_administrator((&reading_and_writing(), 1), &at_completion("score")).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    write_essay_and_end(&published, &entry_token).await;
    let reading = json!({
        "identifier": "READING", "label": "READING", "value": { "base": { "float": 5.0 } },
    });

    let awaiting = read_results(&published, &entry_token).await;

    assert_eq!(
        awaiting["results"][0]["outcomes"],
        json!([reading, { "identifier": "WRITING", "label": "WRITING" }])
    );
    published.mark_essays(1).await;
    within(Duration::from_secs(30), || async {
        read_results(&published, &entry_token).await["results"][0]["outcomes"]
            == json!([reading, {
                "identifier": "WRITING", "label": "WRITING", "value": { "base": { "float": 4.0 } },
            }])
    })
    .await;
}

/// platform/examinations#Released at completion with a standardised score
/// platform/examinations#Release at completion set by an invigilator
#[tokio::test]
async fn a_release_at_completion_is_refused_with_a_standardised_score_and_to_who_may_not_release() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let test = json!({ "id": "tst_01m92pkxq2ebc9va3d6mefk9v4", "version": 1 });
    let mut members = crate::support::examination_members(&test, &at_completion("score"));
    members["cohort_scores"] = json!([{
        "method": "standardised", "source": "SCORE", "mean": 500.0,
        "standard_deviation": 100.0, "target": "PU_STD",
    }]);
    let refused = send(
        &instance,
        &administrator,
        (Method::POST, "/v1/examinations"),
        Some(&members),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await;
    assert_eq!(refused["errors"][0]["field"], "/results_released");

    let organization: uuid::Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let invigilator = instance
        .staff_session(
            organization.into(),
            "citra@example.org",
            &[Role::Invigilator],
        )
        .await;
    members
        .as_object_mut()
        .map(|members| members.remove("cohort_scores"));
    let forbidden = send(
        &instance,
        &invigilator,
        (Method::POST, "/v1/examinations"),
        Some(&members),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(forbidden["code"], "missing_scope");
    assert!(
        forbidden["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:release")),
        "{forbidden}"
    );
    let listed = read(&instance, &administrator, "/v1/examinations").await;
    assert_eq!(listed["data"], json!([]));
}

/// platform/results#First release at completion with solutions
#[tokio::test]
async fn solutions_released_at_completion_are_shown_from_the_close_on() {
    let published = planets(2, "score_responses_and_solutions").await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    started(&published, 1).await;
    end(&token, &attempt).await;
    read_results(&published, &entry_token).await;
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);

    assert_eq!(published.close().await.status(), StatusCode::OK);

    within(Duration::from_secs(30), || async {
        review_policy(&published).await == ReviewPolicy::ResponsesAndSolutions
    })
    .await;
}

/// platform/results#Rank read by a candidate
/// platform/results#Reading a rank
#[tokio::test]
async fn a_candidate_reads_their_rank_from_the_close_and_staff_read_every_rank() {
    let mut members = at_completion("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 3), &members)
            .await;
    let mut entry_tokens = Vec::new();
    for (entry, right) in [(0, true), (1, false), (2, true)] {
        let (entry_token, token, attempt) = started(&published, entry).await;
        if right {
            answer(&token, &attempt, "I1", "ChoiceB").await;
        }
        end(&token, &attempt).await;
        entry_tokens.push(entry_token);
    }

    published.final_results(3).await;
    let before = read_results(&published, &entry_tokens[0]).await;
    assert!(before.get("rank").is_none(), "{before}");
    assert_eq!(before["rank_given_at"], published.read().await["closes_at"]);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (_, token) = published.entered(published.codes[0].0).await;
    let after = read_results(&published, &token).await;
    assert_eq!(
        (&after["rank"]["rank"], &after["rank"]["ranked"]),
        (&json!(1), &json!(3))
    );
    assert_eq!(after["rank"]["attempt"], after["results"][0]["attempt"]);
    assert!(after.get("rank_given_at").is_none(), "{after}");

    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = read(&published.instance, &administrator, &path).await;
    let rank_of = |entry: usize| {
        listed["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|results| results["entry"] == published.codes[entry].0.to_string())
            .map(|results| {
                let rank = &results["rank"];
                assert_eq!(rank["attempt"], results["attempts"][0]["attempt"]);
                (rank["rank"].clone(), rank["ranked"].clone())
            })
    };
    assert_eq!(
        [rank_of(0), rank_of(1), rank_of(2)],
        [1, 3, 1].map(|rank| Some((json!(rank), json!(3))))
    );
    let record = published
        .entries()
        .await
        .into_iter()
        .find(|listed| listed["id"] == published.codes[1].0.to_string())
        .map(|listed| listed["candidate_record"].clone())
        .expect("the entry");
    let of_record = read(
        &published.instance,
        &administrator,
        &format!(
            "/v1/candidate-records/{}/results",
            record.as_str().expect("an identifier")
        ),
    )
    .await;
    assert_eq!(
        (
            &of_record["data"][0]["rank"]["rank"],
            &of_record["data"][0]["rank"]["ranked"]
        ),
        (&json!(3), &json!(3)),
        "{of_record}"
    );
    let exported = published
        .instance
        .with_session(Method::GET, &format!("{path}/export"), &administrator)
        .send_checked()
        .await;
    let mut ranks = exported.columns(["rank", "SCORE"]);
    ranks.sort_unstable();
    assert_eq!(ranks, [["1", "1.0"], ["1", "1.0"], ["3", "0.0"]]);
}

/// The members of an examination open now whose candidates read the
/// solutions as each result is released.
fn solutions_at_completion() -> Value {
    let mut members = at_completion("score_responses_and_solutions");
    members["solutions_shown"] = json!("at_completion");
    members
}

/// The review the candidate of the entry token `entry_token` reads of their
/// released attempt `attempt`.
pub(crate) async fn read_review(published: &Published, entry_token: &str, attempt: &str) -> Value {
    let access: Value = published
        .as_candidate(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/candidate-session-tokens"),
            entry_token,
        )
        .await
        .json();
    provatia_kernel_testing::send_as_candidate(
        access["candidate_session_token"]
            .as_str()
            .expect("a candidate session token"),
        Method::GET,
        &["v1", "attempts", attempt, "review"],
        None,
    )
    .await
}

/// platform/examinations#Solutions as each result is released
/// platform/results#Window open for a month
#[tokio::test]
async fn a_candidate_reads_the_solutions_as_their_result_is_released_and_one_still_answering_none()
{
    let published = Published::by_administrator(
        (&provatia_service_testing::content::files(), 2),
        &solutions_at_completion(),
    )
    .await;
    let read = published.read().await;
    assert_eq!(
        (
            &read["results_released"],
            &read["candidates_read"],
            &read["solutions_shown"]
        ),
        (
            &json!("at_completion"),
            &json!("score_responses_and_solutions"),
            &json!("at_completion")
        )
    );
    let (first, token, attempt) = started(&published, 0).await;
    let (second, _, second_attempt) = started(&published, 1).await;
    end(&token, &attempt).await;
    read_results(&published, &first).await;

    let review = read_review(&published, &first, &attempt).await;
    assert_eq!(
        review["review_policy"], "responses_and_solutions",
        "{review}"
    );
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);
    let refused = published
        .as_candidate(
            Method::POST,
            &format!("/v1/entry/attempts/{second_attempt}/candidate-session-tokens"),
            &second,
        )
        .await;
    assert_ne!(refused.status(), StatusCode::OK);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    within(Duration::from_secs(30), || async {
        review_policy(&published).await == ReviewPolicy::ResponsesAndSolutions
    })
    .await;
}

/// A result its candidate may cancel is released as they keep it, and
/// shows them the solutions then (`specs/platform/results` "Solutions at
/// completion").
#[tokio::test]
async fn a_kept_result_shows_its_candidate_the_solutions_as_it_is_released() {
    let mut members = solutions_at_completion();
    members["candidates_may_cancel"] = json!(true);
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 1), &members)
            .await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), || async {
        published
            .as_candidate(Method::GET, "/v1/entry", &entry_token)
            .await
            .json::<Value>()["state"]
            == "completed"
    })
    .await;

    let kept = published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/attempts/{attempt}/choice"),
        )
        .bearer_auth(&entry_token)
        .json(&json!({ "choice": "kept" }))
        .send_checked()
        .await;
    assert_eq!(kept.status(), StatusCode::OK);

    read_results(&published, &entry_token).await;
    let review = read_review(&published, &entry_token, &attempt).await;
    assert_eq!(
        review["review_policy"], "responses_and_solutions",
        "{review}"
    );
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);
}

/// platform/examinations#Solutions where candidates read none
/// platform/examinations#Solutions at completion with a release by staff
/// platform/examinations#Solutions at completion with a second attempt
#[tokio::test]
async fn solutions_are_refused_where_none_are_read_and_at_completion_where_they_could_be_used() {
    let (instance, administrator, _) = signed_in(&[Role::Administrator]).await;
    let test = json!({ "id": "tst_01m92pkxq2ebc9va3d6mefk9v4", "version": 1 });
    let with = |change: &dyn Fn(&mut Value)| {
        let mut members = crate::support::examination_members(&test, &solutions_at_completion());
        change(&mut members);
        members
    };
    let none_read = with(&|members| {
        members["candidates_read"] = json!("score");
        members["solutions_shown"] = json!("at_close");
    });
    let by_staff = with(&|members| members["results_released"] = json!("by_staff"));
    let second_attempt = with(&|members| members["attempt_limit"] = json!(2));
    for members in [none_read, by_staff, second_attempt] {
        let refused = send(
            &instance,
            &administrator,
            (Method::POST, "/v1/examinations"),
            Some(&members),
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
        assert_eq!(refused["code"], "invalid_request", "{members}");
        assert_eq!(
            refused["errors"][0]["field"], "/solutions_shown",
            "{members}"
        );
    }
    let listed = read(&instance, &administrator, "/v1/examinations").await;
    assert_eq!(listed["data"], json!([]));
}

/// platform/examinations#Rank stated after solutions at completion
#[tokio::test]
async fn a_rank_is_refused_where_solutions_are_read_at_completion() {
    let published = Published::by_administrator(
        (&provatia_service_testing::content::files(), 1),
        &solutions_at_completion(),
    )
    .await;

    let refused = published
        .change(&json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } }))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let refused: Value = refused.json();
    assert_eq!(refused["errors"][0]["field"], "/rank", "{refused}");
    assert!(published.read().await.get("rank").is_none());
}

/// The planets package whose test sets the boolean `LULUS_PG` true where
/// `SCORE` is 1 or more, as a threshold of Seleksi Kedinasan does.
fn planets_with_threshold() -> Vec<(String, Vec<u8>)> {
    let score = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="3"/>"#;
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let test = String::from_utf8(bytes).expect("the test is UTF-8");
            let edited = test
                .replace(score, &format!(r#"{score}
  <qti-outcome-declaration identifier="LULUS_PG" cardinality="single" base-type="boolean"/>"#))
                .replace(
                    "</qti-outcome-processing>",
                    r#"<qti-set-outcome-value identifier="LULUS_PG"><qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-gte></qti-set-outcome-value>
  </qti-outcome-processing>"#,
                );
            assert_ne!(edited, test, "the test is edited");
            (name, edited.into_bytes())
        })
        .collect()
}

/// The rank by `SCORE` with a cut of 1 place, the multiple `multiple`, and
/// the outcome of eligibility `eligible`.
fn cut_rank(multiple: f64, eligible: &str) -> Value {
    json!({
        "outcomes": ["SCORE"],
        "shown_to_candidates": true,
        "cut": {
            "places": 1,
            "multiple": multiple,
            "label": "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13",
            "eligible": eligible,
        },
    })
}

/// platform/examinations#Cut of Seleksi Kedinasan
/// platform/examinations#Multiple of three decimals
/// platform/examinations#Eligibility by a number
#[tokio::test]
async fn a_cut_is_stated_with_its_places_multiple_label_and_eligibility() {
    let mut members = at_completion("score");
    members["rank"] = cut_rank(3.0, "LULUS_PG");
    let published = Published::by_administrator((&planets_with_threshold(), 1), &members).await;
    assert_eq!(published.read().await["rank"], cut_rank(3.0, "LULUS_PG"));

    for (rank, field) in [
        (cut_rank(1.125, "LULUS_PG"), "/rank/cut/multiple"),
        (cut_rank(3.0, "SCORE"), "/rank/cut/eligible"),
    ] {
        let refused = published.change(&json!({ "rank": rank })).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        assert_eq!(problem["errors"][0]["field"], field, "{problem}");
    }
    assert_eq!(published.read().await["rank"], cut_rank(3.0, "LULUS_PG"));
}

/// The examination of three entries ranked by `SCORE` with a cut of 1
/// place, the multiple 2, and the eligibility `LULUS_PG`, whose candidates
/// scored 1, 0, and 2, so that they are ranked 2, 3, and 1, the second below
/// the threshold, each result released.
async fn ranked_with_cut() -> Published {
    let mut members = at_completion("score");
    members["rank"] = cut_rank(2.0, "LULUS_PG");
    let published = Published::by_administrator((&planets_with_threshold(), 3), &members).await;
    let answers: [&[(&str, &str)]; 3] = [
        &[("I1", "ChoiceB")],
        &[],
        &[("I1", "ChoiceB"), ("I2", "ChoiceC")],
    ];
    for (entry, answers) in answers.iter().enumerate() {
        let (entry_token, token, attempt) = started(&published, entry).await;
        for (key, choice) in *answers {
            answer(&token, &attempt, key, choice).await;
        }
        end(&token, &attempt).await;
        read_results(&published, &entry_token).await;
    }
    published.final_results(3).await;
    published
}

/// platform/results#Cut read by a candidate
/// platform/results#Cut read by staff
/// platform/results#Export with a cut
/// platform/results#Entry below a threshold
#[tokio::test]
async fn the_cut_is_read_by_staff_in_the_export_and_by_each_candidate_with_its_rank() {
    let published = ranked_with_cut().await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let (_, token) = published.entered(published.codes[0].0).await;
    let reading = read_results(&published, &token).await;
    assert_eq!(
        (
            &reading["rank"]["rank"],
            &reading["rank"]["ranked"],
            &reading["rank"]["cut"]["within"]
        ),
        (&json!(2), &json!(3), &json!(true))
    );
    assert_eq!(
        reading["cut_label"],
        cut_rank(2.0, "LULUS_PG")["cut"]["label"]
    );

    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = read(&published.instance, &administrator, &path).await;
    let cut_of = |entry: usize| {
        listed["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|results| results["entry"] == published.codes[entry].0.to_string())
            .map(|results| results["rank"]["cut"].clone())
    };
    assert_eq!(
        [cut_of(0), cut_of(1), cut_of(2)],
        [true, false, true].map(|within| Some(json!({ "within": within, "entries_within": 2 })))
    );

    let exported = published
        .instance
        .with_session(Method::GET, &format!("{path}/export"), &administrator)
        .send_checked()
        .await;
    let mut cut = exported.columns(["rank", "within_cut"]);
    cut.sort_unstable();
    assert_eq!(cut, [["1", "true"], ["2", "true"], ["3", "false"]]);
}

/// The export computes the ranks again, which the queue's worker does within
/// 30 seconds.
///
/// platform/results#Withdrawn entry left out
/// platform/results#Withdrawn entry read before the next computation
/// platform/results#Export after a change
#[tokio::test]
async fn a_withdrawn_entry_is_left_out_of_the_rank_and_the_cut_until_it_is_reinstated() {
    let published = ranked_with_cut().await;
    published.compute_ranks().await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let standing = async || {
        let listed = read(&published.instance, &published.session, &path).await;
        published
            .codes
            .iter()
            .map(|(entry, _)| {
                let rank = listed["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|results| results["entry"] == entry.to_string())
                    .map_or(Value::Null, |results| results["rank"].clone());
                (
                    rank["rank"].clone(),
                    rank["ranked"].clone(),
                    rank["cut"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let withdrawn = published.codes[2].0;

    let answer = published
        .act(&format!("entries/{withdrawn}/withdrawal"))
        .await;

    assert_eq!(answer.status(), StatusCode::OK);
    let none = (Value::Null, Value::Null, Value::Null);
    assert_eq!(standing().await[2], none);
    let exported = published
        .instance
        .with_session(Method::GET, &format!("{path}/export"), &published.session)
        .send_checked()
        .await;
    let mut ranks = exported.columns(["rank", "within_cut"]);
    ranks.sort_unstable();
    assert_eq!(ranks, [["", ""], ["1", "true"], ["2", "false"]]);
    let cut = |within: bool, entries_within: u32| json!({ "within": within, "entries_within": entries_within });
    assert_eq!(
        standing().await,
        [
            (json!(1), json!(2), cut(true, 1)),
            (json!(2), json!(2), cut(false, 1)),
            none,
        ]
    );
    let reinstated = published
        .act(&format!("entries/{withdrawn}/reinstatement"))
        .await;
    assert_eq!(reinstated.status(), StatusCode::OK);
    published.compute_ranks().await;
    assert_eq!(
        standing().await,
        [
            (json!(2), json!(3), cut(true, 2)),
            (json!(3), json!(3), cut(false, 2)),
            (json!(1), json!(3), cut(true, 2)),
        ]
    );
}
