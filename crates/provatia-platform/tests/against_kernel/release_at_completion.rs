//! Results released as each attempt is completed, in an examination that
//! says so: read at the end of the attempt and again with the access code
//! before the close, the reviews the first release opens, and the solutions
//! each candidate reads as their result is released.

use std::time::Duration;

use provatia_kernel_client::ReviewPolicy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::moves::{make_up, move_entry};
use crate::releases::hold;
use crate::score_board::row_of;
use crate::support::{
    Published, end, essay_package, examination_package, open_window, planets_with_solutions,
    taken_attempt, within, work_done, write_essay_and_end,
};
use crate::withdrawals::{REASON, REFUTED, act};

/// How soon an entry is released once its attempt is completed: the 10 seconds
/// of `specs/platform/results-release` "Release at completion".
const RELEASE_DEADLINE: Duration = Duration::from_secs(10);

/// The members of an examination open now whose results are released as each
/// attempt is completed, and whose candidates read `candidates_read`.
pub(crate) fn at_completion(candidates_read: &str) -> Value {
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

/// platform/results-release#Results released at completion
/// platform/results-release#Score at the end
/// platform/results-release#First release at completion
/// platform/results-release#Code entered again after the attempt
/// platform/results-release#Told of the score at the end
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
    let events = published.instance.read("/v1/events", &administrator).await;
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

/// platform/results-release#Waiting to go on at the close
#[tokio::test]
async fn the_result_of_a_candidate_who_waits_to_go_on_as_the_examination_closes_is_released() {
    let published = planets(1, "score").await;
    started(&published, 0).await;
    // Their device failed, and they enter the code on another.
    published.enter(published.entry()).await;

    assert_eq!(published.close().await.status(), StatusCode::OK);

    let (_, token) = published.entered(published.entry()).await;
    read_results(&published, &token).await;
}

/// platform/results-release#Release at completion
#[tokio::test]
async fn an_entry_moved_while_its_attempt_was_open_is_released_once_it_is_reinstated() {
    let published = planets(1, "score").await;
    started(&published, 0).await;
    let entry = published.entry().to_string();
    let (instance, session) = (&published.instance, &published.session);
    let make_up = make_up(&published).await;
    let moved = move_entry(&published, session, (&entry, &make_up), "Taken ill").await;
    let added = moved.json::<Value>()["added"]["id"].take();
    let added = added.as_str().expect("the entry added");
    let deleted = instance
        .delete(
            &format!("/v1/examinations/{make_up}/entries/{added}"),
            session,
        )
        .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    published.final_results(1).await;
    let results = format!("/v1/examinations/{}/results", published.examination);
    let is_released = async || {
        let results = instance.read(&results, session).await;
        results["data"][0].get("released_at").is_some()
    };
    assert!(!is_released().await, "a withdrawn entry is released");

    let reinstated = published
        .act(&format!("entries/{entry}/reinstatement"))
        .await;

    assert_eq!(reinstated.status(), StatusCode::OK, "{}", reinstated.text());
    within(Duration::from_secs(60), &is_released).await;
}

/// platform/results-release#Open attempt asked for as a review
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

/// platform/results-release#Result released before its mark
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

/// platform/results-release#Score that awaits its mark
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

/// platform/results-release#First release at completion with solutions
#[tokio::test]
async fn solutions_released_at_completion_are_shown_from_the_close_on() {
    let members = at_completion("score_responses_and_solutions");
    let published = Published::by_administrator((&planets_with_solutions(), 2), &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    started(&published, 1).await;
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;
    read_results(&published, &entry_token).await;
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);
    assert_eq!(
        reviewed_item(&published, &entry_token, &attempt).await,
        (chosen("ChoiceA"), None)
    );

    assert_eq!(published.close().await.status(), StatusCode::OK);

    within(Duration::from_secs(30), || async {
        review_policy(&published).await == ReviewPolicy::ResponsesAndSolutions
    })
    .await;
    assert_eq!(
        reviewed_item(&published, &entry_token, &attempt).await,
        (chosen("ChoiceA"), Some(chosen("ChoiceB")))
    );
}

/// platform/ranks#Rank read by a candidate
/// platform/ranks#Reading a rank
#[tokio::test]
async fn a_candidate_reads_their_rank_so_far_and_from_the_close_and_staff_read_every_rank() {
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
    published.compute_ranks().await;
    let before = read_results(&published, &entry_tokens[0]).await;
    let attempt = &before["results"][0]["attempt"];
    assert_eq!(
        before["rank"],
        json!({ "rank": 1, "ranked": 3, "final": false, "to_rank": 0, "attempt": attempt })
    );
    assert_eq!(before["closes_at"], published.read().await["closes_at"]);
    assert!(before.get("ranked_attempt").is_none(), "{before}");
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (_, token) = published.entered(published.codes[0].0).await;
    let after = read_results(&published, &token).await;
    assert_eq!(
        (&after["rank"]["rank"], &after["rank"]["ranked"]),
        (&json!(1), &json!(3))
    );
    assert_eq!(after["rank"]["final"], true);
    assert_eq!(after["rank"]["attempt"], after["results"][0]["attempt"]);
    assert!(after.get("closes_at").is_none(), "{after}");

    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = published.instance.read(&path, &administrator).await;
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
    let of_record = published
        .instance
        .read(
            &format!(
                "/v1/candidate-records/{}/results",
                record.as_str().expect("an identifier")
            ),
            &administrator,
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
        .get(&format!("{path}/export"), &administrator)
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

/// The choice `choice` of an item, as a review gives it.
pub(crate) fn chosen(choice: &str) -> Value {
    json!({ "RESPONSE": { "base": { "identifier": choice } } })
}

/// The responses to the one item that the review of [`read_review`] holds,
/// and its correct responses, where the review gives them.
pub(crate) async fn reviewed_item(
    published: &Published,
    entry_token: &str,
    attempt: &str,
) -> (Value, Option<Value>) {
    let review = read_review(published, entry_token, attempt).await;
    let items = review["items"].as_array().expect("the items");
    assert_eq!(items.len(), 1, "{review}");
    let correct = items[0].get("correct_responses");
    (items[0]["responses"].clone(), correct.cloned())
}

/// platform/results-release#Solutions as each result is released
/// platform/results-release#Window open for a month
#[tokio::test]
async fn a_candidate_reads_the_solutions_as_their_result_is_released_and_one_still_answering_none()
{
    let published =
        Published::by_administrator((&planets_with_solutions(), 2), &solutions_at_completion())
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
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;
    let results = read_results(&published, &first).await;
    assert_eq!(results["solutions_readable"], json!(true), "{results}");

    assert_eq!(
        reviewed_item(&published, &first, &attempt).await,
        (chosen("ChoiceA"), Some(chosen("ChoiceB")))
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

/// What the entry token `token` reads.
async fn read_entry(published: &Published, token: &str) -> Value {
    published
        .as_candidate(Method::GET, "/v1/entry", token)
        .await
        .json()
}

/// platform/results-release#Test without show-solution
#[tokio::test]
async fn a_candidate_is_promised_no_solutions_of_a_test_that_shows_none() {
    let told_of_none = |entry: &Value| {
        assert_eq!(entry["candidates_read"], "score_and_responses", "{entry}");
        assert!(entry.get("solutions_shown").is_none(), "{entry}");
    };
    let published = Published::by_administrator(
        (&provatia_service_testing::content::files(), 1),
        &solutions_at_completion(),
    )
    .await;
    let (entry, replaced) = published.entered(published.codes[0].0).await;
    told_of_none(&entry);
    let (entry_token, token, attempt) = started(&published, 0).await;
    let ended = read_entry(&published, &replaced).await;
    assert_eq!(ended["ended"], "replaced");
    told_of_none(&ended);
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;

    let results = read_results(&published, &entry_token).await;

    assert_eq!(
        (&results["reviewable"], &results["solutions_readable"]),
        (&json!(true), &json!(false)),
        "{results}"
    );
    told_of_none(&read_entry(&published, &entry_token).await);
    assert_eq!(
        reviewed_item(&published, &entry_token, &attempt).await,
        (chosen("ChoiceA"), None)
    );
}

/// platform/results-release#Practice test sold for months
/// platform/ranks#Second attempt after the solutions
/// platform/ranks#Rank read by a candidate
/// platform/score-board#Second attempt after the solutions on the board
/// platform/results#First of two attempts
#[tokio::test]
async fn who_reads_the_solutions_after_an_attempt_is_ranked_and_shown_by_it_after_the_next() {
    let mut members = solutions_at_completion();
    members["attempt_limit"] = json!(3);
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    members["score_board"] = json!(true);
    let published = &Published::by_administrator((&planets_with_solutions(), 2), &members).await;
    let take = |entry: usize, right: bool| async move {
        let (entry_token, token, attempt) = started(published, entry).await;
        let choice = if right { "ChoiceB" } else { "ChoiceA" };
        answer(&token, &attempt, "I1", choice).await;
        end(&token, &attempt).await;
        (entry_token, attempt)
    };
    take(1, true).await;
    let (entry_token, first) = take(0, false).await;
    published.final_results(2).await;
    published.compute_ranks().await;

    let so_far = read_results(published, &entry_token).await;
    let by_first = |is_final: bool| json!({ "rank": 2, "ranked": 2, "final": is_final, "to_rank": 0, "attempt": first });
    assert_eq!(so_far["rank"], by_first(false));
    assert_eq!(
        (
            &so_far["ranked_attempt"],
            &so_far["closes_at"],
            &so_far["attempts_left"],
            &so_far["solutions_readable"],
        ),
        (
            &json!("first"),
            &published.read().await["closes_at"],
            &json!(2),
            &json!(true),
        )
    );
    assert_eq!(
        reviewed_item(published, &entry_token, &first).await,
        (chosen("ChoiceA"), Some(chosen("ChoiceB")))
    );

    let (_, second) = take(0, true).await;
    published.final_results(3).await;
    let both = |board: &Value| board["rows"].as_array().is_some_and(|rows| rows.len() == 2);
    assert_eq!(
        row_of(published, 0, both).await,
        json!({ "base": { "float": 0.0 } })
    );

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let (_, token) = published.entered(published.codes[0].0).await;
    let closed = read_results(published, &token).await;
    assert_eq!(closed["results"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        (&closed["rank"], &closed["attempts_left"]),
        (&by_first(true), &json!(0))
    );
    assert!(closed.get("closes_at").is_none(), "{closed}");
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    for attempt in [&first, &second] {
        let path = format!("/v1/attempts/{attempt}/result");
        assert_eq!(
            published.instance.read(&path, &administrator).await["attempts"],
            json!([
                { "attempt": first, "number": 1, "ranked": true },
                { "attempt": second, "number": 2, "ranked": false },
            ])
        );
    }
}

/// platform/results-release#Result of an attempt that staff ended
#[tokio::test]
async fn whoever_staff_ended_reads_their_result_and_has_no_attempt_left() {
    let mut members = at_completion("score");
    members["attempt_limit"] = json!(2);
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 1), &members).await;
    let (entry_token, ..) = started(&published, 0).await;
    let entry = published.codes[0].0;
    let terminated = published.act(&format!("entries/{entry}/termination")).await;
    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    read_results(&published, &entry_token).await;

    let (entered, token) = published.entered(entry).await;

    assert_eq!(entered["state"], "completed");
    let results = read_results(&published, &token).await;
    assert_eq!(results["results"].as_array().map(Vec::len), Some(1));
    assert_eq!(results["attempts_left"], 0);
}

/// platform/results-release#Result held back in an examination that releases at completion
#[tokio::test]
async fn a_result_held_back_is_not_released_at_the_close_by_the_assessment_platform() {
    let mut members = at_completion("score");
    members["candidates_may_cancel"] = json!(true);
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 2), &members).await;
    for position in [0, 1] {
        let (_, token, attempt) = started(&published, position).await;
        end(&token, &attempt).await;
    }
    published.completed(2).await;
    let [held_back, other] = [0, 1].map(|position: usize| published.codes[position].0);
    let held = hold(
        &published,
        &published.session,
        &[held_back],
        "Being looked into",
    )
    .await;
    assert_eq!(held.status(), StatusCode::OK, "{}", held.text());

    assert_eq!(published.close().await.status(), StatusCode::OK);
    work_done(&published.instance, "releases").await;

    let readable = async |entry| published.entered(entry).await.0["results_readable"].clone();
    assert_eq!(
        [readable(held_back).await, readable(other).await],
        [false, true]
    );
    let named = published
        .release(&published.session, Some(&[held_back]))
        .await;
    assert_eq!(named.status(), StatusCode::OK, "{}", named.text());
    assert_eq!(readable(held_back).await, true);
}

/// A result its candidate may cancel is released as they keep it, and shows
/// them the solutions then (`specs/platform/results-release` "Solutions at
/// completion").
#[tokio::test]
async fn a_kept_result_shows_its_candidate_the_solutions_as_it_is_released() {
    let mut members = solutions_at_completion();
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&planets_with_solutions(), 1), &members).await;
    let (entry_token, token, attempt) = started(&published, 0).await;
    answer(&token, &attempt, "I1", "ChoiceA").await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), || async {
        read_entry(&published, &entry_token).await["state"] == "completed"
    })
    .await;

    let kept = published.choose(&entry_token, &attempt, "kept").await;
    assert_eq!(kept.status(), StatusCode::OK);

    read_results(&published, &entry_token).await;
    assert_eq!(
        reviewed_item(&published, &entry_token, &attempt).await,
        (chosen("ChoiceA"), Some(chosen("ChoiceB")))
    );
    assert_eq!(review_policy(&published).await, ReviewPolicy::Responses);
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

/// platform/ranks#Cut of Seleksi Kedinasan
/// platform/ranks#Multiple of three decimals
/// platform/ranks#Eligibility by a number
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

/// platform/ranks#Cut read by a candidate
/// platform/ranks#Cut read by staff
/// platform/results#Export with a cut
/// platform/ranks#Entry below a threshold
/// platform/ranks#Cut read below a threshold
#[tokio::test]
async fn the_cut_is_read_by_staff_in_the_export_and_by_each_candidate_with_its_rank() {
    let published = ranked_with_cut().await;
    published.compute_ranks().await;
    let (_, token) = published.entered(published.codes[0].0).await;
    let before = read_results(&published, &token).await;
    assert_eq!(before["rank"]["rank"], 2, "{before}");
    assert_eq!(
        (before["rank"].get("cut"), before.get("cut_label")),
        (None, None)
    );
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
    let (_, token) = published.entered(published.codes[1].0).await;
    let outside = read_results(&published, &token).await;
    assert_eq!(outside["rank"]["cut"]["eligible"], false, "{outside}");

    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = published.instance.read(&path, &administrator).await;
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
        [true, false, true].map(|within| Some(
            json!({ "within": within, "entries_within": 2, "eligible": within })
        ))
    );

    let exported = published
        .instance
        .get(&format!("{path}/export"), &administrator)
        .await;
    let mut cut = exported.columns(["rank", "rank_final", "within_cut"]);
    cut.sort_unstable();
    let expected = [
        ["1", "true", "true"],
        ["2", "true", "true"],
        ["3", "true", "false"],
    ];
    assert_eq!(cut, expected);
}

/// The export computes the ranks again, which the queue's worker does within
/// 30 seconds.
///
/// platform/ranks#Withdrawn entry left out
/// platform/ranks#Withdrawn entry read before the next computation
/// platform/ranks#Export after a change
#[tokio::test]
async fn a_withdrawn_entry_is_left_out_of_the_rank_and_the_cut_until_it_is_reinstated() {
    let published = ranked_with_cut().await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let path = format!("/v1/examinations/{}/results", published.examination);
    let standing = async || {
        let listed = published.instance.read(&path, &published.session).await;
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
    let (session, withdrawn) = (&published.session, published.codes[2].0);

    act(&published, session, withdrawn, "withdrawal", REASON).await;

    let none = (Value::Null, Value::Null, Value::Null);
    assert_eq!(standing().await[2], none);
    let exported = published
        .instance
        .get(&format!("{path}/export"), &published.session)
        .await;
    let mut ranks = exported.columns(["rank", "within_cut"]);
    ranks.sort_unstable();
    assert_eq!(ranks, [["", ""], ["1", "true"], ["2", "false"]]);
    let cut = |within: bool, entries_within: u32| json!({ "within": within, "entries_within": entries_within, "eligible": within });
    assert_eq!(
        standing().await,
        [
            (json!(1), json!(2), cut(true, 1)),
            (json!(2), json!(2), cut(false, 1)),
            none,
        ]
    );
    act(&published, session, withdrawn, "reinstatement", REFUTED).await;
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
