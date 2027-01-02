//! Two markers against a kernel: the resolution of their marks, and the
//! adjudication of the responses no resolution settles.

use provatia_kernel_client::{QtiIdentifier, ResultStatus};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::ResponseToMarkId;
use provatia_platform::marking::settlements;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::rescoring::{rescore_essay, rescored_unread};
use crate::support::{
    Published, essay_package, essay_worth, essays_written, essays_written_through, names_any,
    the_attempt,
};

/// The outcome of the essay a person scores, with its base type: `SCORE`
/// is a float, as QTI 3.0.1 requires of it.
pub(crate) const SCORE: (&str, &str) = ("SCORE", "float");
/// An outcome of whole numbers in its place.
const POINTS: (&str, &str) = ("POINTS", "integer");

/// An examination of one written essay, whose outcome to mark is `outcome`,
/// with two markers, `tolerance`, and `resolution`, and the staff sessions
/// of two markers.
pub(crate) async fn essay_of_two_markers(
    (outcome, base_type): (&str, &str),
    tolerance: f64,
    resolution: &str,
) -> (Published, [String; 2]) {
    let files: Vec<(String, Vec<u8>)> = essay_package()
        .into_iter()
        .map(|(path, bytes)| {
            if path != "items/essay.xml" {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            let declared = |(outcome, base_type)| {
                format!(r#""{outcome}" cardinality="single" base-type="{base_type}""#)
            };
            assert!(item.contains(&declared(SCORE)), "the essay declares SCORE");
            let item = item.replace(&declared(SCORE), &declared((outcome, base_type)));
            (path, item.into_bytes())
        })
        .collect();
    essay_of_package(&files, tolerance, resolution).await
}

/// As [`essay_of_two_markers`], of the essay package of `files`.
pub(crate) async fn essay_of_package(
    files: &[(String, Vec<u8>)],
    tolerance: f64,
    resolution: &str,
) -> (Published, [String; 2]) {
    let marking = json!({ "markers": 2, "tolerance": tolerance, "resolution": resolution });
    let published = essays_written(1, files, &marking).await;
    let first = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    (published, [first, second])
}

/// The answer to `marker` taking the essay and recording `score`.
pub(crate) async fn take_and_mark(published: &Published, marker: &str, score: &Value) -> Answer {
    let taken = published.take(marker).await;
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    let taken: Value = taken.json();
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    let mut values = json!({});
    values[text(&taken["outcomes"][0]["identifier"])] = score.clone();
    published.mark(marker, &text(&taken["id"]), &values).await
}

/// The answer to `marker` taking the next adjudication of the essay.
pub(crate) async fn take_adjudication(published: &Published, marker: &str) -> Answer {
    published
        .instance
        .post(
            &format!(
                "/v1/examinations/{}/items/ESSAY/next-adjudication",
                published.examination
            ),
            marker,
            None,
        )
        .await
}

/// The state of the only response.
pub(crate) async fn state(published: &Published) -> String {
    sqlx::query_scalar("SELECT state FROM responses")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the response")
}

/// The status of the only result, its revision, and the score of the essay
/// it holds.
pub(crate) async fn result(published: &Published) -> (ResultStatus, u32, Option<f64>) {
    let attempt = the_attempt(published).await;
    let result = published
        .kernel
        .get_result(&attempt)
        .await
        .expect("the result");
    let mut items = result.items.iter();
    let essay = items.find(|item| item.key == "ESSAY").expect("the essay");
    let outcome: String = sqlx::query_scalar("SELECT outcomes[1] FROM responses")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the response");
    let outcome = QtiIdentifier::from(outcome);
    let score = if essay.awaiting_scores.contains(&outcome) {
        None
    } else {
        essay.outcomes[&outcome].number()
    };
    (result.status, result.revision, score)
}

/// The actor of each audit record of a mark, and how many events say that a
/// response is settled, and awaits adjudication.
pub(crate) async fn recorded(published: &Published) -> (Vec<String>, i64, i64) {
    let pool = &published.instance.database.pool;
    let marks = sqlx::query_scalar(
        "SELECT staff_members.email_address FROM audit_records
         JOIN staff_members ON staff_member_id = actor_id
         WHERE action = 'mark.record' ORDER BY audit_record_id",
    )
    .fetch_all(pool)
    .await
    .expect("the audit records");
    let (settled, adjudications) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE type = 'response.settled'),
                count(*) FILTER (WHERE type = 'response.awaiting_adjudication')
         FROM events",
    )
    .fetch_one(pool)
    .await
    .expect("the events");
    (marks, settled, adjudications)
}

/// Sends the kernel the scores that it was not sent, as the queue does once
/// the request that gave them has had its time, which no test may wait for.
pub(crate) async fn send_due(published: &Published) {
    let settling: Vec<ResponseToMarkId> =
        sqlx::query_scalar("SELECT response_id FROM responses WHERE state = 'settling'")
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the responses");
    let tenant = published.tenant().await;
    for response in &settling {
        settlements::send(&tenant, response)
            .await
            .expect("the scores are sent");
    }
}

/// The marks the database holds: those in the ranges of the version that scores
/// their response, and those in others.
pub(crate) async fn marks_held(published: &Published) -> (i64, i64) {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE other_ranges IS NULL), count(other_ranges) FROM marks",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the marks")
}

/// platform/marking#First of two marks
/// platform/marking#Equal marks
/// platform/marking#Nothing left for this marker
/// platform/marking#Second marker
/// platform/events#Response settled by two equal marks
#[tokio::test]
async fn two_equal_marks_settle_the_response_and_the_first_alone_supplies_nothing() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 0.0, "higher").await;

    let one = take_and_mark(&published, &first, &json!(4)).await;

    assert_eq!(one.status(), StatusCode::CREATED);
    assert_eq!(state(&published).await, "awaiting_second");
    assert_eq!(
        result(&published).await,
        (ResultStatus::PendingExternalScoring, 1, None)
    );
    let nothing = published.take(&first).await;
    assert_eq!(nothing.status(), StatusCode::CONFLICT);
    assert_eq!(nothing.json::<Value>()["code"], "no_response_to_mark");

    let taken: Value = published.take(&second).await.json();
    let mut members: Vec<&String> = taken.as_object().expect("members").keys().collect();
    members.sort();
    assert_eq!(
        members,
        [
            "comment_shown",
            "examination_title",
            "id",
            "kernel_url",
            "markup",
            "number",
            "outcomes",
            "reservation_ends_at",
            "responses",
            "stands_at_once",
            "stimuli",
            "title"
        ],
        "the response holds no sign of the first mark"
    );
    take_and_mark(&published, &second, &json!(4)).await;

    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
    assert_eq!(
        recorded(&published).await,
        (
            vec!["ani@example.org".to_owned(), "budi@example.org".to_owned()],
            1,
            0
        )
    );
}

/// platform/marking#Within the tolerance, higher
/// platform/marking#Within the tolerance, mean
/// platform/marking#Whole mean of an integer outcome
#[tokio::test]
async fn two_marks_within_the_tolerance_are_settled_with_their_resolution() {
    for (outcome, tolerance, resolution, marks, settled) in [
        (SCORE, 1.0, "higher", [3, 4], 4.0),
        (SCORE, 1.0, "mean", [3, 4], 3.5),
        (POINTS, 2.0, "mean", [3, 5], 4.0),
    ] {
        let (published, markers) = essay_of_two_markers(outcome, tolerance, resolution).await;
        for (marker, mark) in markers.iter().zip(marks) {
            take_and_mark(&published, marker, &json!(mark)).await;
        }

        assert_eq!(
            result(&published).await,
            (ResultStatus::Final, 2, Some(settled)),
            "{outcome:?}, {resolution}"
        );
    }
}

/// platform/marking#Beyond the tolerance
#[tokio::test]
async fn two_marks_beyond_the_tolerance_await_adjudication_and_supply_nothing() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    take_and_mark(&published, &first, &json!(2)).await;

    take_and_mark(&published, &second, &json!(5)).await;

    assert_eq!(state(&published).await, "awaiting_adjudication");
    assert_eq!(
        result(&published).await,
        (ResultStatus::PendingExternalScoring, 1, None)
    );
    let (_, settled, adjudications) = recorded(&published).await;
    assert_eq!((settled, adjudications), (0, 1));
}

/// platform/marking#Second mark that differs
#[tokio::test]
async fn the_second_marker_is_told_the_same_whether_or_not_the_two_agree() {
    let mut told = Vec::new();
    for mark in [2, 5] {
        let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
        take_and_mark(&published, &first, &json!(2)).await;

        let answer: Value = take_and_mark(&published, &second, &json!(mark))
            .await
            .json();

        let members = answer.as_object().expect("members").keys();
        let members: Vec<String> = members.cloned().collect();
        let path = format!(
            "/v1/examinations/{}/marking-progress",
            published.examination
        );
        let progress = published.instance.read(&path, &second).await;
        told.push((members, progress["items"][0]["responses"].clone()));
    }

    let counts = json!({
        "awaiting_first_mark": 0, "awaiting_second_mark": 0, "awaiting_adjudication": 0,
        "awaiting_others": 0, "marked": 1,
    });
    let alike = (vec!["id".to_owned(), "response".to_owned()], counts);
    assert_eq!(told, [alike.clone(), alike]);
}

/// platform/marking#Mean of an integer outcome
#[tokio::test]
async fn a_mean_that_is_no_whole_number_of_an_integer_outcome_awaits_adjudication() {
    let (published, [first, second]) = essay_of_two_markers(POINTS, 1.0, "mean").await;
    take_and_mark(&published, &first, &json!(3)).await;

    take_and_mark(&published, &second, &json!(4)).await;

    assert_eq!(state(&published).await, "awaiting_adjudication");
}

/// platform/marking#First of two marks given in another range
#[tokio::test]
async fn a_second_mark_settles_nothing_with_a_first_out_of_other_points() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    take_and_mark(&published, &first, &json!(5)).await;
    rescore_essay(&published, &administrator, 4).await;

    let other = take_and_mark(&published, &second, &json!(4)).await;

    assert_eq!(other.status(), StatusCode::CREATED, "{}", other.text());
    assert_eq!(state(&published).await, "awaiting_second");
    let anew = take_and_mark(&published, &first, &json!(3)).await;
    assert_eq!(anew.status(), StatusCode::CREATED, "{}", anew.text());
    assert_eq!(marks_held(&published).await, (2, 1));
    let (status, _, score) = result(&published).await;
    assert_eq!((status, score), (ResultStatus::Final, Some(4.0)));
}

/// The follower has yet to read that the rescoring reached the response, whose
/// first mark counts until then. With the second it would ask for a third
/// marker, to decide between 4 of 5 and 8 of 10.
#[tokio::test]
async fn a_second_mark_right_after_a_rescoring_settles_nothing_with_a_first_out_of_other_points() {
    let proxy = RecordingProxy::start().await;
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let content = (&essay_package()[..], 1);
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let first = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let given = take_and_mark(&published, &first, &json!(4)).await;
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    let page = rescored_unread(&proxy, &published, &essay_worth(10)).await;

    let other = take_and_mark(&published, &second, &json!(8)).await;

    assert_eq!(other.status(), StatusCode::CREATED, "{}", other.text());
    assert_eq!(state(&published).await, "awaiting_second");
    assert_eq!(marks_held(&published).await, (1, 1));
    page.release();
}

/// platform/marking#Adjudication between two marks given in another range
#[tokio::test]
async fn two_marks_that_await_adjudication_wait_once_the_range_is_another() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    for (marker, points) in [(&first, 2), (&second, 5)] {
        take_and_mark(&published, marker, &json!(points)).await;
    }
    assert_eq!(state(&published).await, "awaiting_adjudication");

    rescore_essay(&published, &administrator, 10).await;

    assert_eq!(state(&published).await, "awaiting_first");
    let nothing = take_adjudication(&published, &third).await;
    assert_eq!(nothing.json::<Value>()["code"], "no_response_to_mark");
    let reopened: i64 =
        sqlx::query_scalar("SELECT count(*) FROM events WHERE type = 'response.reopened'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the events");
    assert_eq!(reopened, 1);
}

#[tokio::test]
async fn a_mark_of_an_integer_outcome_is_a_whole_number() {
    let (published, [first, _]) = essay_of_two_markers(POINTS, 0.0, "higher").await;

    let refused = take_and_mark(&published, &first, &json!(3.5)).await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/values/POINTS"
    );
    let whole = take_and_mark(&published, &first, &json!(3)).await;
    assert_eq!(whole.status(), StatusCode::CREATED);
}

/// platform/marking#Third marker decides
/// platform/marking#Marker of the response
#[tokio::test]
async fn a_marker_who_gave_neither_mark_adjudicates_shown_both_without_their_markers() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let response: Value = published.take(&first).await.json();
    let response = response["id"].as_str().expect("an identifier").to_owned();
    let noted = published
        .instance
        .post(
            &format!("/v1/responses/{response}/marks"),
            &first,
            &json!({ "values": { "SCORE": 2 }, "comment": "Names rust alone." }),
        )
        .await;
    assert_eq!(noted.status(), StatusCode::CREATED);
    let early = take_adjudication(&published, &third).await;
    assert_eq!(early.json::<Value>()["code"], "no_response_to_mark");
    take_and_mark(&published, &second, &json!(5)).await;

    for marker in [&first, &second] {
        let nothing = take_adjudication(&published, marker).await;
        assert_eq!(nothing.status(), StatusCode::CONFLICT);
        assert_eq!(nothing.json::<Value>()["code"], "no_response_to_mark");
    }
    let unmarked = published.take(&third).await;
    assert_eq!(unmarked.status(), StatusCode::CONFLICT);
    let taken = take_adjudication(&published, &third).await;
    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    assert!(!names_any(taken.text(), "stf_"), "a mark names its marker");
    let taken: Value = taken.json();
    assert_eq!(taken["id"], response);
    let ranges = json!({ "SCORE": { "minimum": 0.0, "maximum": 5.0 } });
    assert_eq!(
        taken["marks"],
        json!([
            { "values": { "SCORE": 2.0 }, "ranges": ranges, "comment": "Names rust alone." },
            { "values": { "SCORE": 5.0 }, "ranges": ranges },
        ])
    );
    let again = published
        .instance
        .get(&format!("/v1/responses/{response}"), &third)
        .await;
    assert_eq!(again.json::<Value>()["marks"], taken["marks"]);
    published
        .mark(&third, &response, &json!({ "SCORE": 4 }))
        .await;

    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
    assert_eq!(marks_held(&published).await, (3, 0));
    let (marks, settled, adjudications) = recorded(&published).await;
    assert_eq!((marks.len(), settled, adjudications), (3, 1, 1));
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let attempt = the_attempt(&published).await;
    let path = format!("/v1/attempts/{attempt}/result");
    let result = published.instance.read(&path, &administrator).await;
    let comments: Vec<&Value> = result["items"]
        .as_array()
        .expect("the items")
        .iter()
        .filter_map(|item| item["marks"]["marks"].as_array())
        .flatten()
        .filter_map(|mark| mark.get("comment"))
        .collect();
    assert_eq!(comments, ["Names rust alone."]);
}

/// The first marker's take, repeated with its idempotency key once the
/// response awaits adjudication, discloses neither mark.
#[tokio::test]
async fn a_take_repeated_once_its_response_awaits_adjudication_shows_no_mark() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    let take = || {
        published
            .instance
            .with_session(
                Method::POST,
                &format!(
                    "/v1/examinations/{}/items/ESSAY/next-response",
                    published.examination
                ),
                &first,
            )
            .header("Idempotency-Key", "take-1")
            .send_checked()
    };
    let taken: Value = take().await.json();
    let response = taken["id"].as_str().expect("an identifier");
    published
        .mark(&first, response, &json!({ "SCORE": 2 }))
        .await;
    take_and_mark(&published, &second, &json!(5)).await;
    assert_eq!(state(&published).await, "awaiting_adjudication");

    let repeated = take().await;

    assert_eq!(repeated.status(), StatusCode::CREATED);
    let repeated: Value = repeated.json();
    assert_eq!(repeated["id"], taken["id"]);
    assert_eq!(repeated["reservation_ends_at"], Value::Null);
    assert_eq!(repeated.get("marks"), None);
}

/// Two programs that name their requests alike give the same mark: the second
/// learns that its own is not recorded, and gives it under another key.
#[tokio::test]
async fn the_key_of_one_markers_mark_answers_for_no_mark_of_another() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 0.0, "higher").await;
    let mark = async |marker: &str, key: &str| {
        let taken: Value = published.take(marker).await.json();
        let path = format!("/v1/responses/{}/marks", taken["id"].as_str().expect("one"));
        published
            .instance
            .with_session(Method::POST, &path, marker)
            .header("Idempotency-Key", key)
            .json(&json!({ "values": { "SCORE": 4 } }))
            .send_checked()
            .await
    };

    let one = mark(&first, "mark-1").await;
    let refused = mark(&second, "mark-1").await;
    let other = mark(&second, "mark-2").await;

    assert_eq!(one.status(), StatusCode::CREATED);
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "idempotency_key_reused");
    assert_eq!(other.status(), StatusCode::CREATED);
    assert_eq!(marks_held(&published).await, (2, 0));
}
