//! Cohort scores: their settings checked against the test, their
//! computation after the close, written to the kernel as external scores of
//! test outcomes, and computed again on request.

use std::time::Duration;

use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_platform::access::Role;
use provatia_platform::cohort_scoring;
use provatia_platform::database::{Database, organization_transaction};
use provatia_platform::id::{EntryId, ExaminationId, ResponseToMarkId};
use provatia_platform::kernel::Tenant;
use provatia_service_testing::{Cut, CuttingProxy};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::following::attempt_of_no_entry;
use crate::given_scores::give;
use crate::instance::{PlatformDatabase, SendChecked, kernel_at};
use crate::release_at_completion::answer;
use crate::rescoring::rescore_with;
use crate::score_reports::{all_checked, issued, listed, reports_once};
use crate::support::{
    Published, Unserved, answer_deleted, attempts, end, essay_package, essay_worth, hold_next_page,
    open_window, second_follower, second_stage_package, signed_in, taken_attempt, the_attempt,
    with_test, within, work_done, work_due, write_essay_and_end,
};

/// How soon a computation due ends: the 60 seconds
/// `specs/platform/cohort-scoring` "When cohort scores are computed" allows.
const COMPUTATION_DEADLINE: Duration = Duration::from_secs(60);

/// The correct choice of each item of the planets test, in order.
const CORRECT: [(&str, &str); 3] = [("I1", "ChoiceB"), ("I2", "ChoiceC"), ("I3", "ChoiceA")];

/// The files of the planets package whose test declares the test outcomes
/// `outcomes` and sets `TOTAL` to `PU_STD`.
pub(crate) fn cohort_package(outcomes: &str) -> Vec<(String, Vec<u8>)> {
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(name, bytes)| {
            if name != "test.xml" {
                return (name, bytes);
            }
            let test = String::from_utf8(bytes).expect("the test is UTF-8");
            let score = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="3"/>"#;
            let edited = test
                .replace(score, &format!(r#"{score}
  <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>{outcomes}"#))
                .replace(
                    "</qti-outcome-processing>",
                    r#"<qti-set-outcome-value identifier="TOTAL"><qti-variable identifier="PU_STD"/></qti-set-outcome-value>
  </qti-outcome-processing>"#,
                );
            assert_ne!(edited, test, "the test is edited");
            (name, edited.into_bytes())
        })
        .collect()
}

/// The declaration of `PU_STD`, scored outside the kernel up to 800.
pub(crate) const PU_STD: &str = r#"
  <qti-outcome-declaration identifier="PU_STD" cardinality="single" base-type="float" normal-maximum="800" external-scored="externalMachine"/>"#;

/// [`PU_STD`], which the test declares for candidates.
fn read_by_candidates() -> String {
    PU_STD.replace("cardinality", r#"view="candidate" cardinality"#)
}

/// A standardised cohort score of `SCORE`, written to `PU_STD` on the scale
/// of `mean` and 100.
pub(crate) fn standardised(mean: f64) -> Value {
    standardised_to("PU_STD", mean)
}

/// As [`standardised`], written to the test outcome `target`.
pub(crate) fn standardised_to(target: &str, mean: f64) -> Value {
    json!({
        "method": "standardised",
        "source": "SCORE",
        "mean": mean,
        "standard_deviation": 100.0,
        "target": target,
    })
}

/// A published examination of [`cohort_package`] with `PU_STD`, whose
/// cohort scores are `scores`, with `entries` entries.
async fn published(entries: usize, scores: &Value) -> Published {
    let mut members = open_window();
    members["cohort_scores"] = scores.clone();
    Published::of_members((&cohort_package(PU_STD), entries), &members).await
}

/// Takes the attempt of `entry`, the candidate answering its first
/// `correct` items correctly, and ends it.
pub(crate) async fn take(published: &Published, entry: usize, correct: usize) {
    let (entry, _) = published.codes[entry];
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(published, &entry_token).await;
    for (key, choice) in &CORRECT[..correct] {
        answer(&token, &attempt, key, choice).await;
    }
    end(&token, &attempt).await;
}

/// The examination as `session` reads it, once its last computation of
/// cohort scores has ended, with the queue's work due at once rather than
/// at its next look.
pub(crate) async fn computed(published: &Published, session: &str) -> Value {
    let path = format!("/v1/examinations/{}", published.examination);
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        let examination = published.instance.read(&path, session).await;
        let scoring = &examination["cohort_scoring"];
        scoring["computing"] == false && scoring["last_computation"].is_object()
    })
    .await;
    published.instance.read(&path, session).await
}

/// Each attempt's status, `PU_STD`, and `TOTAL`, in the order of the
/// entries' references, as `session` lists the results.
pub(crate) async fn results(published: &Published, session: &str) -> Vec<(Value, Value, Value)> {
    let listed = published
        .instance
        .read(
            &format!("/v1/examinations/{}/results", published.examination),
            session,
        )
        .await;
    let mut rows: Vec<(String, (Value, Value, Value))> = listed["data"]
        .as_array()
        .expect("the results")
        .iter()
        .map(|entry| {
            let attempt = &entry["attempts"][0];
            let outcome = |identifier: &str| {
                attempt["outcomes"]
                    .as_array()
                    .expect("the outcomes")
                    .iter()
                    .find(|outcome| outcome["identifier"] == identifier)
                    .map_or(Value::Null, |outcome| {
                        outcome["value"]["base"]["float"].clone()
                    })
            };
            let reference = entry["reference"].as_str().expect("a reference").to_owned();
            (
                reference,
                (
                    attempt["status"].clone(),
                    outcome("PU_STD"),
                    outcome("TOTAL"),
                ),
            )
        })
        .collect();
    rows.sort_by(|one, other| one.0.cmp(&other.0));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// Each `(status, PU_STD, TOTAL)` of final results written `values`.
fn written(values: &[f64]) -> Vec<(Value, Value, Value)> {
    values
        .iter()
        .map(|value| (json!("final"), json!(value), json!(value)))
        .collect()
}

// platform/cohort-scoring#Standardised score of a subtest
// platform/results#Awaiting cohort scores
// platform/results-release#Counted while cohort scores are awaited
// platform/results-release#Named entry awaiting a cohort score
// platform/cohort-scoring#Examination closed with every result machine scored
// platform/cohort-scoring#Test outcome from a cohort score
// platform/cohort-scoring#Computed again after a correction of the settings
#[tokio::test]
async fn cohort_scores_are_written_after_the_close_and_computed_again_on_request() {
    let published = published(4, &json!([standardised(500.0)])).await;
    let read_back = published.read().await;
    assert_eq!(read_back["cohort_scores"], json!([standardised(500.0)]));
    for (entry, correct) in [(0, 0), (1, 1), (2, 2), (3, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(4).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let awaiting = (json!("awaiting_cohort_scores"), Value::Null, Value::Null);
    assert_eq!(results(&published, &administrator).await, vec![awaiting; 4]);
    let counted = published
        .instance
        .read(
            &format!("/v1/examinations/{}/release", published.examination),
            &administrator,
        )
        .await;
    assert_eq!(
        (&counted["releasable"], &counted["not_final"]),
        (&json!(0), &json!(4))
    );

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let examination = computed(&published, &administrator).await;
    assert!(
        examination["cohort_scoring"]["last_computation"]["refusal"].is_null(),
        "{examination}"
    );
    assert_eq!(
        results(&published, &administrator).await,
        written(&[365.84, 455.28, 544.72, 634.16])
    );

    let corrected = published
        .instance
        .patch(
            &format!("/v1/examinations/{}", published.examination),
            &administrator,
            &json!({ "cohort_scores": [standardised(50.0)] }),
        )
        .await;
    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    let asked = published
        .instance
        .post(
            &format!("/v1/examinations/{}/cohort-scoring", published.examination),
            &administrator,
            None,
        )
        .await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[-84.16, 5.28, 94.72, 184.16])
    );
    let released = published.release(&administrator, None).await;
    let released: Value = released.json();
    assert_eq!(released["released"].as_array().map(Vec::len), Some(4));
}

/// The close ends the third attempt in the kernel, and the platform hears of
/// it only after its queue has looked for the cohort scores that are due.
/// platform/cohort-scoring#End known after the close
#[tokio::test]
async fn an_attempt_the_close_ended_is_scored_with_the_others_once_its_end_is_known() {
    let proxy = RecordingProxy::start().await;
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let instance = Unserved::new(proxy.url().as_str()).await;
    let published = Published::on(instance, (&cohort_package(PU_STD), 3), &members).await;
    for (entry, correct) in [(0, 0), (1, 1)] {
        take(&published, entry, correct).await;
    }
    published.completed(2).await;
    let (entry, _) = published.codes[2];
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for (key, choice) in &CORRECT {
        answer(&token, &attempt, key, choice).await;
    }
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let of_none = attempt_of_no_entry(&published).await;
    let page = hold_next_page(&proxy).await;
    let ended = published.kernel.terminate_attempt(&of_none, "none").await;
    ended.expect("the attempt ends");
    page.arrived().await;

    assert_eq!(published.close().await.status(), StatusCode::OK);
    work_done(&published.instance, "cohort_scores").await;
    let path = format!("/v1/examinations/{}", published.examination);
    let before = published.instance.read(&path, &administrator).await;
    let early: Value = published.release(&administrator, None).await.json();
    page.release();
    published.completed(3).await;
    computed(&published, &administrator).await;

    assert_eq!(
        before["cohort_scoring"],
        json!({ "computing": false }),
        "{before}"
    );
    assert_eq!(early["released"], json!([]), "{early}");
    assert_eq!(
        results(&published, &administrator).await,
        written(&[393.1, 473.27, 633.63])
    );
}

/// platform/cohort-scoring#Several scores of an attempt
#[tokio::test]
async fn two_cohort_scores_of_an_attempt_make_one_revision_of_its_result() {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0), standardised_to("PK_STD", 50.0)]);
    let outcomes = [PU_STD, &PU_STD.replace("PU_STD", "PK_STD")].concat();
    let published = Published::of_members((&cohort_package(&outcomes), 2), &members).await;
    for (entry, correct) in [(0, 0), (1, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(2).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;

    let mut written = Vec::new();
    for attempt in attempts(&published).await {
        let result = published
            .kernel
            .get_result(&attempt)
            .await
            .expect("the result");
        let [pu, pk] = ["PU_STD", "PK_STD"].map(|outcome| result.test_outcomes[outcome].number());
        written.push((result.revision, pu, pk));
    }
    assert_eq!(
        written,
        [(2, Some(400.0), Some(-50.0)), (2, Some(600.0), Some(150.0))]
    );
}

/// platform/cohort-scoring#Cancelled attempt left out
#[tokio::test]
async fn a_cancelled_attempt_is_left_out_of_the_cohort_scores_and_written_none() {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["candidates_read"] = json!("score");
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&cohort_package(PU_STD), 5), &members).await;
    for (entry, correct) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(5).await;
    let token = published.enter(published.codes[4].0).await;
    let offered: Value = published
        .as_candidate(Method::GET, "/v1/entry/choice", &token)
        .await
        .json();
    let attempt = offered["attempt"].as_str().expect("the attempt");
    let cancelled = published.choose(&token, attempt, "cancelled").await;
    assert_eq!(cancelled.status(), StatusCode::OK, "{}", cancelled.text());
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;

    let mut expected = written(&[365.84, 455.28, 544.72, 634.16]);
    expected.push((json!("cancelled"), Value::Null, Value::Null));
    assert_eq!(results(&published, &administrator).await, expected);
}

/// The corrected key takes a point from whoever answered the first item, so not
/// from the first entry, whose result is cancelled too.
///
/// platform/results-release#Kept after the others are released
/// platform/results-release#Rescoring that leaves a cancelled result alone
#[tokio::test]
async fn a_cancelled_result_kept_after_a_release_gains_its_cohort_score_and_moves_no_other() {
    let files = cohort_package(PU_STD);
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["candidates_read"] = json!("score");
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&files, 5), &members).await;
    for (entry, correct) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(5).await;
    let attempts = attempts(&published).await;
    let choose = async |entry: usize, choice: &str| {
        let (_, token) = published.entered(published.codes[entry].0).await;
        published
            .choose(&token, attempts[entry].as_str(), choice)
            .await
    };
    for entry in [0, 4] {
        choose(entry, "cancelled").await.json_with(StatusCode::OK);
    }
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let become_these = async |expected: &[(Value, Value)]| {
        within(COMPUTATION_DEADLINE, || async {
            work_due(&published.instance, "cohort_scores").await;
            let of_each = results(&published, &administrator).await.into_iter();
            of_each
                .map(|(status, score, _)| (status, score))
                .eq(expected.iter().cloned())
        })
        .await;
    };

    rescore_with(
        &published,
        &administrator,
        &with_corrected_key(files),
        "red-planet",
    )
    .await;
    let cancelled = (json!("cancelled"), Value::Null);
    let mut expected = vec![cancelled.clone()];
    expected.extend([377.53, 500.0, 622.47].map(|score| (json!("final"), json!(score))));
    expected.push(cancelled);
    become_these(&expected).await;

    let refused = choose(0, "kept").await.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "result_chosen");
    choose(4, "kept").await.json_with(StatusCode::OK);

    expected[4] = (json!("final"), json!(622.47));
    become_these(&expected).await;
    let counts = format!("/v1/examinations/{}/release", published.examination);
    let counts = published.instance.read(&counts, &administrator).await;
    assert_eq!(
        (&counts["releasable"], &counts["released"]),
        (&json!(1), &json!(3))
    );
}

/// Withdraws or reinstates, as `action` says, the entry at `position` of
/// `published`, whose examination is closed, with `session`.
async fn act_after_close(published: &Published, session: &str, position: usize, action: &str) {
    let path = format!(
        "/v1/examinations/{}/entries/{}/{action}",
        published.examination, published.codes[position].0
    );
    let made = published
        .instance
        .post(
            &path,
            session,
            &json!({ "reason": "Another person in the recording" }),
        )
        .await;
    assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
}

/// platform/cohort-scoring#Entry withdrawn after the computation
/// platform/cohort-scoring#Reinstated after a computation without it
#[tokio::test]
async fn an_entry_withdrawn_after_the_computation_is_left_out_of_the_next_until_it_is_reinstated() {
    let published = published(3, &json!([standardised(500.0)])).await;
    for (entry, correct) in [(0, 0), (1, 1), (2, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(3).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let over_three = results(&published, &administrator).await;

    act_after_close(&published, &administrator, 2, "withdrawal").await;

    let path = format!("/v1/examinations/{}", published.examination);
    let examination = published.instance.read(&path, &administrator).await;
    assert_eq!(examination["cohort_scoring"]["computing"], false);
    assert_eq!(results(&published, &administrator).await, over_three);
    let asked = published
        .instance
        .post(&format!("{path}/cohort-scoring"), &administrator, None)
        .await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    computed(&published, &administrator).await;
    let mut over_two = written(&[400.0, 600.0]);
    over_two.push(over_three[2].clone());
    assert_eq!(results(&published, &administrator).await, over_two);

    act_after_close(&published, &administrator, 2, "reinstatement").await;

    computed(&published, &administrator).await;
    assert_eq!(results(&published, &administrator).await, over_three);
}

/// platform/cohort-scoring#Reinstated after a computation without it
#[tokio::test]
async fn an_entry_reinstated_after_the_first_computation_is_released_only_with_its_score() {
    let published = published(3, &json!([standardised(500.0)])).await;
    for (entry, correct) in [(0, 0), (1, 3), (2, 3)] {
        take(&published, entry, correct).await;
    }
    published.completed(3).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let late = published.codes[2].0;
    let withdrawn = published.act(&format!("entries/{late}/withdrawal")).await;
    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await[..2],
        written(&[400.0, 600.0])
    );

    act_after_close(&published, &administrator, 2, "reinstatement").await;

    let early = published.release(&administrator, Some(&[late])).await;
    assert_eq!(early.status(), StatusCode::CONFLICT, "{}", early.text());
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[358.58, 570.71, 570.71])
    );
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["released"].as_array().map(Vec::len), Some(3));
}

// platform/cohort-scoring#Target that is not externally scored
// platform/cohort-scoring#Part the test does not hold
// platform/cohort-scoring#Ability over one subject
// platform/cohort-scoring#Two scores of one outcome
// platform/access#Cohort scores stated by an invigilator
#[tokio::test]
async fn cohort_scores_are_checked_against_the_test_and_need_content_read() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let imported =
        crate::support::import_package(&instance, &session, &cohort_package(PU_STD)).await;
    let imported: Value = imported.json();
    let test = &imported["content"][0];
    let create = async |session: &str, scores: Value| {
        let mut members = crate::support::examination_members(test, &open_window());
        members["cohort_scores"] = scores;
        instance.post("/v1/examinations", session, &members).await
    };
    let refused_at = |answer: &crate::instance::Answer| {
        let problem: Value = answer.json();
        (answer.status(), problem["errors"][0]["field"].clone())
    };

    let mut score = standardised(500.0);
    score["target"] = json!("SCORE");
    let refused = create(&session, json!([score])).await;
    assert_eq!(
        refused_at(&refused),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("/cohort_scores/0/target")
        )
    );
    let ability = json!({
        "method": "irt_2pl",
        "discrimination": "IRT_A",
        "difficulty": "IRT_B",
        "mean": 500.0,
        "standard_deviation": 100.0,
        "target": "PU_STD",
    });
    let mut elsewhere = ability.clone();
    elsewhere["items_of"] = json!("physics");
    let refused = create(&session, json!([elsewhere])).await;
    assert_eq!(
        refused_at(&refused),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("/cohort_scores/0/items_of")
        )
    );
    let mut of_part = ability;
    of_part["items_of"] = json!("P1");
    let created = create(&session, json!([of_part])).await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    let created: Value = created.json();
    assert_eq!(created["cohort_scores"], json!([of_part]));
    let refused = create(&session, json!(vec![standardised(500.0); 2])).await;
    assert_eq!(
        refused_at(&refused),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("/cohort_scores/1/target")
        )
    );

    let organization =
        sqlx::query_scalar::<_, uuid::Uuid>("SELECT organization_id FROM organizations")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the organisation");
    let invigilator = instance
        .staff_session(organization.into(), "eka@example.org", &[Role::Invigilator])
        .await;
    let refused = create(&invigilator, json!([standardised(500.0)])).await;
    let problem: Value = refused.json();
    assert_eq!(
        (refused.status(), &problem["code"]),
        (StatusCode::FORBIDDEN, &json!("missing_scope"))
    );
    assert!(
        problem["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("content:read")),
        "{problem}"
    );
}

// platform/cohort-scoring#Test outcome no cohort score targets
// platform/cohort-scoring#Test outcome of several numbers
#[tokio::test]
async fn an_examination_is_published_with_a_score_from_elsewhere_and_not_with_a_list_of_them() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let draft_declaring = async |outcome: &str, cardinality: &str| {
        let outcomes = format!(
            r#"{PU_STD}
  <qti-outcome-declaration identifier="{outcome}" cardinality="{cardinality}" base-type="float" external-scored="externalMachine"/>"#
        );
        let content = (&cohort_package(&outcomes)[..], 1);
        crate::support::examination_with_entries(&instance, &session, content, &members).await
    };
    let needing = draft_declaring("PK_STD", "single").await;
    let published = crate::support::publish(&instance, &session, &needing).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
    let needing = instance
        .read(&format!("/v1/examinations/{needing}"), &session)
        .await;
    let needed = &needing["candidate_needs"]["scores"];
    assert_eq!(
        needed,
        &json!([{ "identifier": "PK_STD", "number_type": "float", "missing": 1 }])
    );

    let examination = draft_declaring("BANDS", "ordered").await;
    let refused = crate::support::publish(&instance, &session, &examination).await;
    let problem: Value = refused.json();
    assert_eq!(
        (refused.status(), &problem["errors"][0]["field"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("/cohort_scores"))
    );
    assert!(
        problem["errors"][0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("BANDS")),
        "{problem}"
    );
    let still = instance
        .get(&format!("/v1/examinations/{examination}"), &session)
        .await
        .json_with(StatusCode::OK);
    assert_eq!(still["state"], "draft");
}

// platform/cohort-scoring#Examination no one took
// platform/cohort-scoring#Refusal read by staff
// platform/cohort-scoring#Cohort scores refused
// platform/cohort-scoring#Nothing to compute
#[tokio::test]
async fn a_refused_computation_is_reported_and_none_is_asked_before_the_close() {
    let published = published(1, &json!([standardised(500.0)])).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let early = published
        .instance
        .post(
            &format!("/v1/examinations/{}/cohort-scoring", published.examination),
            &administrator,
            None,
        )
        .await;
    let problem: Value = early.json();
    assert_eq!(
        (early.status(), &problem["code"]),
        (StatusCode::CONFLICT, &json!("examination_not_closed"))
    );
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let examination = computed(&published, &administrator).await;
    assert_eq!(
        examination["cohort_scoring"]["last_computation"]["refusal"],
        json!({ "code": "no_completed_attempts" })
    );
    assert_eq!(
        examination["cohort_scores_refused"],
        "no_completed_attempts"
    );
    let listed = published
        .instance
        .read("/v1/examinations?awaiting=true", &administrator)
        .await;
    assert_eq!(
        listed["data"][0]["cohort_scores_refused"],
        "no_completed_attempts"
    );
}

// platform/cohort-scoring#Refusal read by staff
#[tokio::test]
async fn a_refused_computation_names_the_attempt_or_the_item_it_is_refused_for() {
    let item = "items/item-1.xml";
    let declared = r#"<qti-outcome-declaration identifier="SCORE""#;
    let mut without_difficulty =
        with_parameters(cohort_package(PU_STD), declared, &[(item, 1.0, 0.0)]);
    for (path, bytes) in &mut without_difficulty {
        if path == item {
            let text = String::from_utf8(bytes.clone()).expect("an item is UTF-8");
            *bytes = text.replace("IRT_B", "UNUSED").into_bytes();
        }
    }
    for (files, score, code, member) in [
        (
            cohort_package(PU_STD),
            standardised(5000.0),
            "score_out_of_range",
            "attempt",
        ),
        (
            without_difficulty,
            ability(),
            "item_parameters_missing",
            "item",
        ),
    ] {
        let mut members = open_window();
        members["cohort_scores"] = json!([score]);
        let published = Published::of_members((&files, 1), &members).await;
        take(&published, 0, 1).await;
        published.completed(1).await;
        let administrator = published
            .staff_session("dewi@example.org", &[Role::Administrator])
            .await;
        assert_eq!(published.close().await.status(), StatusCode::OK);

        let examination = computed(&published, &administrator).await;

        let named = match member {
            "attempt" => json!(the_attempt(&published).await.as_str()),
            _ => json!("I1"),
        };
        assert_eq!(
            examination["cohort_scoring"]["last_computation"]["refusal"],
            json!({ "code": code, member: named })
        );
    }
}

/// The files `essays` of the essay package, whose test declares `PU_STD` for
/// candidates besides its `SCORE`.
pub(crate) fn with_cohort_score(essays: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let score = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="12"/>"#;
    with_test(essays, |test| {
        assert!(test.contains(score), "the test declares SCORE");
        test.replace(score, &format!("{score}{}", read_by_candidates()))
    })
}

/// A published examination of [`with_cohort_score`], with the cohort score
/// `standardised(500.0)` and what `stated` adds, each of whose `entries`
/// candidates has written the essay and ended the attempt, once each response
/// to mark exists.
async fn essays_written(entries: usize, stated: &Value) -> Published {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    for (member, value) in stated.as_object().expect("the members") {
        members[member] = value.clone();
    }
    let files = with_cohort_score(&essay_package());
    let published = Published::by_administrator((&files, entries), &members).await;
    for (entry, _) in &published.codes {
        let token = published.started(*entry).await;
        write_essay_and_end(&published, &token).await;
    }
    let written = i64::try_from(entries).expect("a count");
    within(Duration::from_secs(30), || async {
        published.responses().await == written
    })
    .await;
    published
}

// platform/cohort-scoring#Essays marked after the close
#[tokio::test]
async fn no_cohort_score_is_written_before_the_last_essay_is_marked() {
    let published = essays_written(2, &json!({})).await;
    let administrator = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let path = format!("/v1/examinations/{}", published.examination);
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        let examination = published.instance.read(&path, &administrator).await;
        examination["cohort_scoring"] == json!({ "computing": false })
    })
    .await;
    let unwritten = vec![(json!("awaiting_marking"), Value::Null, Value::Null); 2];
    assert_eq!(results(&published, &administrator).await, unwritten);

    published.mark_essays(2).await;
    let examination = computed(&published, &administrator).await;
    assert!(
        examination["cohort_scoring"]["last_computation"]["refusal"].is_null(),
        "{examination}"
    );
    let statuses: Vec<Value> = results(&published, &administrator)
        .await
        .into_iter()
        .map(|(status, ..)| status)
        .collect();
    assert_eq!(statuses, [json!("final"), json!("final")]);
}

/// Two candidates of a test whose total counts a score from elsewhere, on an
/// instance that reaches the kernel at `kernel_url`, whose cohort score is
/// computed from that total: the first answers one question correctly, the
/// second none.
async fn interviewed_after(kernel_url: &str, stated: &Value) -> Published {
    let first = r#"<qti-outcome-declaration identifier="SKD""#;
    let files = with_test(&second_stage_package(), |test| {
        test.replace(first, &format!("{PU_STD}{first}"))
    });
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["cohort_scores"][0]["source"] = json!("NILAI_AKHIR");
    for (member, value) in stated.as_object().expect("the members") {
        members[member] = value.clone();
    }
    let instance = Unserved::new(kernel_url).await;
    let published =
        Published::as_staff(instance, (&files, 2), &members, &[Role::Administrator]).await;
    take(&published, 0, 1).await;
    take(&published, 1, 0).await;
    published.completed(2).await;
    published
}

/// Gives the entry at `position` of `published` the score `value` from
/// elsewhere.
async fn give_interview(published: &Published, position: usize, value: u16) {
    let entry = published.codes[position].0;
    let entry = format!("/v1/examinations/{}/entries/{entry}", published.examination);
    let (instance, session) = (&published.instance, &published.session);
    let given = give(
        instance,
        session,
        (&entry, "SKD"),
        json!({ "value": value, "reason": "Read from the wrong row" }),
    )
    .await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
}

/// platform/cohort-scoring#Interview of one candidate not given yet
#[tokio::test]
async fn no_cohort_score_is_computed_from_a_total_that_awaits_a_score_from_elsewhere() {
    let kernel = provatia_kernel_testing::kernel_url();
    let published = interviewed_after(kernel.as_str(), &json!({})).await;
    give_interview(&published, 0, 400).await;

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let refused = computed(&published, &published.session).await;
    let without = releasable_and_ranks(&published, &published.session).await;
    give_interview(&published, 1, 400).await;
    computed(&published, &published.session).await;

    assert_eq!(
        refused["cohort_scoring"]["last_computation"]["refusal"],
        json!({ "code": "source_missing", "attempt": attempts(&published).await[1].as_str() }),
        "{refused}"
    );
    assert_eq!(without, json!([0, 2, []]));
    assert_eq!(
        results_by_score(&published, &published.session).await,
        [400.0, 600.0].map(|score| (json!("final"), json!(score)))
    );
}

/// platform/cohort-scoring#Interview of one candidate put right
#[tokio::test]
async fn every_result_awaits_its_cohort_score_from_the_moment_one_is_given_another_score() {
    let proxy = RecordingProxy::start().await;
    let published = interviewed_after(proxy.url().as_str(), &json!({})).await;
    for position in [0, 1] {
        give_interview(&published, position, 400).await;
    }
    let session = &published.session;
    let of_each = async || -> Vec<(Value, Value)> {
        let results = results(&published, session).await.into_iter();
        results.map(|(status, score, _)| (status, score)).collect()
    };
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, session).await;
    let settled = of_each().await;

    let sent = proxy.hold_change("/result/scores");
    let ((), (releasable, awaiting)) = tokio::join!(give_interview(&published, 1, 550), async {
        sent.arrived().await;
        // One computed meanwhile would count with the score before.
        work_done(&published.instance, "cohort_scores").await;
        let releasable = releasable_and_ranks(&published, session).await;
        let awaiting = of_each().await;
        sent.release();
        (releasable, awaiting)
    });
    computed(&published, session).await;

    let scored = |scores: [f64; 2]| scores.map(|score| (json!("final"), json!(score)));
    assert_eq!(settled, scored([600.0, 400.0]));
    assert_eq!(releasable, json!([0, 2, []]));
    assert_eq!(
        awaiting,
        ["awaiting_cohort_scores", "awaiting_outcome"].map(|status| (json!(status), Value::Null))
    );
    assert_eq!(of_each().await, scored([400.0, 600.0]));
}

/// platform/cohort-scoring#Interview put right after the release
/// platform/cohort-scoring#Score beyond the maximum of a scale that stands
/// platform/cohort-scoring#New scale on request
#[tokio::test]
async fn a_score_changed_after_the_release_moves_that_of_no_other_candidate() {
    let kernel = provatia_kernel_testing::kernel_url();
    let stated = json!({ "candidates_read": "score", "score_reports": true });
    let published = interviewed_after(kernel.as_str(), &stated).await;
    for position in [0, 1] {
        give_interview(&published, position, 400).await;
    }
    let session = published.session.clone();
    let [first, second] = [0, 1].map(|position| published.codes[position].0);
    let attempts = attempts(&published).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &session).await;
    let released = published.release(&session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let report = issued(&published, &session, first).await;
    // Of the second: the first keeps what it has throughout.
    let becomes = async |status: &str, score: Value| {
        let second = (json!(status), score);
        within(COMPUTATION_DEADLINE, || async {
            for kind in ["given_scores", "cohort_scores"] {
                work_due(&published.instance, kind).await;
            }
            let of_each = results(&published, &session).await;
            let (status, score, _) = &of_each[0];
            assert_eq!((status, score), (&json!("final"), &json!(600.0)));
            of_each[1].0 == second.0 && of_each[1].1 == second.1
        })
        .await;
        let path = format!("/v1/examinations/{}", published.examination);
        published.instance.read(&path, &session).await["cohort_scoring"].clone()
    };
    becomes("final", json!(400.0)).await;

    give_interview(&published, 1, 430).await;
    let put_right = becomes("final", json!(545.45)).await;
    issued(&published, &session, second).await;
    all_checked(&published).await;
    let kept = issued(&published, &session, first).await;

    give_interview(&published, 1, 550).await;
    becomes("awaiting_cohort_scores", Value::Null).await;
    let refused = computed(&published, &session).await;
    give_interview(&published, 1, 400).await;
    let put_back = becomes("final", json!(400.0)).await;

    assert_eq!(kept, report);
    assert_eq!(
        refused["cohort_scoring"]["refused_since"],
        json!({ "code": "score_out_of_range", "attempt": attempts[1].as_str() }),
        "{refused}"
    );
    for stands in [put_right, put_back] {
        assert_eq!(stands["computing"], false, "{stands}");
        assert!(stands["last_computation"].is_object(), "{stands}");
        assert!(stands.get("refused_since").is_none(), "{stands}");
    }

    give_interview(&published, 1, 430).await;
    becomes("final", json!(545.45)).await;
    let path = format!("/v1/examinations/{}/cohort-scoring", published.examination);
    let asked = published.instance.post(&path, &session, None).await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    computed(&published, &session).await;
    let of_each = results(&published, &session).await.into_iter();
    assert_eq!(
        of_each.map(|(_, score, _)| score).collect::<Vec<_>>(),
        [600.0, 400.0]
    );
}

/// platform/cohort-scoring#Interview put right while the entry is withdrawn
#[tokio::test]
async fn a_score_changed_while_its_entry_is_withdrawn_counts_once_it_is_reinstated() {
    let kernel = provatia_kernel_testing::kernel_url();
    let published = interviewed_after(kernel.as_str(), &json!({})).await;
    for position in [0, 1] {
        give_interview(&published, position, 400).await;
    }
    let session = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &session).await;
    let released = published.release(&session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());

    act_after_close(&published, &session, 1, "withdrawal").await;
    give_interview(&published, 1, 430).await;
    for _ in 0..3 {
        for kind in ["given_scores", "cohort_scores"] {
            work_done(&published.instance, kind).await;
        }
    }
    act_after_close(&published, &session, 1, "reinstatement").await;
    for _ in 0..3 {
        for kind in ["given_scores", "cohort_scores"] {
            work_done(&published.instance, kind).await;
        }
    }
    computed(&published, &session).await;

    assert_eq!(
        results_by_score(&published, &session).await,
        [545.45, 600.0].map(|score| (json!("final"), json!(score)))
    );
}

/// A cancelled result whose essay nobody marked holds up no cohort score.
///
/// platform/cohort-scoring#Cancelled attempt left out
#[tokio::test]
async fn cohort_scores_wait_for_no_mark_of_a_cancelled_result() {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["candidates_read"] = json!("score");
    members["candidates_may_cancel"] = json!(true);
    let published =
        Published::by_administrator((&with_cohort_score(&essay_package()), 2), &members).await;
    let administrator = published.session.clone();
    let cancelling = published.enter(published.codes[0].0).await;
    let admitted = published.admit(published.codes[0].0).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    write_essay_and_end(&published, &cancelling).await;
    // The second candidate ends with no essay presented, which none marks.
    take(&published, 1, 0).await;
    published.completed(2).await;
    let offered: Value = published
        .as_candidate(Method::GET, "/v1/entry/choice", &cancelling)
        .await
        .json();
    let attempt = offered["attempt"].as_str().expect("the attempt");
    let cancelled = published.choose(&cancelling, attempt, "cancelled").await;
    assert_eq!(cancelled.status(), StatusCode::OK, "{}", cancelled.text());

    assert_eq!(published.close().await.status(), StatusCode::OK);
    let asked = published
        .instance
        .post(
            &format!("/v1/examinations/{}/cohort-scoring", published.examination),
            &administrator,
            None,
        )
        .await;
    // Under way already, where the queue was quicker.
    assert_ne!(
        asked.json::<Value>()["code"],
        "result_not_final",
        "{}",
        asked.text()
    );
    computed(&published, &administrator).await;

    let written: Vec<(Value, Value)> = results(&published, &administrator)
        .await
        .into_iter()
        .map(|(status, score, _)| (status, score))
        .collect();
    assert_eq!(
        written,
        [
            (json!("cancelled"), Value::Null),
            (json!("final"), json!(500.0))
        ]
    );
}

/// The planets package, whose candidates read `PU_STD`, and the members of an
/// examination of it that ranks them by it, standardised.
fn ranked_by_cohort_score() -> (Vec<(String, Vec<u8>)>, Value) {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["rank"] = json!({ "outcomes": ["PU_STD"], "shown_to_candidates": false });
    (cohort_package(&read_by_candidates()), members)
}

/// `files` with the red planet's key corrected to a choice that no candidate
/// of [`take`] makes.
fn with_corrected_key(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    files
        .into_iter()
        .map(|(path, bytes)| {
            if path != "items/item-1.xml" {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            let corrected = item.replace("ChoiceB</qti-value>", "ChoiceA</qti-value>");
            assert_ne!(corrected, item, "the key is corrected");
            (path, corrected.into_bytes())
        })
        .collect()
}

/// What the last rescoring of `published` changed, as `session` reads it once
/// the queue has computed the cohort scores: how many scores and ranks, and of
/// each result `PU_STD` before and after, and the ranks.
async fn rescoring_changes(published: &Published, session: &str) -> Value {
    let path = format!("/v1/examinations/{}", published.examination);
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        let examination = published.instance.read(&path, session).await;
        examination.get("last_rescoring").is_some()
    })
    .await;
    let examination = published.instance.read(&path, session).await;
    let last = &examination["last_rescoring"];
    let listed = published
        .instance
        .read(&format!("{path}/rescoring/changes"), session)
        .await;
    let rows: Vec<Value> = listed["data"]
        .as_array()
        .expect("the changes")
        .iter()
        .map(|row| {
            let scores = row["scores"].as_array().expect("the scores");
            let of = |score: &&Value| score["identifier"] == "PU_STD";
            let score = scores.iter().find(of).expect("the cohort score");
            let value = |when: &str| score[when]["base"]["float"].clone();
            json!([value("before"), value("after"), row["rank"]])
        })
        .collect();
    json!([last["scores_changed"], last["ranks_changed"], rows])
}

// platform/cohort-scoring#Computed again by a rescoring
// platform/rescoring#Examination with cohort scores
#[tokio::test]
async fn cohort_scores_are_computed_again_once_a_rescoring_ends() {
    let (files, members) = ranked_by_cohort_score();
    let published = Published::of_members((&files, 2), &members).await;
    take(&published, 0, 1).await;
    take(&published, 1, 0).await;
    published.completed(2).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[600.0, 400.0])
    );

    let corrected = with_corrected_key(files);
    rescore_with(&published, &administrator, &corrected, "red-planet").await;

    assert_eq!(
        rescoring_changes(&published, &administrator).await,
        json!([
            2,
            1,
            [
                [400.0, 500.0, { "before": 2, "after": 1 }],
                [600.0, 500.0, null],
            ]
        ])
    );
    assert_eq!(
        results(&published, &administrator).await,
        written(&[500.0, 500.0])
    );
}

/// Marks the next essay of `published` with `score`, as `marker`.
async fn mark_next(published: &Published, marker: &str, score: u32) {
    let taken: Value = published.take(marker).await.json();
    let response = taken["id"].as_str().expect("an identifier");
    let recorded = published
        .mark(marker, response, &json!({ "SCORE": score }))
        .await;
    assert_eq!(
        recorded.status(),
        StatusCode::CREATED,
        "{}",
        recorded.text()
    );
}

/// The number of the results of `published` that `administrator` may release
/// now, the number of those that are not final, and the ranks that its results
/// list, least first.
async fn releasable_and_ranks(published: &Published, administrator: &str) -> Value {
    let path = format!("/v1/examinations/{}", published.examination);
    let read = async |part: &str| {
        let path = format!("{path}/{part}");
        published.instance.read(&path, administrator).await
    };
    let counted = read("release").await;
    let listed = read("results").await;
    let mut ranks: Vec<i64> = listed["data"]
        .as_array()
        .expect("the results")
        .iter()
        .filter_map(|entry| entry["rank"]["rank"].as_i64())
        .collect();
    ranks.sort_unstable();
    json!([counted["releasable"], counted["not_final"], ranks])
}

/// The results of `published`, as [`results`] gives them, in order of their
/// cohort score, those without one first, by status.
async fn results_by_score(published: &Published, session: &str) -> Vec<(Value, Value)> {
    let mut results: Vec<(Value, Value)> = results(published, session)
        .await
        .into_iter()
        .map(|(status, score, _)| (status, score))
        .collect();
    results.sort_by(|(status, score), (other_status, other_score)| {
        (score.as_f64().partial_cmp(&other_score.as_f64()))
            .expect("numbers")
            .then_with(|| status.as_str().cmp(&other_status.as_str()))
    });
    results
}

/// A rescoring lets the 5 of one of three essays go: what stands in the kernel
/// for the other two was computed with it.
///
/// platform/cohort-scoring#Mark let go after the computation
/// platform/rescoring#Cohort scores that await a mark
/// platform/events#Mark let go by a rescoring
#[tokio::test]
async fn every_result_awaits_its_cohort_score_again_while_a_mark_it_counts_with_is_let_go() {
    let stated = json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } });
    let published = essays_written(3, &stated).await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    for score in [2, 3, 5] {
        mark_next(&published, &marker, score).await;
    }
    let administrator = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let finals = |scores: [f64; 3]| scores.map(|score| (json!("final"), json!(score)));
    assert_eq!(
        results_by_score(&published, &administrator).await,
        finals([393.1, 473.27, 633.63])
    );

    let essays = with_cohort_score(&essay_worth(4));
    rescore_with(&published, &administrator, &essays, "examination-mars").await;

    work_done(&published.instance, "cohort_scores").await;
    let path = format!("/v1/examinations/{}", published.examination);
    let examination = published.instance.read(&path, &administrator).await;
    assert_eq!(
        examination["cohort_scoring"],
        json!({ "computing": false }),
        "{examination}"
    );
    assert_eq!(examination.get("last_rescoring"), None, "{examination}");
    let awaiting = [
        "awaiting_cohort_scores",
        "awaiting_cohort_scores",
        "awaiting_marking",
    ];
    assert_eq!(
        results_by_score(&published, &administrator).await,
        awaiting.map(|status| (json!(status), Value::Null))
    );
    assert_eq!(
        releasable_and_ranks(&published, &administrator).await,
        json!([0, 3, []])
    );
    let early: Value = published.release(&administrator, None).await.json();
    assert_eq!(early["released"], json!([]), "{early}");

    mark_next(&published, &marker, 4).await;
    computed(&published, &administrator).await;
    assert_eq!(
        results_by_score(&published, &administrator).await,
        finals([377.53, 500.0, 622.47])
    );
    published.compute_ranks().await;
    assert_eq!(
        releasable_and_ranks(&published, &administrator).await,
        json!([3, 0, [1, 2, 3]])
    );
    let mut changes = rescoring_changes(&published, &administrator).await;
    let rows = changes[2].as_array_mut().expect("the changes");
    rows.sort_by_key(ToString::to_string);
    assert_eq!(
        changes,
        json!([
            3,
            0,
            [
                [393.1, 377.53, null],
                [473.27, 500.0, null],
                [633.63, 622.47, null]
            ]
        ])
    );
    let mut told: Vec<String> = sqlx::query_scalar(
        "SELECT type FROM events
         WHERE type LIKE 'result.%' OR type = 'response.reopened' ORDER BY sequence",
    )
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the events");
    // The mark is let go before or after the others are found to await it.
    told[3..7].sort_unstable();
    let finals = ["result.finalized"; 3];
    let let_go = [
        "response.reopened",
        "result.revised",
        "result.revised",
        "result.revised",
    ];
    assert_eq!(told, [&finals[..], &let_go, &finals].concat());
}

/// platform/events#Mark corrected where scores are standardised
#[tokio::test]
async fn a_mark_corrected_after_the_release_leaves_an_event_of_its_result_alone() {
    let published = essays_written(3, &json!({})).await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    for score in [2, 3, 5] {
        mark_next(&published, &marker, score).await;
    }
    let administrator = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let told = async || {
        let mut told = published.told_of_results().await;
        for event in &mut told {
            event[2] = Value::Null;
        }
        told.sort_by_key(ToString::to_string);
        told
    };
    let finals = [1, 2, 3].map(|entry| json!(["result.finalized", entry, null]));
    assert_eq!(told().await, finals);

    let (least, entry): (ResponseToMarkId, EntryId) = sqlx::query_as(
        "SELECT response_id, attempt.entry_id FROM responses
         JOIN entry_attempts AS attempt USING (organization_id, attempt_id)
         ORDER BY numeric_outcomes -> 'SCORE' LIMIT 1",
    )
    .fetch_one(&published.instance.database.pool)
    .await
    .expect("the response");
    let correction = json!({ "outcome": "SCORE", "value": 4, "reason": "The appeal is upheld" });
    let corrected = published
        .instance
        .correct(&least.to_string(), &administrator, &correction)
        .await;
    assert_eq!(
        corrected.status(),
        StatusCode::CREATED,
        "{}",
        corrected.text()
    );
    computed(&published, &administrator).await;

    let place = (published.codes.iter()).position(|(released, _)| *released == entry);
    let revised = json!(["result.revised", place.expect("its place") + 1, null]);
    assert_eq!(told().await, [&finals[..], &[revised]].concat());
}

/// What each candidate of `published` reads of their result with their token of
/// `tokens`: its status, its outcomes, and why it has no report, in the order of
/// their text.
async fn read_by_each(published: &Published, tokens: &[String]) -> Vec<Value> {
    let mut read = Vec::new();
    for token in tokens {
        let results: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", token)
            .await
            .json();
        let result = &results["results"][0];
        read.push(json!([
            result["status"],
            result["outcomes"],
            result["report_absence"]
        ]));
    }
    read.sort_by_key(ToString::to_string);
    read
}

/// The three results of the test above, released before the rescoring.
///
/// platform/cohort-scoring#Released results that await a score again
#[tokio::test]
async fn candidates_and_their_reports_show_no_cohort_score_until_it_counts_again() {
    let stated = json!({ "candidates_read": "score", "score_reports": true });
    let published = essays_written(3, &stated).await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    for score in [2, 3, 5] {
        mark_next(&published, &marker, score).await;
    }
    let administrator = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let (mut tokens, mut numbers) = (Vec::new(), Vec::new());
    for (entry, _) in &published.codes {
        tokens.push(published.enter(*entry).await);
        numbers.push(issued(&published, &administrator, *entry).await);
    }
    let with_score = |score: f64| {
        let read = json!({ "identifier": "PU_STD", "label": "PU_STD", "maximum": 800.0,
                           "value": { "base": { "float": score } } });
        json!(["final", [read], null])
    };
    assert_eq!(
        read_by_each(&published, &tokens).await,
        [393.1, 473.27, 633.63].map(with_score)
    );

    let essays = with_cohort_score(&essay_worth(4));
    rescore_with(&published, &administrator, &essays, "examination-mars").await;

    for (entry, _) in &published.codes {
        reports_once(&published, &administrator, *entry, |reports| {
            reports.iter().all(|report| report["state"] == "withdrawn")
        })
        .await;
    }
    let to_come = json!([{ "identifier": "PU_STD", "label": "PU_STD", "maximum": 800.0 }]);
    let awaiting = [
        "awaiting_cohort_scores",
        "awaiting_cohort_scores",
        "awaiting_marking",
    ];
    assert_eq!(
        read_by_each(&published, &tokens).await,
        awaiting.map(|status| json!([status, to_come, "pending"]))
    );

    mark_next(&published, &marker, 4).await;
    computed(&published, &administrator).await;
    for ((entry, _), withdrawn) in published.codes.iter().zip(&numbers) {
        assert_ne!(issued(&published, &administrator, *entry).await, *withdrawn);
    }
    assert_eq!(
        read_by_each(&published, &tokens).await,
        [377.53, 500.0, 622.47].map(with_score)
    );
}

/// The reports are checked while the computation waits for the results, and
/// again once it has ended.
///
/// platform/score-reports#Cohort scores computed again to the same values
#[tokio::test]
async fn a_report_keeps_its_number_where_its_cohort_score_is_computed_to_the_same_value() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["candidates_read"] = json!("score");
    members["score_reports"] = json!(true);
    let files = cohort_package(&read_by_candidates());
    let published =
        Published::as_staff(instance, (&files, 2), &members, &[Role::Administrator]).await;
    take(&published, 0, 1).await;
    take(&published, 1, 0).await;
    published.completed(2).await;
    let administrator = published.session.clone();
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    for (entry, _) in &published.codes {
        issued(&published, &administrator, *entry).await;
    }
    let before = listed(&published, &administrator).await;

    let path = format!("/v1/examinations/{}", published.examination);
    let computation = proxy.hold("/results");
    let asked = published
        .instance
        .post(&format!("{path}/cohort-scoring"), &administrator, None)
        .await;
    assert_eq!(asked.status(), StatusCode::ACCEPTED, "{}", asked.text());
    work_due(&published.instance, "cohort_scores").await;
    computation.arrived().await;
    for score_reports in [false, true] {
        let change = json!({ "score_reports": score_reports });
        let changed = published
            .instance
            .patch(&path, &administrator, &change)
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }
    work_done(&published.instance, "reports").await;
    let meanwhile = listed(&published, &administrator).await;
    computation.release();
    computed(&published, &administrator).await;
    all_checked(&published).await;

    assert_eq!(meanwhile, before);
    assert_eq!(listed(&published, &administrator).await, before);
}

/// The highest score lies above the 650 that its outcome declares once the key
/// is corrected, and did not before.
///
/// platform/cohort-scoring#Score out of range once a key is corrected
#[tokio::test]
async fn every_result_awaits_its_cohort_score_while_the_computation_after_a_rescoring_is_refused() {
    let files = cohort_package(&PU_STD.replace("800", "650"));
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let published = Published::of_members((&files, 4), &members).await;
    for (entry, correct) in [0, 1, 1, 2].into_iter().enumerate() {
        take(&published, entry, correct).await;
    }
    published.completed(4).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[358.58, 500.0, 500.0, 641.42])
    );

    let corrected = with_corrected_key(files);
    rescore_with(&published, &administrator, &corrected, "red-planet").await;

    let examination = computed(&published, &administrator).await;
    let refusal = &examination["cohort_scoring"]["last_computation"]["refusal"];
    assert_eq!(refusal["code"], "score_out_of_range", "{examination}");
    let awaiting = (json!("awaiting_cohort_scores"), Value::Null, Value::Null);
    assert_eq!(results(&published, &administrator).await, vec![awaiting; 4]);
    assert_eq!(
        releasable_and_ranks(&published, &administrator).await,
        json!([0, 4, []])
    );

    let lower = published
        .instance
        .patch(
            &format!("/v1/examinations/{}", published.examination),
            &administrator,
            &json!({ "cohort_scores": [standardised(460.0)] }),
        )
        .await;
    assert_eq!(lower.status(), StatusCode::OK, "{}", lower.text());
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[402.26, 402.26, 402.26, 633.21])
    );
}

/// The computation after a rescoring has asked for the results as a candidate
/// is erased, and the kernel fails once it has written the scores: the one
/// after it finds nothing to write, and compares.
///
/// platform/rescoring#Examination with cohort scores
/// platform/rescoring#Candidates gone since
#[tokio::test]
async fn a_rescoring_is_compared_by_a_computation_cut_off_as_a_candidate_is_erased() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::on(PlatformDatabase::create().await, proxy.url().as_str());
    let (files, members) = ranked_by_cohort_score();
    let published = Published::on(instance, (&files, 3), &members).await;
    without_count(&published).await;
    for (entry, correct) in [1, 0, 0].into_iter().enumerate() {
        take(&published, entry, correct).await;
    }
    published.completed(3).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let reading = proxy.hold("/results");
    let corrected = with_corrected_key(files);
    rescore_with(&published, &administrator, &corrected, "red-planet").await;
    let arrived = async |held: &Held| {
        within(COMPUTATION_DEADLINE, || async {
            work_due(&published.instance, "cohort_scores").await;
            tokio::time::timeout(Duration::from_millis(250), held.arrived())
                .await
                .is_ok()
        })
        .await;
    };

    arrived(&reading).await;
    let path = format!("/v1/examinations/{}", published.examination);
    let examination = published.instance.read(&path, &administrator).await;
    assert_eq!(examination["cohort_scoring"]["computing"], json!(true));
    assert!(examination.get("last_rescoring").is_none(), "{examination}");
    let entries = published.entries().await;
    let record = entries[2]["candidate_record"].as_str().expect("a record");
    let erased = published
        .instance
        .with_session(
            Method::DELETE,
            &format!("/v1/candidate-records/{record}"),
            &administrator,
        )
        .send_checked()
        .await;
    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    let reading_again = proxy.hold("/results");
    reading.release();
    reading_again.arrived().await;
    reading_again.refuse_once(json!({
        "type": "about:blank", "title": "Internal Server Error", "status": 500,
        "code": "internal_error", "detail": "the kernel failed",
    }));

    assert_eq!(
        rescoring_changes(&published, &administrator).await,
        json!([
            2,
            1,
            [
                [429.29, 500.0, { "before": 2, "after": 1 }],
                [641.42, 500.0, null],
            ]
        ])
    );
}

/// Keeps `published` from counting its right answers, which reads the results
/// as well, so that the request for them that a test holds is a computation's.
async fn without_count(published: &Published) {
    sqlx::raw_sql(
        "CREATE FUNCTION discard() RETURNS trigger LANGUAGE plpgsql
         AS 'BEGIN RETURN NULL; END';
         CREATE TRIGGER discard BEFORE INSERT ON right_answers
         FOR EACH ROW EXECUTE FUNCTION discard()",
    )
    .execute(&published.instance.database.pool)
    .await
    .expect("the count is discarded");
}

/// The rescoring ends, and the kernel deletes the events of it before the
/// platform reads them.
///
/// platform/operations#Rescoring ended in an event deleted before it is read
#[tokio::test]
async fn cohort_scores_are_computed_again_after_a_rescoring_whose_events_are_deleted() {
    let proxy = RecordingProxy::start().await;
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let instance = Unserved::new(proxy.url().as_str()).await;
    let published = Published::on(instance, (&cohort_package(PU_STD), 2), &members).await;
    take(&published, 0, 1).await;
    take(&published, 1, 0).await;
    published.completed(2).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    // Whose erasure ends the read that waits.
    let of_none = attempt_of_no_entry(&published).await;
    let kernel = &published.kernel;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[600.0, 400.0])
    );

    let files = with_corrected_key(cohort_package(PU_STD));
    let imported =
        crate::support::import_package(&published.instance, &published.session, &files).await;
    let imported: Value = imported.json();
    let corrected = imported["content"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|content| content["qti_identifier"] == "red-planet")
        .expect("the red planet item");
    let page = hold_next_page(&proxy).await;
    let of_none = kernel.get_attempt(&of_none).await.expect("the attempt");
    let erased = kernel
        .erase_candidate(&of_none.candidate, "of-no-entry")
        .await;
    erased.expect("the candidate is erased");
    page.arrived().await;
    let rescored = published
        .instance
        .post(
            &format!("/v1/examinations/{}/rescoring", published.examination),
            &administrator,
            &json!({ "item": corrected["id"], "version": corrected["version"] }),
        )
        .await;
    assert_eq!(
        rescored.status(),
        StatusCode::ACCEPTED,
        "{}",
        rescored.text()
    );
    // The kernel says in its log that the rescoring has ended.
    let query = provatia_kernel_client::EventQuery::default();
    within(COMPUTATION_DEADLINE, || async {
        let log = kernel.read_events(&query).await.expect("the log");
        log.data.iter().any(|event| {
            event.event_type == "delivery.rescored"
                && event
                    .resource
                    .id
                    .as_ref()
                    .is_some_and(|id| id.as_str() == published.delivery.as_str())
        })
    })
    .await;
    answer_deleted(&page, kernel).await;

    // The score of the first candidate is read again, from 1 to 0.
    within(COMPUTATION_DEADLINE, || async {
        let kept: Vec<f64> =
            sqlx::query_scalar("SELECT (numeric_outcomes ->> 'SCORE')::float8 FROM entry_attempts")
                .fetch_all(&published.instance.database.pool)
                .await
                .expect("the scores kept");
        kept == [0.0, 0.0]
    })
    .await;
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        results(&published, &administrator).await == written(&[500.0, 500.0])
    })
    .await;
}

/// An examination of two completed attempts, of 1 and 0 correct answers,
/// with a standardised cohort score on the scale of 500 and 100, closed, on
/// an instance on `database` that asks the kernel through a proxy, once its first
/// computation is at work with its request for the results held back.
pub(crate) async fn computation_at_work(
    database: PlatformDatabase,
) -> (RecordingProxy, Published, Held) {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::on(database, proxy.url().as_str());
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let published = Published::on(instance, (&cohort_package(PU_STD), 2), &members).await;
    without_count(&published).await;
    take(&published, 0, 1).await;
    take(&published, 1, 0).await;
    published.completed(2).await;
    let first = proxy.hold("/results");
    assert_eq!(published.close().await.status(), StatusCode::OK);
    work_due(&published.instance, "cohort_scores").await;
    first.arrived().await;
    (proxy, published, first)
}

/// How many computations have read the results through `proxy`.
fn computations(proxy: &RecordingProxy) -> usize {
    proxy
        .recorded()
        .iter()
        .filter(|request| request.path.ends_with("/results"))
        .count()
}

/// A computation made due while one is at work, as by a score corrected
/// after that one read the results, is made once that one ends.
///
/// platform/cohort-scoring#Computed again by a rescoring
#[tokio::test]
async fn a_computation_made_due_while_one_is_at_work_is_made_after_it() {
    let (proxy, published, first) = computation_at_work(PlatformDatabase::create().await).await;

    // Made due as a correction or the end of a rescoring makes it, which a
    // request cannot time to fall within the computation.
    let pool = &published.instance.database.pool;
    let mut transaction = organization_transaction(pool, published.organization().await)
        .await
        .expect("a transaction");
    let examination: ExaminationId = published.examination.parse().expect("an examination");
    cohort_scoring::make_due(&mut transaction, &[examination])
        .await
        .expect("the computation is due");
    transaction.commit().await.expect("committed");
    first.release();

    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        computations(&proxy) == 2
    })
    .await;
}

/// The connection to the database is lost as a computation keeps the results
/// that hold its scores, and then as the next one, which finds them written,
/// ends.
///
/// platform/cohort-scoring#Database that does not answer during a computation
#[tokio::test]
async fn a_computation_made_again_after_a_lost_connection_gives_each_score_once() {
    let (proxy, published, _first) = computation_at_work(PlatformDatabase::create().await).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let url = published.instance.database.url();
    let (cutting, through) = CuttingProxy::before(url, "BEGIN").await;
    let pool = PgPool::connect(&through).await.expect("the pool opens");
    let tenant = Tenant::new(
        Database::open(pool).await.expect("an outbox"),
        kernel_at(proxy.url().as_str()),
        published.organization().await,
    );

    for held in ["/result/scores", "/results"] {
        let held = proxy.hold(held);
        let cut = async {
            held.arrived().await;
            cutting.cut(Cut::Before(1));
            held.release();
        };
        let (computed, ()) = tokio::join!(cohort_scoring::compute_due(&tenant), cut);
        assert!(cutting.stop(), "the connection is lost");
        computed.expect_err("the computation is due still");
    }
    cohort_scoring::compute_due(&tenant)
        .await
        .expect("the computation");

    assert_eq!(
        results(&published, &administrator).await,
        written(&[600.0, 400.0])
    );
    let recorded = proxy.recorded();
    let given = recorded
        .iter()
        .filter(|request| request.path.ends_with("/result/scores"));
    assert_eq!(given.count(), 2, "one of each attempt");
}

/// Cohort scores changed while a computation of the earlier ones is at
/// work are awaited, and no result is released, until a computation of
/// the new ones has written them.
///
/// platform/cohort-scoring#Computed again after a correction of the settings
#[tokio::test]
async fn scores_changed_while_a_computation_is_at_work_are_awaited_until_computed() {
    let (proxy, published, first) = computation_at_work(PlatformDatabase::create().await).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}", published.examination);
    let corrected = published
        .instance
        .patch(
            &path,
            &administrator,
            &json!({ "cohort_scores": [standardised(50.0)] }),
        )
        .await;
    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    let second = proxy.hold("/results");
    first.release();
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        tokio::time::timeout(Duration::from_millis(250), second.arrived())
            .await
            .is_ok()
    })
    .await;

    let counted = published
        .instance
        .read(&format!("{path}/release"), &administrator)
        .await;
    assert_eq!(
        (&counted["releasable"], &counted["not_final"]),
        (&json!(0), &json!(2))
    );
    second.release();
    computed(&published, &administrator).await;
    assert_eq!(
        results(&published, &administrator).await,
        written(&[150.0, -50.0])
    );
}

/// A computation whose claim on the queue ended before it has written its
/// scores writes one after another worker has written those of settings
/// corrected since: the kernel takes the later request, and the scores are
/// computed once more.
///
/// platform/cohort-scoring#Computed again after a correction of the settings
#[tokio::test]
async fn a_score_written_after_those_of_a_later_computation_is_written_over() {
    let (proxy, published, first) = computation_at_work(PlatformDatabase::create().await).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let late = proxy.hold_change("/result/scores");
    first.release();
    late.arrived().await;
    let corrected = published
        .instance
        .patch(
            &format!("/v1/examinations/{}", published.examination),
            &administrator,
            &json!({ "cohort_scores": [standardised(50.0)] }),
        )
        .await;
    assert_eq!(corrected.status(), StatusCode::OK, "{}", corrected.text());
    let another = published.tenant().await;
    cohort_scoring::compute_due(&another)
        .await
        .expect("the later computation");
    let as_corrected = written(&[150.0, -50.0]);
    assert_eq!(results(&published, &administrator).await, as_corrected);
    late.release();

    // Of the third, which follows the first once that has ended.
    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        computations(&proxy) == 3
    })
    .await;
    computed(&published, &administrator).await;
    assert_eq!(results(&published, &administrator).await, as_corrected);
}

/// How soon an ability is written once its attempt is completed, its last
/// response marked, or its score corrected: the 10 seconds of
/// `specs/platform/cohort-scoring` "Abilities at completion" and "Abilities
/// after a changed score".
const ABILITY_DEADLINE: Duration = Duration::from_secs(10);

/// An `irt_2pl` cohort score written to `PU_STD` on the scale of 500 and
/// 100, from the parameters `IRT_A` and `IRT_B` of the items.
fn ability() -> Value {
    json!({
        "method": "irt_2pl",
        "discrimination": "IRT_A",
        "difficulty": "IRT_B",
        "mean": 500.0,
        "standard_deviation": 100.0,
        "target": "PU_STD",
    })
}

/// `files` with the parameters `IRT_A` and `IRT_B` of each of `items`, a
/// path and its discrimination and difficulty, declared beside the item's
/// `SCORE`, whose declaration opens with `declared`, as default values.
fn with_parameters(
    files: Vec<(String, Vec<u8>)>,
    declared: &str,
    items: &[(&str, f64, f64)],
) -> Vec<(String, Vec<u8>)> {
    let parameter = |identifier: &str, value: f64| {
        format!(
            r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float"><qti-default-value><qti-value>{value}</qti-value></qti-default-value></qti-outcome-declaration>
  "#
        )
    };
    files
        .into_iter()
        .map(|(path, bytes)| {
            let Some((_, a, b)) = items.iter().find(|(item, ..)| *item == path) else {
                return (path, bytes);
            };
            let item = String::from_utf8(bytes).expect("an item is UTF-8");
            let edited = item.replacen(
                declared,
                &format!(
                    "{}{}{declared}",
                    parameter("IRT_A", *a),
                    parameter("IRT_B", *b)
                ),
                1,
            );
            assert_ne!(edited, item, "{path} is edited");
            (path, edited.into_bytes())
        })
        .collect()
}

/// The members of an examination open now whose results are released as
/// each attempt is completed, and which states the cohort score
/// [`ability`].
fn released_with_ability() -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["cohort_scores"] = json!([ability()]);
    members
}

/// The first results the entry token `token` reads, once they are released,
/// within [`ABILITY_DEADLINE`].
async fn first_read(published: &Published, token: &str) -> Value {
    let started = std::time::Instant::now();
    loop {
        let answer = published
            .as_candidate(Method::GET, "/v1/entry/results", token)
            .await;
        if answer.status() == StatusCode::OK {
            return answer.json();
        }
        assert!(
            started.elapsed() < ABILITY_DEADLINE,
            "not released within {ABILITY_DEADLINE:?}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The value of `PU_STD` in the first result of `read`, the results a
/// candidate reads.
fn ability_read(read: &Value) -> Value {
    read["results"][0]["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .find(|outcome| outcome["identifier"] == "PU_STD")
        .map_or(Value::Null, |outcome| {
            outcome["value"]["base"]["float"].clone()
        })
}

/// Answers, as the candidate of `attempt`, who holds `token`, the first two
/// items of the planets test correctly and the third wrongly.
async fn answer_two_of_three(token: &str, attempt: &str) {
    for (key, choice) in [("I1", "ChoiceB"), ("I2", "ChoiceC"), ("I3", "ChoiceB")] {
        answer(token, attempt, key, choice).await;
    }
}

/// The planets package whose items carry the parameters of the scenario
/// "Ability at the end", and whose candidates read `PU_STD`.
fn planets_with_parameters() -> Vec<(String, Vec<u8>)> {
    let read = PU_STD.replace(
        " external-scored=",
        r#" view="candidate" interpretation="Kemampuan" external-scored="#,
    );
    with_parameters(
        cohort_package(&read),
        r#"<qti-outcome-declaration identifier="SCORE""#,
        &[
            ("items/item-1.xml", 1.0, -1.0),
            ("items/item-2.xml", 1.5, 0.0),
            ("items/item-3.xml", 0.8, 1.0),
        ],
    )
}

/// platform/cohort-scoring#Ability at the end
/// platform/results-release#Ability released at completion
#[tokio::test]
async fn an_ability_is_written_before_its_entry_is_released_at_completion() {
    let files = planets_with_parameters();
    let published = Published::by_administrator((&files, 2), &released_with_ability()).await;
    let read_back = published.read().await;
    assert_eq!(
        (&read_back["results_released"], &read_back["cohort_scores"]),
        (&json!("at_completion"), &json!([ability()]))
    );
    let taken = async |position: usize| {
        let (entry, _) = published.codes[position];
        let entry_token = published.enter(entry).await;
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        (entry_token, token, attempt)
    };
    let (entry_token, candidate_token, attempt) = taken(0).await;
    let (_, _, in_progress) = taken(1).await;
    answer_two_of_three(&candidate_token, &attempt).await;

    end(&candidate_token, &attempt).await;

    let read = first_read(&published, &entry_token).await;
    assert_eq!(read["results"][0]["status"], "final");
    assert_eq!(ability_read(&read), json!(541.29));
    let unscored = published
        .kernel
        .get_result(&provatia_kernel_client::AttemptId::from(in_progress))
        .await;
    assert!(unscored.is_err(), "an attempt in progress has no result");
}

/// platform/cohort-scoring#Ability before the choice
#[tokio::test]
async fn an_ability_is_written_before_its_candidate_may_keep_the_result() {
    let files = planets_with_parameters();
    let mut members = released_with_ability();
    members["candidates_may_cancel"] = json!(true);
    let published = Published::by_administrator((&files, 1), &members).await;
    let (entry, _) = published.codes[0];
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    answer_two_of_three(&token, &attempt).await;
    end(&token, &attempt).await;

    let offer = async || {
        published
            .as_candidate(Method::GET, "/v1/entry/choice", &entry_token)
            .await
    };
    within(ABILITY_DEADLINE, async || {
        offer().await.status() == StatusCode::OK
    })
    .await;

    let offered: Value = offer().await.json();
    assert_eq!(offered["status"], "final", "{offered}");
    assert_eq!(
        ability_read(&json!({ "results": [offered] })),
        json!(541.29)
    );
    let kept = published.choose(&entry_token, &attempt, "kept").await;
    assert_eq!(kept.status(), StatusCode::OK, "{}", kept.text());
    let read = first_read(&published, &entry_token).await;
    assert_eq!(ability_read(&read), json!(541.29));
}

/// platform/cohort-scoring#Ability after a rescoring
#[tokio::test]
async fn an_ability_is_written_again_once_a_rescoring_changes_its_score() {
    let files = planets_with_parameters();
    let published = Published::by_administrator((&files, 1), &released_with_ability()).await;
    let (entry, _) = published.codes[0];
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    answer_two_of_three(&token, &attempt).await;
    end(&token, &attempt).await;
    let read = first_read(&published, &entry_token).await;
    assert_eq!(ability_read(&read), json!(541.29));

    // The first of the two correct answers is wrong by the version's key.
    let corrected: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(path, bytes)| {
            if path != "items/item-1.xml" {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            let key = "<qti-value>ChoiceB</qti-value>";
            assert!(item.contains(key), "the item holds {key}");
            let corrected = item.replace(key, "<qti-value>ChoiceA</qti-value>");
            (path, corrected.into_bytes())
        })
        .collect();
    rescore_with(&published, &published.session, &corrected, "red-planet").await;

    within(ABILITY_DEADLINE, || async {
        let read = first_read(&published, &entry_token).await;
        ability_read(&read)
            .as_f64()
            .is_some_and(|ability| ability < 541.29)
    })
    .await;
    let path = format!(
        "/v1/examinations/{}/rescoring/changes",
        published.examination
    );
    let changes = published.instance.read(&path, &published.session).await;
    let scores = &changes["data"][0]["scores"];
    let read = first_read(&published, &entry_token).await;
    let holds_ability = scores.as_array().into_iter().flatten().any(|score| {
        score["before"]["base"]["float"] == json!(541.29)
            && score["after"]["base"]["float"] == ability_read(&read)
    });
    assert!(holds_ability, "{changes}");
}

/// Two attempts completed at once, whose events two instances read, each
/// gain their ability once: each completion reads its own attempt's result
/// alone, and a completion applied again writes none that the result holds.
/// The second never opened the question the first answers wrongly, and gains
/// the same ability.
#[tokio::test]
async fn two_attempts_completed_at_once_under_two_instances_each_gain_their_ability_once() {
    let files = planets_with_parameters();
    let published = Published::by_administrator((&files, 2), &released_with_ability()).await;
    let second_instance = second_follower(&published.instance).await;
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.enter(*entry).await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        if attempts.is_empty() {
            answer_two_of_three(&token, &attempt).await;
        } else {
            for (key, choice) in &CORRECT[..2] {
                answer(&token, &attempt, key, choice).await;
            }
        }
        attempts.push((entry_token, token, attempt));
    }

    futures_util::future::join_all(
        attempts
            .iter()
            .map(|(_, token, attempt)| end(token, attempt)),
    )
    .await;

    for (entry_token, _, _) in &attempts {
        let read = first_read(&published, entry_token).await;
        assert_eq!(ability_read(&read), json!(541.29));
    }
    drop(second_instance);
    // An instance whose transaction was lost after it wrote the abilities
    // writes them again, which no request of the API brings about at will.
    let mut transaction = organization_transaction(
        &published.instance.database.pool,
        published.organization().await,
    )
    .await
    .expect("a transaction");
    let delivered = provatia_platform::examinations::list_by_delivery(
        &mut transaction,
        std::slice::from_ref(&published.delivery),
        &[],
    )
    .await
    .expect("the examination");
    transaction.commit().await.expect("committed");
    for ((entry, _), (_, _, attempt)) in published.codes.iter().zip(&attempts) {
        let attempt = provatia_kernel_client::AttemptId::from(attempt.clone());
        cohort_scoring::write_abilities(
            &published.kernel,
            &delivered[&published.delivery],
            &published.delivery,
            (&attempt, *entry),
        )
        .await
        .expect("written again");
        let result = published
            .kernel
            .get_result(&attempt)
            .await
            .expect("the result");
        // The completion's revision, and the ability's.
        assert_eq!(result.revision, 2, "{attempt}");
    }
}

/// platform/cohort-scoring#Ability after a mark
/// platform/cohort-scoring#Ability after a correction
#[tokio::test]
async fn an_ability_is_written_once_the_essay_is_marked_and_again_once_its_score_is_corrected() {
    let files = with_parameters(
        with_cohort_score(&essay_package()),
        r#"<qti-outcome-declaration identifier="SCORE""#,
        &[
            ("items/moons.xml", 1.0, -1.0),
            ("items/larger.xml", 1.5, 0.0),
            ("items/essay.xml", 1.0, 0.0),
        ],
    );
    let published = Published::by_administrator((&files, 1), &released_with_ability()).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );

    write_essay_and_end(&published, &entry_token).await;

    let released = first_read(&published, &entry_token).await;
    assert_eq!(released["results"][0]["status"], "awaiting_marking");
    let attempt = provatia_kernel_client::AttemptId::from(
        released["results"][0]["attempt"]
            .as_str()
            .expect("the attempt")
            .to_owned(),
    );
    let awaiting = async || {
        let result = published
            .kernel
            .get_result(&attempt)
            .await
            .expect("the result");
        result
            .awaiting_scores
            .iter()
            .map(|outcome| outcome.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(awaiting().await, ["PU_STD"]);
    published.mark_essays(1).await;
    within(ABILITY_DEADLINE, || async {
        let read = first_read(&published, &entry_token).await;
        read["results"][0]["status"] == "final"
    })
    .await;
    assert_eq!(awaiting().await, Vec::<String>::new());

    // The test names its candidates' outcomes, and the ability is none.
    let ability = async || {
        let result = published
            .kernel
            .get_result(&attempt)
            .await
            .expect("the result");
        result
            .test_outcomes
            .iter()
            .find(|(outcome, _)| outcome.as_str() == "PU_STD")
            .and_then(|(_, value)| value.number())
            .expect("the ability")
    };
    let marked = ability().await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let response: ResponseToMarkId = sqlx::query_scalar("SELECT response_id FROM responses")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the response");
    let correction = json!({ "outcome": "SCORE", "value": 0, "reason": "Copied from a book" });
    let corrected = published
        .instance
        .correct(&response.to_string(), &administrator, &correction)
        .await;
    assert_eq!(corrected.status(), StatusCode::CREATED);
    within(ABILITY_DEADLINE, || async { ability().await < marked }).await;
    let of_the_ability = json!(["result.revised", 1, 5]);
    within(ABILITY_DEADLINE, || async {
        published.told_of_results().await.last() == Some(&of_the_ability)
    })
    .await;
}

/// An examination whose delivery another client of the tenant deleted, for
/// which the kernel refuses every request, holds up no other's computation.
///
/// platform/cohort-scoring#Examination closed with every result machine scored
#[tokio::test]
async fn a_computation_the_kernel_refuses_holds_up_no_other_examination() {
    let published = published(1, &json!([standardised(500.0)])).await;
    take(&published, 0, 1).await;
    published.completed(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &administrator).await;
    let record = published.entries().await[0]["candidate_record"].clone();
    let other = published
        .another_examination("Planets, February", &[&record])
        .await;
    let path = format!("/v1/examinations/{other}");
    let stated = published
        .instance
        .patch(
            &path,
            &administrator,
            &json!({ "cohort_scores": [standardised(500.0)] }),
        )
        .await;
    assert_eq!(stated.status(), StatusCode::OK, "{}", stated.text());
    let opened = crate::support::publish(&published.instance, &administrator, &other).await;
    assert_eq!(opened.status(), StatusCode::OK, "{}", opened.text());
    published
        .kernel
        .delete_delivery(&published.delivery)
        .await
        .expect("the delivery is deleted");

    let refused: ExaminationId = published.examination.parse().expect("an examination");
    let pool = &published.instance.database.pool;
    let mut transaction = organization_transaction(pool, published.organization().await)
        .await
        .expect("a transaction");
    cohort_scoring::make_due(&mut transaction, &[refused])
        .await
        .expect("the computation is due");
    transaction.commit().await.expect("committed");
    let closed = published
        .instance
        .post(&format!("{path}/close"), &administrator, None)
        .await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());

    within(COMPUTATION_DEADLINE, || async {
        work_due(&published.instance, "cohort_scores").await;
        let examination = published.instance.read(&path, &administrator).await;
        examination["cohort_scoring"]["last_computation"].is_object()
    })
    .await;
}

/// platform/cohort-scoring#Cohort score of an outcome given before
#[tokio::test]
async fn a_cohort_score_takes_the_place_of_the_scores_that_entries_were_given_from_elsewhere() {
    let mut members = open_window();
    members["cohort_scores"] = json!([standardised(500.0)]);
    let files = cohort_package(&[PU_STD, &PU_STD.replace("PU_STD", "PK_STD")].concat());
    let published = Published::by_administrator((&files, 2), &members).await;
    let session = published.session.clone();
    let path = format!("/v1/examinations/{}", published.examination);
    let entry = format!("{path}/entries/{}", published.entry());
    let given = json!({ "value": 600 });
    let given = give(&published.instance, &session, (&entry, "PK_STD"), given).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    take(&published, 0, 1).await;
    take(&published, 1, 3).await;
    published.completed(2).await;

    let both = json!({ "cohort_scores": [standardised(500.0), standardised_to("PK_STD", 50.0)] });
    let changed = published.instance.patch(&path, &session, &both).await;

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let read = published.instance.read(&entry, &session).await;
    assert_eq!(read.get("outcomes"), None, "{read}");
    let records = published
        .instance
        .read("/v1/audit-records?action=outcome.remove", &session)
        .await;
    let removed: Vec<_> = (records["data"].as_array().expect("the records").iter())
        .map(|record| record["resource"].clone())
        .collect();
    assert_eq!(removed, [json!(published.entry().to_string())]);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    computed(&published, &session).await;
    let mut written = Vec::new();
    for attempt in attempts(&published).await {
        let result = published.kernel.get_result(&attempt).await;
        let result = result.expect("the result");
        written.push((result.revision, result.test_outcomes["PK_STD"].number()));
    }
    assert_eq!(written, [(3, Some(-50.0)), (2, Some(150.0))]);
    let results = results(&published, &session).await;
    assert_eq!(results, self::written(&[400.0, 600.0]));
}
