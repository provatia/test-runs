//! Two markers against a kernel: the resolution of their marks, the
//! adjudication of the responses no resolution settles, and a settlement
//! the kernel carried out whose commit was lost.

use provatia_kernel_client::{KernelUrl, QtiIdentifier, ResultStatus};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::kernel::Kernel;
use provatia_platform::marking::settlements;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::instance::{Answer, SendChecked, sealing_key};
use crate::support::{
    Published, essay_package, essays_written, essays_written_through, names_any, read, the_attempt,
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
    let marking = json!({ "markers": 2, "tolerance": tolerance, "resolution": resolution });
    let published = essays_written(1, &files, &marking).await;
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
        .with_session(
            Method::POST,
            &format!(
                "/v1/examinations/{}/items/ESSAY/next-adjudication",
                published.examination
            ),
            marker,
        )
        .send_checked()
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
    let essay = published
        .kernel
        .get_result_item(&attempt, "ESSAY")
        .await
        .expect("the essay");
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

/// Settles the responses with a pending mark, as the queue does, once each
/// mark was given `minutes` minutes earlier, which no test may wait for.
pub(crate) async fn settle(published: &Published, minutes: i32) {
    let pool = &published.instance.database.pool;
    sqlx::query(
        "UPDATE marks SET recorded_at = recorded_at - make_interval(mins => $1) WHERE pending",
    )
    .bind(minutes)
    .execute(pool)
    .await
    .expect("the marks given earlier");
    let kernel =
        Kernel::new(KernelUrl::new(provatia_kernel_testing::kernel_url()).expect("a kernel URL"));
    settlements::settle_each(
        pool,
        &kernel,
        &sealing_key(),
        published.organization().await,
    )
    .await
    .expect("the responses are settled");
}

/// The marks the database holds, recorded and pending.
pub(crate) async fn marks_held(published: &Published) -> (i64, i64) {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE NOT pending), count(*) FILTER (WHERE pending) FROM marks",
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
    assert_eq!(one.json::<Value>()["settled"], false);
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
            "stimuli",
            "title"
        ],
        "the response holds no sign of the first mark"
    );
    let other = take_and_mark(&published, &second, &json!(4)).await;

    assert_eq!(other.json::<Value>()["settled"], true);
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

    let other = take_and_mark(&published, &second, &json!(5)).await;

    assert_eq!(other.json::<Value>()["settled"], false);
    assert_eq!(state(&published).await, "awaiting_adjudication");
    assert_eq!(
        result(&published).await,
        (ResultStatus::PendingExternalScoring, 1, None)
    );
    let (_, settled, adjudications) = recorded(&published).await;
    assert_eq!((settled, adjudications), (0, 1));
}

/// platform/marking#Mean of an integer outcome
#[tokio::test]
async fn a_mean_that_is_no_whole_number_of_an_integer_outcome_awaits_adjudication() {
    let (published, [first, second]) = essay_of_two_markers(POINTS, 1.0, "mean").await;
    take_and_mark(&published, &first, &json!(3)).await;

    take_and_mark(&published, &second, &json!(4)).await;

    assert_eq!(state(&published).await, "awaiting_adjudication");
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
        .with_session(
            Method::POST,
            &format!("/v1/responses/{response}/marks"),
            &first,
        )
        .json(&json!({ "values": { "SCORE": 2 }, "comment": "Names rust alone." }))
        .send_checked()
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
    assert_eq!(
        taken["marks"],
        json!([
            { "values": { "SCORE": 2.0 }, "comment": "Names rust alone." },
            { "values": { "SCORE": 5.0 } },
        ])
    );
    let again = published
        .instance
        .with_session(Method::GET, &format!("/v1/responses/{response}"), &third)
        .send_checked()
        .await;
    assert_eq!(again.json::<Value>()["marks"], taken["marks"]);
    let decided = published
        .mark(&third, &response, &json!({ "SCORE": 4 }))
        .await;

    assert_eq!(decided.json::<Value>()["settled"], true);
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
    let result = read(&published.instance, &administrator, &path).await;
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

/// The second mark's scores reached the kernel and its commit failed: until
/// it is recorded, no other marker is given the response, and no mark that
/// gives other scores is taken.
#[tokio::test]
async fn a_settlement_whose_commit_was_lost_is_recorded_by_the_queue() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    take_and_mark(&published, &first, &json!(3)).await;
    let third = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let database = &published.instance.database;
    let taken: Value = published.take(&second).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    database.fail_commits_writing("audit_records").await;

    let failed = published
        .mark(&second, response, &json!({ "SCORE": 4 }))
        .await;

    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(state(&published).await, "awaiting_second");
    assert_eq!(marks_held(&published).await, (1, 1));
    let beyond = published
        .mark(&second, response, &json!({ "SCORE": 1 }))
        .await;
    assert_eq!(beyond.status(), StatusCode::CONFLICT);
    assert_eq!(beyond.json::<Value>()["code"], "response_scored");
    // A reservation lapses after 30 minutes, which no test may wait for.
    sqlx::query("UPDATE responses SET reserved_at = reserved_at - interval '31 minutes'")
        .execute(&database.pool)
        .await
        .expect("the reservation lapses");
    let withheld = published.take(&third).await;
    assert_eq!(withheld.json::<Value>()["code"], "no_response_to_mark");

    settle(&published, 0).await;
    assert_eq!(
        marks_held(&published).await,
        (1, 1),
        "its request may be at work"
    );
    settle(&published, 3).await;

    assert_eq!(state(&published).await, "settled");
    assert_eq!(marks_held(&published).await, (2, 0));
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

/// The second marker sends two marks at once. The kernel takes the scores of
/// the one that settles the response, whose commit is lost, after the other,
/// beyond the tolerance, found no mark pending: the response does not await
/// an adjudicator, whose scores the kernel would refuse.
#[tokio::test]
async fn a_mark_beyond_the_tolerance_waits_for_one_the_kernel_took_meanwhile() {
    let proxy = RecordingProxy::start().await;
    let marking = json!({ "markers": 2, "tolerance": 1, "resolution": "higher" });
    let content = (&essay_package()[..], 1);
    let published = essays_written_through(proxy.url().as_str(), content, &marking).await;
    let mut markers = Vec::new();
    for email_address in ["ani@example.org", "budi@example.org"] {
        let marker = published.staff_session(email_address, &[Role::Marker]);
        markers.push(marker.await);
    }
    take_and_mark(&published, &markers[0], &json!(3)).await;
    let taken: Value = published.take(&markers[1]).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let database = &published.instance.database;
    let held = proxy.hold("/result");

    let one = json!({ "SCORE": 1 });
    let (beyond, ()) = tokio::join!(published.mark(&markers[1], response, &one), async {
        held.arrived().await;
        database.fail_commits_writing("audit_records").await;
        let settling = published
            .mark(&markers[1], response, &json!({ "SCORE": 4 }))
            .await;
        assert_eq!(settling.status(), StatusCode::INTERNAL_SERVER_ERROR);
        database.allow_commits_writing("audit_records").await;
        held.release();
    });

    assert_eq!(beyond.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(beyond.json::<Value>()["code"], "kernel_unavailable");
    settle(&published, 3).await;
    assert_eq!(state(&published).await, "settled");
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(4.0))
    );
}

/// A mark whose scores never reached the kernel changed nothing, so it is
/// dropped, and the response awaits its second mark.
#[tokio::test]
async fn a_pending_mark_whose_scores_the_kernel_did_not_take_is_dropped() {
    let (published, [first, second]) = essay_of_two_markers(SCORE, 1.0, "higher").await;
    take_and_mark(&published, &first, &json!(3)).await;
    // A request lost on its way to the kernel, which no request can stage.
    sqlx::query(
        "INSERT INTO marks (organization_id, mark_id, response_id, marker, marker_id,
                            outcome_values, pending, recorded_at)
         SELECT organization_id, gen_random_uuid(), response_id, marker, gen_random_uuid(),
                outcome_values, true, $1
         FROM marks",
    )
    .bind(OffsetDateTime::now_utc())
    .execute(&published.instance.database.pool)
    .await
    .expect("a mark whose request was lost");
    assert_eq!(published.take(&second).await.status(), StatusCode::CONFLICT);

    settle(&published, 3).await;

    assert_eq!(marks_held(&published).await, (1, 0));
    assert_eq!(state(&published).await, "awaiting_second");
    let marked = take_and_mark(&published, &second, &json!(3)).await;
    assert_eq!(marked.json::<Value>()["settled"], true);
}

/// Without an idempotency key, too, a mark sent again after its answer was
/// lost is answered as it was recorded.
#[tokio::test]
async fn a_mark_sent_again_is_answered_as_recorded_and_another_value_refused() {
    let (published, [first, _]) = essay_of_two_markers(SCORE, 0.0, "higher").await;
    let taken: Value = published.take(&first).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let values = json!({ "SCORE": 4 });
    let recorded: Value = published.mark(&first, response, &values).await.json();

    let again = published.mark(&first, response, &values).await;
    let otherwise = published
        .mark(&first, response, &json!({ "SCORE": 3 }))
        .await;

    assert_eq!(again.status(), StatusCode::CREATED);
    assert_eq!(again.json::<Value>(), recorded);
    assert_eq!(otherwise.status(), StatusCode::CONFLICT);
    assert_eq!(otherwise.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(marks_held(&published).await, (1, 0));
}
