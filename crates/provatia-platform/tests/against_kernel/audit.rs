//! The audit records of an examination's life hold identifiers alone: no
//! candidate's name or reference, no access code, no mark, and no content.
//! They say who was answered with which version of a question, and when each
//! change was asked for.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::{content, examinations};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::instance::{Answer, Instance};
use crate::interventions::lose_what;
use crate::questions::{created, red_planet, test_of};
use crate::rescoring::{Rescored, rescore_with};
use crate::support::{
    MISCONDUCT, PreviewAttempt, Published, Unserved, attempts, essay_package, from_now,
    marked_by_one, open_window, run_queue, signed_in, taken_attempt, timed_package, with_document,
    within,
};

/// Who was answered with a question or a passage, by their email address,
/// and with which version, in the order recorded.
async fn readings(instance: &Instance) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT staff_members.email_address, audit_records.resource
         FROM audit_records JOIN staff_members ON staff_member_id = actor_id
         WHERE action = 'content.read' ORDER BY audit_record_id",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/audit#Candidate record created
#[tokio::test]
async fn the_records_of_an_examination_hold_no_name_reference_code_mark_or_content() {
    let (published, marker) = marked_by_one(1).await;
    let budi = published
        .instance
        .post(
            "/v1/candidate-records",
            &published.session,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    published
        .instance
        .get(
            &format!("/v1/examinations/{}/access-codes", published.examination),
            &published.session,
        )
        .await
        .json_with(StatusCode::OK);
    let taken: Value = published.take(&marker).await.json();
    let recorded = published
        .instance
        .post(
            &format!(
                "/v1/responses/{}/marks",
                taken["id"].as_str().expect("a response")
            ),
            &marker,
            &json!({ "values": { "SCORE": 4 }, "comment": "Names the oxide and its source" }),
        )
        .await;
    assert_eq!(recorded.status(), StatusCode::CREATED);

    let rows: Vec<String> =
        sqlx::query_scalar("SELECT row_to_json(audit_records)::text FROM audit_records")
            .fetch_all(&published.instance.database.pool)
            .await
            .expect("the audit trail");

    let budi_id = budi["id"].as_str().expect("an identifier");
    assert!(
        rows.iter().any(|row| row.contains(budi_id)),
        "the record of the creation names the candidate record: {rows:?}"
    );
    let mut forbidden = vec![
        "Budi Santoso".to_owned(),
        "2027-0042".to_owned(),
        "Candidate 1".to_owned(),
        "2027-0001".to_owned(),
        "Names the oxide and its source".to_owned(),
        "SCORE".to_owned(),
        "Why is Mars red?".to_owned(),
        "Iron oxide in its dust".to_owned(),
        "qti-".to_owned(),
    ];
    forbidden.extend(published.codes.iter().map(|(_, code)| code.clone()));
    for row in &rows {
        for text in &forbidden {
            assert!(!row.contains(text.as_str()), "a record holds {text}: {row}");
        }
    }
}

/// platform/audit#Question read in a result
#[tokio::test]
async fn a_question_read_in_a_result_is_recorded_in_the_version_the_candidate_was_given() {
    let rescored = Rescored::new().await;
    let instance = &rescored.published.instance;
    let corrected = rescored
        .version_with("ChoiceB</qti-value>", "ChoiceA</qti-value>")
        .await;
    let accepted = rescored.rescore(&corrected, "red-planet").await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let path = format!(
        "/v1/attempts/{}/result",
        attempts(&rescored.published).await[0]
    );
    within(Duration::from_secs(30), async || {
        let result = instance.read(&path, &rescored.administrator).await;
        result["revisions"].as_array().map_or(0, Vec::len) == 2
    })
    .await;
    let of_the_answers = readings(instance).await.len();

    let question = format!("{path}/items/I1");
    instance.read(&question, &rescored.administrator).await;

    let given = format!("{}/versions/{}", corrected.0, corrected.1 - 1);
    assert_eq!(
        readings(instance).await[of_the_answers..],
        [("ani@example.org".to_owned(), given)]
    );
}

/// platform/audit#Responses taken to mark
#[tokio::test]
async fn a_marker_of_three_responses_to_a_question_has_read_it_once() {
    let (published, marker) = marked_by_one(3).await;

    let mut taken = json!(null);
    for _ in 0..3 {
        let answer = published.take(&marker).await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        taken = answer.json();
    }
    let path = format!("/v1/responses/{}", taken["id"].as_str().expect("one"));
    published.instance.read(&path, &marker).await;

    let essay: String = sqlx::query_scalar(
        "SELECT DISTINCT resource FROM audit_records WHERE action = 'content.read'",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the question read");
    assert!(essay.starts_with("itm_") && essay.ends_with("/versions/1"));
    assert_eq!(
        readings(&published.instance).await,
        [("ani@example.org".to_owned(), essay)]
    );
}

/// platform/audit#Guide of another version read
/// platform/marking#Guide corrected before a response is taken
#[tokio::test]
async fn a_marker_reads_the_guide_of_the_version_that_scores_and_has_read_both() {
    let (published, marker) = marked_by_one(1).await;
    let administrator = published
        .staff_session("budi@example.org", &[Role::Administrator])
        .await;
    let corrected = with_document(&essay_package(), "items/essay.xml", |essay| {
        essay
            .replace("Why is Mars red?", "What makes Mars red?")
            .replace("Give 5 for rust", "Give 5 for dust")
    });
    rescore_with(&published, &administrator, &corrected, "examination-essay").await;

    let taken = published.take(&marker).await;

    assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    let taken: Value = taken.json();
    let markup = taken["markup"].as_str().expect("the markup");
    let words = ["Why is", "What makes", "for rust", "for dust"];
    assert_eq!(
        words.map(|words| markup.contains(words)),
        [true, false, false, true],
        "{markup}"
    );
    let read = readings(&published.instance).await;
    let versions: Vec<_> = read
        .iter()
        .map(|(reader, version)| (reader.as_str(), version.rsplit('/').next()))
        .collect();
    assert_eq!(
        versions,
        [
            ("ani@example.org", Some("1")),
            ("ani@example.org", Some("2"))
        ]
    );
}

/// platform/audit#Preview started
#[tokio::test]
async fn a_preview_of_a_stored_version_is_recorded_and_one_of_a_question_in_hand_is_not() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let question = created(&instance, &session, &red_planet()).await;
    let test = test_of(&instance, &session, &question["id"]).await;

    PreviewAttempt::start(&instance, &session, &test, 1).await;
    PreviewAttempt::of(&instance, &session, &json!({ "question": red_planet() })).await;

    let previewed = format!("{}/versions/1", test["id"].as_str().expect("a test"));
    assert_eq!(
        readings(&instance).await,
        [("rina@example.org".to_owned(), previewed)]
    );
}

/// The time of the database's clock, as an audit record holds it.
async fn now(pool: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT date_trunc('milliseconds', clock_timestamp())")
        .fetch_one(pool)
        .await
        .expect("the time")
}

/// Settles what was asked of the kernel for `published` with its answer lost,
/// as the queue does once it was asked for 5 minutes ago, which no test may
/// wait for: each is made one asked for that much earlier.
async fn settle_earlier(published: &Published) {
    for asked in [
        "UPDATE interventions SET asked_at = asked_at - interval '5 minutes'
         WHERE recorded_at IS NULL",
        "UPDATE kernel_requests SET asked_at = asked_at - interval '5 minutes',
                                    due_at = due_at - interval '5 minutes'",
        "UPDATE content_deletions SET asked_at = asked_at - interval '5 minutes'",
    ] {
        sqlx::query(asked)
            .execute(&published.instance.database.pool)
            .await
            .expect("what was asked for earlier");
    }
    run_queue(published).await;
    let tenant = published.tenant().await;
    let deleted = examinations::deletion::delete_due(&tenant).await;
    deleted.expect("the deletions of examinations are settled");
    let deleted = content::deletion::settle_each(&tenant).await;
    deleted.expect("the deletions of content are settled");
}

/// The answer to asking for `action` with the session of `published`, at
/// `path` with `body`, if it takes one.
async fn ask(published: &Published, action: &str, path: &str, body: Option<&Value>) -> Answer {
    let (instance, session) = (&published.instance, &published.session);
    match body {
        Some(change) if action == "examination.update" => {
            instance.patch(path, session, change).await
        }
        _ if action.ends_with(".delete") => instance.delete(path, session).await,
        _ => instance.post(path, session, body).await,
    }
}

/// platform/audit#Close whose answer is lost
#[tokio::test]
async fn a_change_whose_answer_from_the_kernel_is_lost_is_recorded_as_of_when_it_was_asked_for() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let files = timed_package(1..=1, 3_000);
    let staff = &[Role::Administrator];
    let published = Published::as_staff(instance, (&files, 1), &open_window(), staff).await;
    let question = created(&published.instance, &published.session, &red_planet()).await;
    let question = question["id"].as_str().expect("an item");
    let question_path = format!("/v1/content/{question}");
    let entry_token = published.started(published.entry()).await;
    taken_attempt(&published, &entry_token).await;
    let examination = format!("/v1/examinations/{}", published.examination);
    let of_attempt = |act: &str| format!("{examination}/entries/{}/{act}", published.entry());
    let delivery = published.delivery.as_str();
    let grant = json!({ "seconds": 600 });
    let reason = json!({ "reason": MISCONDUCT });
    let later = json!({ "ends_at": from_now(time::Duration::hours(5)) });

    // The end of the path at which the kernel is asked for each stands last.
    let acts = [
        (
            "attempt.suspend",
            of_attempt("suspension"),
            None,
            "/suspension",
        ),
        (
            "attempt.resume",
            of_attempt("resumption"),
            None,
            "/resumption",
        ),
        (
            "attempt.grant_time",
            of_attempt("time"),
            Some(&grant),
            "/time",
        ),
        (
            "attempt.terminate",
            of_attempt("termination"),
            Some(&reason),
            "/termination",
        ),
        (
            "examination.update",
            examination.clone(),
            Some(&later),
            delivery,
        ),
        (
            "examination.close",
            format!("{examination}/close"),
            None,
            "/close",
        ),
        ("examination.delete", examination.clone(), None, delivery),
        ("content.delete", question_path, None, question),
    ];
    let pool = &published.instance.database.pool;
    for (action, path, body, kernel_path) in acts {
        let answer = proxy.hold_answer(kernel_path);
        let before = now(pool).await;
        lose_what(ask(&published, action, &path, body), &answer).await;
        let after = now(pool).await;

        settle_earlier(&published).await;

        let recorded: Vec<OffsetDateTime> = sqlx::query_scalar(
            "SELECT recorded_at + interval '5 minutes' FROM audit_records WHERE action = $1",
        )
        .bind(action)
        .fetch_all(pool)
        .await
        .expect("the audit trail");
        let [recorded] = recorded[..] else {
            panic!("{action} is recorded once, not as {recorded:?}");
        };
        assert!(
            (before..=after).contains(&recorded),
            "{action}: {recorded}, not {before} to {after}"
        );
    }
}
