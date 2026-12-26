//! Practice examinations, whose results who may not release others releases
//! at completion: what they may give one, and what they may not.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::instance::{Answer, wait_for_locks};
use crate::release_at_completion::{answer, chosen, read_results, reviewed_item};
use crate::support::{
    Published, end, examination_members, examination_with_entries, open_window,
    planets_with_solutions, taken_attempt,
};

/// The members of a practice examination open now.
pub(crate) fn practice() -> Value {
    let mut members = open_window();
    members["admitted_by"] = json!("automatic");
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score_and_responses");
    members
}

/// The practice examination of the planets with one entry, published by an
/// author and invigilator.
async fn published() -> Published {
    let files = provatia_service_testing::content::files();
    Published::of_members((&files, 1), &practice()).await
}

/// Another of the test of `published`, a draft with `members`.
async fn draft(published: &Published, members: &Value) -> String {
    let files = provatia_service_testing::content::files();
    let content = (files.as_slice(), 1);
    examination_with_entries(&published.instance, &published.session, content, members).await
}

/// That `answer` refuses for want of `results:release`.
fn assert_needs_release(answer: &Answer) {
    let problem: Value = answer.json();
    assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{problem}");
    assert_eq!(problem["code"], "missing_scope");
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("results:release")),
        "{problem}"
    );
}

/// platform/examinations#Practice examination of an invigilator
#[tokio::test]
async fn an_invigilator_publishes_a_practice_examination_whose_result_is_read_at_once() {
    let published = published().await;
    let entry_token = published.enter(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;

    end(&token, &attempt).await;

    let results = read_results(&published, &entry_token).await;
    assert_eq!(results["results"][0]["status"], "final", "{results}");
}

/// The members of a practice examination open now that shows its solutions
/// as each attempt ends.
fn with_solutions() -> Value {
    let mut members = practice();
    members["candidates_read"] = json!("score_responses_and_solutions");
    members["solutions_shown"] = json!("at_completion");
    members
}

/// The session of a staff member of the organisation of `published` who
/// holds the invigilator role alone.
async fn invigilator(published: &Published) -> String {
    let organization = published.organization().await;
    published
        .instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await
}

/// That `change` of `examination` by the staff member of `session` is
/// refused for want of `results:release`, and changes nothing.
async fn assert_change_refused(
    published: &Published,
    session: &str,
    (examination, change): (&str, &Value),
) {
    let path = format!("/v1/examinations/{examination}");
    let before = published.instance.tag_of(&path, session).await;
    let refused = published.instance.patch(&path, session, change).await;
    assert_needs_release(&refused);
    let after = published.instance.tag_of(&path, session).await;
    assert_eq!(after, before, "{change}");
}

/// The answer to the creation, by the staff member of `session`, of an
/// examination of the test of `published` with `members`.
async fn created(published: &Published, session: &str, members: &Value) -> Answer {
    let offered = published.read().await;
    let test = json!({ "id": offered["test"], "version": offered["test_version"] });
    published
        .instance
        .post(
            "/v1/examinations",
            session,
            &examination_members(&test, members),
        )
        .await
}

/// platform/examinations#Practice examination given admission by an invigilator
/// platform/examinations#Practice examination given solutions
#[tokio::test]
async fn an_invigilator_gives_a_practice_examination_neither_admission_nor_solutions() {
    let published = published().await;
    let draft = draft(&published, &practice()).await;
    let session = invigilator(&published).await;
    let solutions = json!({ "candidates_read": "score_responses_and_solutions" });
    for (examination, change) in [
        (&draft, json!({ "admitted_by": "invigilator" })),
        (&draft, solutions.clone()),
        (&published.examination, solutions),
    ] {
        assert_change_refused(&published, &session, (examination, &change)).await;
    }

    let mut admitted = practice();
    admitted["admitted_by"] = json!("invigilator");
    let mut at_close = with_solutions();
    at_close["solutions_shown"] = json!("at_close");
    for members in [admitted, at_close, with_solutions()] {
        assert_needs_release(&created(&published, &session, &members).await);
    }
    let answer = created(&published, &session, &practice()).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
}

/// platform/examinations#Practice examination with solutions of an author
#[tokio::test]
async fn an_author_s_practice_examination_shows_its_solutions_as_each_attempt_ends() {
    let files = planets_with_solutions();
    let published = Published::of_members((&files, 1), &with_solutions()).await;
    let entry_token = published.enter(published.entry()).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    answer(&token, &attempt, "I1", "ChoiceA").await;

    end(&token, &attempt).await;

    read_results(&published, &entry_token).await;
    assert_eq!(
        reviewed_item(&published, &entry_token, &attempt).await,
        (chosen("ChoiceA"), Some(chosen("ChoiceB")))
    );
}

/// platform/examinations#Practice examination with solutions given admission by an invigilator
/// platform/examinations#Another test in a practice examination with solutions
#[tokio::test]
async fn a_practice_examination_with_solutions_takes_no_admission_by_an_invigilator_nor_a_test_of_one()
 {
    let published = published().await;
    let draft = draft(&published, &with_solutions()).await;
    let author = &published.session;
    let admitted = json!({ "admitted_by": "invigilator" });
    assert_change_refused(&published, author, (&draft, &admitted)).await;

    let invigilator = invigilator(&published).await;
    let another = json!({ "test": "tst_01m9tk00jtesttdy0884jb59f7", "test_version": 1 });
    assert_change_refused(&published, &invigilator, (&draft, &another)).await;
    let solutions = json!({ "solutions_shown": "at_completion" });
    assert_change_refused(&published, &invigilator, (&draft, &solutions)).await;

    let path = format!("/v1/examinations/{draft}");
    let titled = json!({ "title": "Planets, to practise" });
    let answer = published.instance.patch(&path, &invigilator, &titled).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let staff = json!({ "admitted_by": "invigilator", "results_released": "by_staff", "solutions_shown": "at_close" });
    let answer = published.instance.patch(&path, author, &staff).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
}

/// An examination whose results come to be released at completion while its
/// change to admission by an invigilator waits: neither request alone needs
/// the scope, and both together do.
#[tokio::test]
async fn a_change_beside_the_release_at_completion_is_refused_as_one_after_it() {
    let published = published().await;
    let mut members = practice();
    members["results_released"] = json!("by_staff");
    let draft = draft(&published, &members).await;
    let pool = &published.instance.database.pool;
    let mut releasing = pool.begin().await.expect("a transaction");
    sqlx::query("UPDATE examinations SET results_released = 'at_completion' WHERE state = 'draft'")
        .execute(&mut *releasing)
        .await
        .expect("the examination changed");

    let path = format!("/v1/examinations/{draft}");
    let change = json!({ "admitted_by": "invigilator" });
    let (refused, ()) = tokio::join!(
        published
            .instance
            .patch_tagged(&path, &published.session, Some("*"), &change),
        async {
            wait_for_locks(pool, 1).await;
            releasing.commit().await.expect("the change commits");
        }
    );

    assert_needs_release(&refused);
}
