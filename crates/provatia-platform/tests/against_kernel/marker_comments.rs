//! The comments of markers that candidates read with their released results,
//! in an examination that shows them: those of the marks that each score rests
//! on, where their markers were told that the candidate may read them.

use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::id::ResponseToMarkId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::Answer;
use crate::marking::essay_scored_for;
use crate::practice_examinations::practice;
use crate::release_at_completion::read_results;
use crate::rescoring::rescore_essay;
use crate::score_reports::{issued, look_up};
use crate::support::{
    Published, essay_package, marked_by_one, names_any, within, write_essay_and_end,
    written_and_drawn,
};
use crate::two_markers::{SCORE, essay_of_package, essay_of_two_markers, state, take_adjudication};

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
async fn mark(published: &Published, marker: &str, taken: &Value, (score, comment): (f64, &str)) {
    let mark = json!({ "values": { "SCORE": score }, "comment": comment });
    record(published, marker, taken, &mark).await;
}

/// Records `mark` for the response `taken`, as `marker`.
async fn record(published: &Published, marker: &str, taken: &Value, mark: &Value) {
    let response = taken["id"].as_str().expect("an identifier");
    let recorded = published
        .instance
        .post(&format!("/v1/responses/{response}/marks"), marker, mark)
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
    let expected = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": false }]);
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
    let expected = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": true }]);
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

/// platform/results-release#Comments of two questions
#[tokio::test]
async fn a_candidate_reads_the_comments_in_the_order_of_the_questions() {
    let published = written_and_drawn().await;
    // Random identifiers, as those of the two responses are, may fall in the
    // order opposite to that of their questions.
    sqlx::query(
        "UPDATE responses
         SET response_id = (CASE item_key WHEN 'ESSAY' THEN 'f' ELSE '0' END
                            || '0000000-0000-4000-8000-000000000000')::uuid",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("the identifiers");
    show_comments(&published).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    for (item, comment) in [("DRAWING", "Second"), ("ESSAY", "First")] {
        let taken = held(&published.take_item(&marker, item).await);
        mark(&published, &marker, &taken, (3.0, comment)).await;
    }
    released(&published).await;

    let read = comments_read(&published).await;
    let comments = read[0].as_array().expect("the comments").iter();
    let comments: Vec<_> = comments.map(|one| &one["comments"][0]).collect();
    assert_eq!(comments, ["First", "Second"]);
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

    let expected = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": false }]);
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

    let expected = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": false }]);
    assert_eq!(comments_read(&published).await, [expected]);
}

/// The comment of the first of two markers, and that of the second.
const BOTH: [&str; 2] = ["Names the oxide.", "Clear, but short."];

/// An essay whose outcomes to mark are `SCORE` and `further`, marked by two
/// markers under `resolution`, whose tolerance is 1, with `marks`, the first
/// marker's first; with the staff sessions of the markers.
async fn marked_by_two(
    further: &[&str],
    resolution: &str,
    marks: [Value; 2],
) -> (Published, [String; 2]) {
    let further: Vec<String> = further.iter().copied().map(str::to_owned).collect();
    let files = essay_scored_for(&further);
    let (published, markers) = essay_of_package(&files, 1.0, resolution).await;
    show_comments(&published).await;
    for (marker, mark) in markers.iter().zip(&marks) {
        let taken = held(&published.take(marker).await);
        record(&published, marker, &taken, mark).await;
    }
    (published, markers)
}

/// The comments that the candidate reads of the only response of `published`.
async fn read_together(published: &Published) -> Vec<String> {
    let [read] = &comments_read(published).await[..] else {
        panic!("one entry");
    };
    if read.is_null() {
        return Vec::new();
    }
    assert_eq!(read.as_array().map(Vec::len), Some(1), "{read}");
    serde_json::from_value(read[0]["comments"].clone()).expect("the comments")
}

/// Two marks of `scores`, each with its comment of [`BOTH`].
fn commented(scores: [f64; 2]) -> [Value; 2] {
    [0, 1].map(|place| json!({ "values": { "SCORE": scores[place] }, "comment": BOTH[place] }))
}

/// platform/results-release#Higher of two marks, each with a comment
/// platform/results-release#Mean of two marks, each with a comment
/// platform/results-release#Equal marks, each with a comment
#[tokio::test]
async fn a_candidate_reads_the_comments_of_the_marks_that_their_score_rests_on() {
    for (resolution, scores, read) in [
        ("higher", [4.0, 3.0], &BOTH[..1]),
        ("higher", [3.0, 4.0], &BOTH[1..]),
        ("higher", [4.0, 4.0], &BOTH[..]),
        ("mean", [3.0, 4.0], &BOTH[..]),
    ] {
        let (published, _) = marked_by_two(&[], resolution, commented(scores)).await;
        released(&published).await;

        assert_eq!(
            read_together(&published).await,
            read,
            "the {resolution} of {scores:?}"
        );
    }
}

/// platform/results-release#Higher mark without a comment
#[tokio::test]
async fn a_candidate_reads_no_comment_where_the_higher_mark_has_none() {
    let [_, lower] = commented([4.0, 3.0]);
    let higher = json!({ "values": { "SCORE": 4 } });
    let (published, _) = marked_by_two(&[], "higher", [higher, lower]).await;
    released(&published).await;

    assert_eq!(comments_read(&published).await, [Value::Null]);
}

/// platform/results-release#Two outcomes of two marks
#[tokio::test]
async fn a_candidate_reads_the_comment_of_each_mark_that_gives_an_outcome_its_score() {
    for (first, second, read) in [([4, 2], [3, 3], &BOTH[..]), ([4, 3], [3, 2], &BOTH[..1])] {
        let mark = |[score, style]: [i32; 2], comment| json!({ "values": { "SCORE": score, "STYLE": style }, "comment": comment });
        let marks = [mark(first, BOTH[0]), mark(second, BOTH[1])];
        let (published, _) = marked_by_two(&["STYLE"], "higher", marks).await;
        released(&published).await;

        assert_eq!(
            read_together(&published).await,
            read,
            "{first:?} and {second:?}"
        );
    }
}

/// platform/results-release#Higher mark changed before the release
#[tokio::test]
async fn a_mark_changed_to_the_lower_loses_its_comment_to_the_other() {
    let (published, [first, _]) = marked_by_two(&[], "higher", commented([4.0, 3.0])).await;
    let response: ResponseToMarkId = sqlx::query_scalar("SELECT response_id FROM responses")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the response");
    let path = format!("/v1/responses/{response}");
    let tag = published.instance.tag_of(&path, &first).await;
    let changed = published
        .instance
        .replace(
            (Method::PUT, &format!("{path}/own-mark")),
            &first,
            tag.as_deref(),
            &json!({ "values": { "SCORE": 2 }, "comment": BOTH[0] }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    released(&published).await;

    assert_eq!(read_together(&published).await, &BOTH[1..]);
}

/// platform/results-release#Higher mark refused by a rescoring
#[tokio::test]
async fn a_comment_goes_with_the_mark_that_a_rescoring_refuses() {
    let (published, markers) = marked_by_two(&[], "higher", commented([4.0, 3.0])).await;
    let administrator = released(&published).await;
    assert_eq!(read_together(&published).await, &BOTH[..1]);

    rescore_essay(&published, &administrator, 3).await;
    within(Duration::from_secs(30), async || {
        state(&published).await == "awaiting_first"
    })
    .await;
    assert_eq!(comments_read(&published).await, [Value::Null]);

    for (marker, mark) in markers.iter().zip(commented([2.0, 3.0])) {
        let taken = held(&published.take(marker).await);
        record(&published, marker, &taken, &mark).await;
    }
    assert_eq!(read_together(&published).await, &BOTH[1..]);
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
    let shown = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": false }]);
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
        let has_comment =
            |result: &Value| result["marker_comments"][0]["comments"] == json!([COMMENT]);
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
    let expected = json!([{ "number": 3, "comments": [COMMENT], "score_corrected": false }]);
    assert_eq!(after["results"][0]["marker_comments"], expected);
}
