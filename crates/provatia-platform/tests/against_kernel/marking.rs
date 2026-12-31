//! Marking against a kernel: responses taken blind, shown in the kernel's
//! `scorer` view, and settled by one marker's mark, whose values the kernel
//! receives as the scores.

use provatia_kernel_client::{QtiIdentifier, ResultStatus, RevisionReason, RoleView};
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Answer, SendChecked};
use crate::support::{
    Published, attempts, essay_package, essays_written, import_package, marked_by_one, the_attempt,
};
use crate::two_markers::{marks_held, result};

/// platform/marking#Essay with a rubric
#[tokio::test]
async fn a_taken_essay_shows_its_rubric_its_text_and_its_range() {
    let (published, marker) = marked_by_one(1).await;

    let taken = published.take(&marker).await;

    assert_eq!(taken.status(), StatusCode::CREATED);
    let taken: Value = taken.json();
    assert!(
        taken["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("rsp_"))
    );
    assert_eq!(taken["examination_title"], "Planets, January");
    assert!(
        taken["markup"]
            .as_str()
            .is_some_and(|markup| markup.contains("Give 5 for rust, or iron oxide")),
        "{taken}"
    );
    assert_eq!(
        taken["responses"]["RESPONSE"],
        json!({ "base": { "string": "Iron oxide in its dust" } })
    );
    assert_eq!(taken["number"], 3);
    assert_eq!(taken["title"], "Red planet, essay");
    assert_eq!(
        taken["outcomes"],
        json!([{ "identifier": "SCORE", "base_type": "float", "minimum": 0.0, "maximum": 5.0 }])
    );
}

/// platform/marking#Two markers at once
#[tokio::test]
async fn two_markers_who_take_at_once_receive_two_responses() {
    let (published, first) = marked_by_one(2).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;

    let (one, other) = tokio::join!(published.take(&first), published.take(&second));

    for taken in [&one, &other] {
        assert_eq!(taken.status(), StatusCode::CREATED, "{}", taken.text());
    }
    assert_ne!(one.json::<Value>()["id"], other.json::<Value>()["id"]);
}

/// platform/marking#Last essay marked
#[tokio::test]
async fn one_markers_mark_settles_the_response_and_scores_the_result() {
    let (published, marker) = marked_by_one(1).await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");

    let recorded = published
        .mark(&marker, response, &json!({ "SCORE": 4 }))
        .await;

    assert_eq!(recorded.status(), StatusCode::CREATED);
    let attempt = the_attempt(&published).await;
    let result = published
        .kernel
        .get_result(&attempt)
        .await
        .expect("the result");
    assert_eq!(result.status, ResultStatus::Final);
    let essay = published
        .kernel
        .get_result_item(&attempt, "ESSAY", RoleView::Scorer)
        .await
        .expect("the essay");
    assert_eq!(
        essay.outcomes[&QtiIdentifier::from("SCORE".to_owned())].number(),
        Some(4.0)
    );
}

/// The essay package whose essay is scored for each outcome of `further`, from
/// 0 to 5, beside `SCORE`, and says that it is "On" that outcome.
pub(crate) fn essay_scored_for(further: &[String]) -> Vec<(String, Vec<u8>)> {
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let declarations: Vec<String> = further
        .iter()
        .map(|outcome| {
            format!(
                r#"<qti-outcome-declaration identifier="{outcome}" interpretation="On {outcome}"
                    cardinality="single"
                    base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>"#
            )
        })
        .collect();
    let declarations = declarations.concat();
    essay_package()
        .into_iter()
        .map(|(path, bytes)| {
            if path != "items/essay.xml" {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            assert!(item.contains(score), "the essay declares SCORE");
            let item = item.replace(score, &format!("{declarations}{score}"));
            (path, item.into_bytes())
        })
        .collect()
}

/// platform/marking#Essay marked on two outcomes
#[tokio::test]
async fn a_mark_of_two_outcomes_scores_the_result_in_one_revision() {
    let files = essay_scored_for(&["STYLE".to_owned()]);
    let published = essays_written(1, &files, &json!({ "markers": 1 })).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let outcomes = taken["outcomes"].as_array().expect("the outcomes to mark");
    let labels: Vec<_> = (outcomes.iter())
        .map(|outcome| (outcome["identifier"].as_str(), outcome["label"].as_str()))
        .collect();
    assert!(
        labels.contains(&(Some("STYLE"), Some("On STYLE"))),
        "{taken}"
    );
    assert!(labels.contains(&(Some("SCORE"), None)), "{taken}");

    let recorded = published
        .mark(&marker, response, &json!({ "SCORE": 4, "STYLE": 2 }))
        .await;

    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
    let attempt = the_attempt(&published).await;
    let result = published
        .kernel
        .get_result(&attempt)
        .await
        .expect("the result");
    assert_eq!(
        (result.status, result.revision, result.reason),
        (ResultStatus::Final, 2, RevisionReason::ExternalScore)
    );
    let essay = published
        .kernel
        .get_result_item(&attempt, "ESSAY", RoleView::Scorer)
        .await
        .expect("the essay");
    let held = ["SCORE", "STYLE"]
        .map(|outcome| essay.outcomes[&QtiIdentifier::from(outcome.to_owned())].number());
    assert_eq!(held, [Some(4.0), Some(2.0)]);
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/attempts/{attempt}/result");
    let read = published.instance.read(&path, &administrator).await;
    let items = read["items"].as_array().expect("the items");
    let essay = items.iter().find(|item| item["key"] == "ESSAY");
    assert_eq!(
        essay.expect("the essay")["marked_labels"],
        json!({ "STYLE": "On STYLE" })
    );
}

/// platform/api-conventions#Comment of two lines
#[tokio::test]
async fn a_comment_of_two_lines_is_recorded_as_given() {
    let (published, marker) = marked_by_one(1).await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let comment = "Names the oxide.\r\n\tNot how it formed.";

    let recorded = published
        .instance
        .post(
            &format!("/v1/responses/{response}/marks"),
            &marker,
            &json!({ "values": { "SCORE": 3 }, "comment": comment }),
        )
        .await;

    assert_eq!(recorded.status(), StatusCode::CREATED);
    let held: Option<String> = sqlx::query_scalar("SELECT comment FROM marks")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the mark");
    assert_eq!(held.as_deref(), Some(comment));
}

/// A mark whose commit fails is none: its marker may give another, whose
/// score the kernel takes.
#[tokio::test]
async fn a_mark_whose_commit_fails_leaves_nothing_and_another_is_given() {
    let (published, marker) = marked_by_one(1).await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let database = &published.instance.database;

    database.fail_commits_writing("audit_records").await;
    let failed = published
        .mark(&marker, response, &json!({ "SCORE": 4 }))
        .await;
    database.allow_commits_writing("audit_records").await;
    let before = result(&published).await;
    let given = published
        .mark(&marker, response, &json!({ "SCORE": 3 }))
        .await;

    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(before, (ResultStatus::PendingExternalScoring, 1, None));
    assert_eq!(given.status(), StatusCode::CREATED, "{}", given.text());
    assert_eq!(
        result(&published).await,
        (ResultStatus::Final, 2, Some(3.0))
    );
    assert_eq!(marks_held(&published).await, (1, 0));
}

/// The answer to `marker` reading `response` by its identifier.
async fn read_again(published: &Published, marker: &str, response: &str) -> Answer {
    published
        .instance
        .get(&format!("/v1/responses/{response}"), marker)
        .await
}

/// Passes `minutes` minutes on the clock of the reservations, which no test
/// may wait for.
async fn pass_minutes(published: &Published, minutes: i32) {
    sqlx::query("UPDATE responses SET reserved_at = reserved_at - make_interval(mins => $1)")
        .bind(minutes)
        .execute(&published.instance.database.pool)
        .await
        .expect("the time passes");
}

/// platform/marking#Reservation lapsed
/// platform/marking#Mark after the reservation passed to another marker
#[tokio::test]
async fn a_lapsed_reservation_passes_to_the_next_marker_who_takes_the_response() {
    let (published, first) = marked_by_one(1).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&first).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    pass_minutes(&published, 29).await;
    let early = published.take(&second).await;
    pass_minutes(&published, 2).await;

    let late = published.take(&second).await;

    assert_eq!(early.status(), StatusCode::CONFLICT);
    assert_eq!(late.status(), StatusCode::CREATED);
    assert_eq!(late.json::<Value>()["id"], response);
    let refused = published
        .mark(&first, response, &json!({ "SCORE": 4 }))
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "response_not_reserved");
}

/// platform/marking#Page reloaded while marking
/// platform/marking#Response of another marker
#[tokio::test]
async fn a_taken_response_is_read_again_by_its_marker_alone_and_stays_reserved_as_it_was() {
    let (published, first) = marked_by_one(1).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&first).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let reservation_ends_at = |answer: &Value| {
        OffsetDateTime::parse(
            answer["reservation_ends_at"].as_str().expect("a time"),
            &Rfc3339,
        )
        .expect("an RFC 3339 time")
    };
    pass_minutes(&published, 10).await;

    let again = read_again(&published, &first, response).await;
    let elsewhere = read_again(&published, &second, response).await;

    assert_eq!(again.status(), StatusCode::OK);
    let again: Value = again.json();
    for member in ["id", "responses", "outcomes", "stimuli"] {
        assert_eq!(again[member], taken[member], "{member}");
    }
    assert_eq!(
        reservation_ends_at(&taken) - reservation_ends_at(&again),
        time::Duration::minutes(10)
    );
    assert_eq!(elsewhere.status(), StatusCode::NOT_FOUND);
}

/// platform/marking#Marker knows the candidate's handwriting
#[tokio::test]
async fn a_returned_response_awaits_a_mark_again_and_another_marker_takes_it() {
    let (published, first) = marked_by_one(1).await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take(&first).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let path = format!("/v1/responses/{response}/reservation");
    let give_back = async |marker: &str| published.instance.delete(&path, marker).await;

    let not_theirs = give_back(&second).await;
    let returned = give_back(&first).await;
    let again = give_back(&first).await;

    assert_eq!(not_theirs.json::<Value>()["code"], "response_not_reserved");
    assert_eq!(returned.status(), StatusCode::NO_CONTENT);
    assert_eq!(again.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_again(&published, &first, response).await.status(),
        StatusCode::NOT_FOUND
    );
    let other: Value = published.take(&second).await.json();
    assert_eq!(other["id"], response);
    let returns: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'response.return'")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(returns, 1, "a refused return leaves no record");
}

/// The loop of `docs/platform-api/marking.md` ends.
///
/// platform/marking#Program that cannot tell
#[tokio::test]
async fn a_program_is_given_what_it_returned_only_once_it_has_been_given_the_rest() {
    let (published, marker) = marked_by_one(3).await;
    let program = published
        .staff_session("citra@example.org", &[Role::Marker])
        .await;
    let mut given = Vec::new();
    loop {
        let taken: Value = published.take(&program).await.json();
        let response = taken["id"].as_str().expect("an identifier").to_owned();
        let is_done = given.contains(&response);
        given.push(response.clone());
        // It can tell of the second alone.
        if given.len() == 2 {
            let recorded = published
                .mark(&program, &response, &json!({ "SCORE": 4 }))
                .await;
            assert_eq!(recorded.status(), StatusCode::CREATED);
        } else {
            let path = format!("/v1/responses/{response}/reservation");
            let returned = published.instance.delete(&path, &program).await;
            assert_eq!(returned.status(), StatusCode::NO_CONTENT);
        }
        if is_done {
            break;
        }
    }

    assert_eq!(given.len(), 4, "{given:?}");
    let mut left = Vec::new();
    for _ in 0..2 {
        let taken: Value = published.take(&marker).await.json();
        let response = taken["id"].as_str().expect("an identifier").to_owned();
        published
            .mark(&marker, &response, &json!({ "SCORE": 3 }))
            .await;
        left.push(response);
    }
    left.sort();
    let mut returned = [given[0].clone(), given[2].clone()];
    returned.sort();
    assert_eq!(left, returned);
}

/// platform/access#Two roles
#[tokio::test]
async fn an_author_and_marker_imports_a_package_and_takes_a_response() {
    let (published, _) = marked_by_one(1).await;
    let session = published
        .staff_session("dewi@example.org", &[Role::Author, Role::Marker])
        .await;

    let imported = import_package(&published.instance, &session, &essay_package()).await;
    let taken = published.take(&session).await;

    assert_eq!(imported.status(), StatusCode::CREATED);
    assert_eq!(taken.status(), StatusCode::CREATED);
}

/// platform/marking#Outcomes that their item leaves to a program
#[tokio::test]
async fn what_a_program_leaves_unmarked_a_person_marks_on_the_same_outcomes() {
    let mut files = essay_scored_for(&["STYLE".to_owned()]);
    let essay = files.iter_mut().find(|(path, _)| path == "items/essay.xml");
    let (_, essay) = essay.expect("the essay");
    let item = String::from_utf8(essay.clone()).expect("the item is UTF-8");
    let (person, machine) = (r#"scored="human""#, r#"scored="externalMachine""#);
    assert_eq!(item.matches(person).count(), 2, "{item}");
    *essay = item.replace(person, machine).into_bytes();
    let published = essays_written(2, &files, &json!({ "markers": 1 })).await;
    let administrator = published
        .staff_session("citra@example.org", &[Role::Administrator])
        .await;
    let issued = published
        .instance
        .platform_credential(&administrator, &["marks:write"])
        .await;
    let program = async |path: &str, body: Value| {
        published
            .instance
            .request(Method::POST, path)
            .bearer_auth(issued["secret"].as_str().expect("a secret"))
            .json(&body)
            .send_checked()
            .await
    };
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let next = format!(
        "/v1/examinations/{}/items/ESSAY/next-response",
        published.examination
    );

    let first: Value = program(&next, json!({})).await.json();
    let marks = format!("/v1/responses/{}/marks", first["id"].as_str().expect("one"));
    let by_program = program(&marks, json!({ "values": { "SCORE": 4, "STYLE": 1 } })).await;
    let second: Value = program(&next, json!({})).await.json();
    pass_minutes(&published, 31).await;
    let taken: Value = published.take(&marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let by_person = published
        .mark(&marker, response, &json!({ "SCORE": 2, "STYLE": 5 }))
        .await;

    assert_eq!(taken["id"], second["id"]);
    for recorded in [by_program, by_person] {
        assert_eq!(recorded.status(), StatusCode::CREATED);
    }
    let mut scores = Vec::new();
    for attempt in attempts(&published).await {
        let essay = published
            .kernel
            .get_result_item(&attempt, "ESSAY", RoleView::Scorer)
            .await
            .expect("the essay");
        let score =
            |outcome: &str| essay.outcomes[&QtiIdentifier::from(outcome.to_owned())].number();
        scores.push(["SCORE", "STYLE"].map(score));
    }
    scores.sort_by(|one, other| one.partial_cmp(other).expect("numbers"));
    assert_eq!(scores, [[Some(2.0), Some(5.0)], [Some(4.0), Some(1.0)]]);
}
