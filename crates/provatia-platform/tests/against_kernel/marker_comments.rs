//! The comments of markers that candidates read with their released results,
//! in an examination that shows them: the last of the marks that made each
//! score, where its marker was told that the candidate may read it.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::Answer;
use crate::practice_examinations::practice;
use crate::release_at_completion::read_results;
use crate::score_reports::{issued, look_up};
use crate::support::{
    Published, essay_package, marked_by_one, names_any, within, write_essay_and_end,
};
use crate::two_markers::{SCORE, essay_of_two_markers, take_adjudication};

const COMMENT: &str = "Names the oxide, not how it formed.";

/// Has the examination of `published` show its candidates their score and the
/// comments of their markers.
async fn show_comments(published: &Published) {
    let shown = json!({ "candidates_read": "score", "marker_comments_shown": true });
    let changed = published.change(&shown).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// The response `taken` answers a marker with.
fn held(taken: &Answer) -> Value {
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    taken.json()
}

/// Records `score` and `comment` for the response `taken`, as `marker`.
async fn mark(published: &Published, marker: &str, taken: &Value, given: (f64, &str)) {
    let response = taken["id"].as_str().expect("an identifier");
    let recorded = published
        .instance
        .post(
            &format!("/v1/responses/{response}/marks"),
            marker,
            &json!({ "values": { "SCORE": given.0 }, "comment": given.1 }),
        )
        .await;
    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
}

/// Closes the examination of `published`, releases its results, and returns
/// the staff session of the administrator who does.
async fn released(published: &Published) -> String {
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    administrator
}

/// The comments the candidate of each entry of `published` reads.
async fn comments_read(published: &Published) -> Vec<Value> {
    let mut read = Vec::new();
    for (entry, _) in &published.codes {
        let token = published.enter(*entry).await;
        let results = read_results(published, &token).await;
        read.push(results["results"][0]["marker_comments"].clone());
    }
    read
}

/// platform/results-release#Essay with a comment
/// platform/results-release#Score corrected after the comment
/// platform/results-release#Comment in no document
/// platform/results-release#Comments turned off after the release
#[tokio::test]
async fn a_candidate_reads_the_comment_of_their_marker_with_their_released_result() {
    let (published, marker) = marked_by_one(1).await;
    show_comments(&published).await;
    let taken = held(&published.take(&marker).await);
    assert_eq!(taken["comment_shown"], true);
    mark(&published, &marker, &taken, (3.0, COMMENT)).await;
    let administrator = released(&published).await;

    let entry_token = published.enter(published.entry()).await;
    let results = read_results(&published, &entry_token).await;
    let expected = json!([{ "number": 3, "comment": COMMENT, "score_corrected": false }]);
    assert_eq!(results["results"][0]["marker_comments"], expected);
    assert!(!names_any(&results.to_string(), "stf_"), "{results}");

    let response = taken["id"].as_str().expect("an identifier");
    let correction = json!({ "outcome": "SCORE", "value": 4, "reason": "Appeal upheld" });
    let corrected = published
        .instance
        .correct(response, &administrator, &correction)
        .await;
    assert_eq!(corrected.status(), StatusCode::CREATED);
    let results = read_results(&published, &entry_token).await;
    let expected = json!([{ "number": 3, "comment": COMMENT, "score_corrected": true }]);
    assert_eq!(results["results"][0]["marker_comments"], expected);
    assert!(!results.to_string().contains("Appeal"), "{results}");

    let path = format!("/v1/examinations/{}", published.examination);
    let reporting = json!({ "score_reports": true });
    let changed = published
        .instance
        .patch(&path, &administrator, &reporting)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let number = issued(&published, &administrator, published.entry()).await;
    let (status, report) = look_up(&published, &number).await;
    assert_eq!(status, StatusCode::OK);
    let stored: Value = sqlx::query_scalar("SELECT held FROM score_reports")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("what the report holds");
    for written in [report.to_string(), stored.to_string()] {
        assert!(!written.contains("Names the oxide"), "{written}");
    }

    let changed = published
        .change(&json!({ "marker_comments_shown": false }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    assert_eq!(comments_read(&published).await, [Value::Null]);
}

/// An essay that two markers gave 2 and 5, each with a comment, with the staff
/// session of the adjudicator, and the response that they have taken.
async fn taken_for_adjudication() -> (Published, String, Value) {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    show_comments(&published).await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    for (marker, given) in [
        (&first, (2.0, "Names rust alone.")),
        (&second, (5.0, "Complete.")),
    ] {
        let taken = held(&published.take(marker).await);
        assert_eq!(taken["comment_shown"], true);
        mark(&published, marker, &taken, given).await;
    }
    let taken = held(&take_adjudication(&published, &third).await);
    assert_eq!(taken["comment_shown"], true);
    (published, third, taken)
}

/// platform/results-release#Comments of two markers and an adjudicator
#[tokio::test]
async fn a_candidate_reads_the_comment_of_the_adjudicator_alone() {
    let (published, third, taken) = taken_for_adjudication().await;
    mark(&published, &third, &taken, (4.0, COMMENT)).await;
    // The clock of an instance whose computer is behind makes the lower
    // identifiers.
    sqlx::query(
        "UPDATE marks SET mark_id = '01000000-0000-7000-8000-000000000000' WHERE comment = $1",
    )
    .bind(COMMENT)
    .execute(&published.instance.database.pool)
    .await
    .expect("the last mark has the lowest identifier");
    released(&published).await;

    let expected = json!([{ "number": 3, "comment": COMMENT, "score_corrected": false }]);
    assert_eq!(comments_read(&published).await, [expected]);
}

/// platform/results-release#Adjudicator without a comment
#[tokio::test]
async fn a_candidate_reads_no_comment_where_the_adjudicator_wrote_none() {
    let (published, third, taken) = taken_for_adjudication().await;
    let response = taken["id"].as_str().expect("an identifier");
    let recorded = published
        .mark(&third, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(recorded.status(), StatusCode::CREATED);
    released(&published).await;

    assert_eq!(comments_read(&published).await, [Value::Null]);
}

/// platform/results-release#Comment of the first marker alone
#[tokio::test]
async fn a_candidate_reads_the_comment_of_the_first_marker_where_the_second_wrote_none() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    show_comments(&published).await;
    let taken = held(&published.take(&first).await);
    mark(&published, &first, &taken, (4.0, COMMENT)).await;
    let taken = held(&published.take(&second).await);
    let response = taken["id"].as_str().expect("an identifier");
    let recorded = published
        .mark(&second, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(recorded.status(), StatusCode::CREATED);
    released(&published).await;

    let expected = json!([{ "number": 3, "comment": COMMENT, "score_corrected": false }]);
    assert_eq!(comments_read(&published).await, [expected]);
}

/// platform/results-release#Comment written before the choice
#[tokio::test]
async fn a_comment_written_before_the_choice_stays_with_staff() {
    let (published, marker) = marked_by_one(2).await;
    let taken = held(&published.take(&marker).await);
    assert_eq!(taken["comment_shown"], false);
    mark(&published, &marker, &taken, (2.0, "Copied from a friend?")).await;
    show_comments(&published).await;
    let taken = held(&published.take(&marker).await);
    mark(&published, &marker, &taken, (3.0, COMMENT)).await;
    released(&published).await;

    let mut read = comments_read(&published).await;
    // The first essay a marker takes is one of the two at random.
    read.sort_by_key(Value::is_array);
    let shown = json!([{ "number": 3, "comment": COMMENT, "score_corrected": false }]);
    assert_eq!(read, [Value::Null, shown]);
}

/// platform/marking#Choice turned on while a response is taken
/// platform/marking#Response passed to another marker
#[tokio::test]
async fn a_marker_is_told_one_thing_of_their_comment_while_they_hold_the_response() {
    let (published, first) = marked_by_one(2).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let kept = held(&published.take(&first).await);
    let passed = held(&published.take(&second).await);
    show_comments(&published).await;

    let path = format!("/v1/responses/{}", kept["id"].as_str().expect("an id"));
    let read = published.instance.get(&path, &first).await;
    assert_eq!(read.json::<Value>()["comment_shown"], false);
    let again = held(&published.take(&first).await);
    assert_eq!(again["id"], kept["id"]);
    assert_eq!(again["comment_shown"], false);
    mark(&published, &first, &again, (2.0, "For staff alone.")).await;

    let path = format!(
        "/v1/responses/{}/reservation",
        passed["id"].as_str().expect("an id")
    );
    let returned = published.instance.delete(&path, &second).await;
    assert_eq!(returned.status(), StatusCode::NO_CONTENT);
    let taken = held(&published.take(&first).await);
    assert_eq!(taken["id"], passed["id"]);
    assert_eq!(taken["comment_shown"], true);
    mark(&published, &first, &taken, (3.0, COMMENT)).await;
    released(&published).await;

    let read = json!(comments_read(&published).await).to_string();
    assert!(read.contains(COMMENT), "{read}");
    assert!(!read.contains("For staff alone."), "{read}");
}

/// platform/results-release#Second result still to be kept
#[tokio::test]
async fn a_comment_stays_away_from_a_result_that_its_candidate_has_still_to_keep() {
    let mut members = practice();
    members["marker_comments_shown"] = json!(true);
    members["candidates_may_cancel"] = json!(true);
    members["attempt_limit"] = json!(2);
    let published = Published::by_administrator((&essay_package(), 1), &members).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let comments = async |entry_token: &str| -> Vec<bool> {
        let read = read_results(&published, entry_token).await;
        let results = read["results"].as_array().expect("the results");
        let has_comment = |result: &Value| result["marker_comments"][0]["comment"] == COMMENT;
        results.iter().map(has_comment).collect()
    };
    let mut read = Vec::new();
    for number in 1..=2 {
        let entry_token = published.enter(published.entry()).await;
        write_essay_and_end(&published, &entry_token).await;
        within(Duration::from_secs(30), || async {
            published.responses().await == number
        })
        .await;
        let taken = held(&published.take(&marker).await);
        mark(&published, &marker, &taken, (4.0, COMMENT)).await;
        if number == 2 {
            read.push(comments(&entry_token).await);
        }
        let offered = published
            .as_candidate(Method::GET, "/v1/entry/choice", &entry_token)
            .await;
        let offered: Value = offered.json_with(StatusCode::OK);
        let attempt = offered["attempt"].as_str().expect("an attempt");
        let kept = published.choose(&entry_token, attempt, "kept").await;
        assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
        read.push(comments(&entry_token).await);
    }

    let mut shown = read.iter().map(|results| {
        let shown = results.iter().filter(|shown| **shown);
        (results.len(), shown.count())
    });
    assert_eq!(shown.next(), Some((1, 1)));
    assert_eq!(shown.next(), Some((2, 1)));
    assert_eq!(shown.next(), Some((2, 2)));
}

/// platform/results-release#Practice essay marked after the end
#[tokio::test]
async fn a_comment_of_a_practice_essay_is_read_once_its_mark_is_recorded() {
    let mut members = practice();
    members["marker_comments_shown"] = json!(true);
    let published = Published::of_members((&essay_package(), 1), &members).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let entry_token = published.enter(published.entry()).await;
    write_essay_and_end(&published, &entry_token).await;

    let awaiting = read_results(&published, &entry_token).await;
    assert_eq!(awaiting["results"][0]["status"], "awaiting_marking");
    assert_eq!(awaiting["results"][0]["marker_comments"], Value::Null);
    within(Duration::from_secs(30), || async {
        published.responses().await == 1
    })
    .await;
    let taken = held(&published.take(&marker).await);
    mark(&published, &marker, &taken, (4.0, COMMENT)).await;

    let after = read_results(&published, &entry_token).await;
    let expected = json!([{ "number": 3, "comment": COMMENT, "score_corrected": false }]);
    assert_eq!(after["results"][0]["marker_comments"], expected);
}
