//! An adaptive test that declares the ability its CAT engine reports, and an
//! engine that never reports it: the result says so, no release takes it,
//! and staff give the ability or do without it.

use std::time::Duration;

use provatia_kernel_client::{OutcomeScore, QtiValue, SupplyScores};
use provatia_platform::access::Role;
use provatia_test_cat_engine::{CLIENT_SECRET, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::publications::{Draft, credentials};
use crate::release_at_completion::{answer, started};
use crate::support::{Published, adaptive_package, end, read, the_attempt, within, work_due};

/// The adaptive package of `engine`, which reports no outcome, with the
/// test outcomes `declared`, as QTI, in place of its own.
fn package(engine: &TestCatEngine, declared: &str) -> Vec<(String, Vec<u8>)> {
    adaptive_package(engine)
        .into_iter()
        .map(|(path, bytes)| {
            let edited = match path.as_str() {
                "test.xml" => {
                    let test = String::from_utf8(bytes).expect("the test is UTF-8");
                    let start = test.find("<qti-outcome-declaration").expect("an outcome");
                    let end = test.find("<qti-test-part").expect("a test part");
                    format!("{}{declared}{}", &test[..start], &test[end..]).into_bytes()
                }
                "cat/S1.json" => {
                    let mut settings: Value = serde_json::from_slice(&bytes).expect("settings");
                    settings["outcomes"] = json!([]);
                    settings.to_string().into_bytes()
                }
                _ => bytes,
            };
            (path, edited)
        })
        .collect()
}

/// The declaration of `THETA`, from -4 to 4, which a CAT engine sets, and of
/// `SCORE`.
const ABILITY: &str = r#"<qti-outcome-declaration identifier="THETA" cardinality="single" base-type="float" external-scored="externalMachine" interpretation="Ability" normal-minimum="-4" normal-maximum="4"/><qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>"#;

/// The declaration of a level in words, which a CAT engine sets.
const LEVEL: &str = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier" external-scored="externalMachine"/>"#;

/// A closed examination of an adaptive test that declares `declared`, whose
/// one attempt the close ended before its engine reported any of it.
async fn without(declared: &str) -> (Published, String) {
    let engine = TestCatEngine::start().await;
    let draft = Draft::of(&package(&engine, declared)).await;
    let published = draft
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    published.started(published.entry()).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    (published, administrator)
}

/// The result of the one attempt of `published`.
async fn result(published: &Published, administrator: &str) -> Value {
    let attempt = the_attempt(published).await;
    let path = format!("/v1/attempts/{attempt}/result");
    read(&published.instance, administrator, &path).await
}

/// The answer to `session` giving `outcome` of the one attempt `value`.
async fn give(published: &Published, session: &str, outcome: &str, value: &Value) -> Answer {
    let attempt = the_attempt(published).await;
    let path = format!("/v1/attempts/{attempt}/result/outcomes/{outcome}");
    published
        .instance
        .with_session(Method::PUT, &path, session)
        .json(&json!({ "value": value }))
        .send_checked()
        .await
}

/// How many outcomes the audit trail says were given.
async fn recorded(published: &Published) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'outcome.supply'")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the audit trail")
}

/// platform/examinations#Ability a CAT engine reports
/// platform/results#Engine that reports no ability
/// platform/results#Ability given by an administrator
#[tokio::test]
async fn an_ability_the_engine_left_out_holds_the_release_back_until_staff_give_it() {
    let (published, administrator) = without(ABILITY).await;
    let left_out = result(&published, &administrator).await;
    assert_eq!(left_out["status"], "awaiting_outcome", "{left_out}");
    assert_eq!(
        left_out["engine_outcomes"],
        json!([{ "identifier": "THETA", "label": "Ability", "number_type": "float",
                 "minimum": -4.0, "maximum": 4.0, "awaited": true }])
    );
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(
        released["not_released"][0]["reason"], "result_not_final",
        "{released}"
    );

    let given = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());

    let settled = result(&published, &administrator).await;
    assert_eq!(settled["status"], "final", "{settled}");
    // Named still, so that a value given wrongly is put right.
    assert_eq!(settled["engine_outcomes"][0]["identifier"], "THETA");
    assert_eq!(settled["engine_outcomes"][0]["awaited"], false);
    assert_eq!(settled["revisions"].as_array().map(Vec::len), Some(2));
    let again = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(again.status(), StatusCode::OK);
    let unchanged = result(&published, &administrator).await;
    assert_eq!(unchanged["revisions"], settled["revisions"]);
    assert_eq!(recorded(&published).await, 1);
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]), "{released}");
    // Replaced after the release, as the score of an appeal is.
    let replaced = give(&published, &administrator, "THETA", &json!(0.9)).await;
    assert_eq!(replaced.status(), StatusCode::OK, "{}", replaced.text());
    assert_eq!(recorded(&published).await, 2);
}

/// The adaptive sample as an author copies it: its engine sets the ability
/// the test declares, and nothing is left for staff to give.
#[tokio::test]
async fn an_ability_the_engine_sets_makes_the_result_final() {
    let engine = TestCatEngine::start().await;
    let draft = Draft::of(&adaptive_package(&engine)).await;
    let published = draft
        .published_with(&credentials(&engine, CLIENT_SECRET))
        .await;
    let (_, token, attempt) = started(&published, 0).await;
    let send = async |method: Method, path: &[&str], body: Option<Value>| {
        let path = [&["v1", "attempts", attempt.as_str()], path].concat();
        provatia_kernel_testing::send_as_candidate(&token, method, &path, body).await
    };
    // The attempt waits for each stage of the engine.
    let presented = async |item: &str| {
        within(Duration::from_secs(30), async || {
            send(Method::GET, &["state"], None).await["position"] == item
        })
        .await;
    };
    presented("A1").await;
    let saved = answer(&token, &attempt, "A1", "ChoiceA").await;
    let submitted = json!({ "save": "submission-1", "revision": saved["revision"] });
    let submission = ["items", "A1", "submission"];
    send(Method::POST, &submission, Some(submitted)).await;
    let next = json!({ "save": "move-1", "from": "A1", "move": "next" });
    send(Method::POST, &["moves"], Some(next)).await;
    presented("A2").await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;

    let result = result(&published, &administrator).await;

    assert_eq!(result["status"], "final", "{result}");
    assert_eq!(result["engine_outcomes"][0]["identifier"], "THETA");
    assert_eq!(result["engine_outcomes"][0]["awaited"], false);
    let ability = result["outcomes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|outcome| outcome["identifier"] == "THETA")
        .map(|outcome| &outcome["value"]);
    assert_eq!(ability, Some(&json!({ "base": { "float": 0.4 } })));
}

/// platform/audit#Outcome whose answer was lost
#[tokio::test]
async fn an_outcome_the_kernel_took_whose_commit_was_lost_is_in_the_audit_trail() {
    let (published, administrator) = without(ABILITY).await;
    let database = &published.instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = give(&published, &administrator, "THETA", &json!(0.7)).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    database.allow_commits_writing("audit_records").await;
    let taken = result(&published, &administrator).await;
    assert_eq!(taken["status"], "final", "{taken}");
    // As an examination that computes scores from what was given states some.
    sqlx::query(
        "UPDATE examinations SET cohort_scores = '[{\"method\": \"standardised\",
           \"source\": \"THETA\", \"mean\": 500, \"standard_deviation\": 100,
           \"target\": \"PU_STD\"}]'",
    )
    .execute(&database.pool)
    .await
    .expect("the cohort scores");
    sqlx::query("UPDATE unconfirmed_records SET recorded_at = recorded_at - interval '2 minutes'")
        .execute(&database.pool)
        .await
        .expect("the record of 2 minutes ago");
    work_due(&published.instance, "unconfirmed_records").await;

    within(Duration::from_secs(60), || async {
        let lost: Vec<String> = sqlx::query_scalar(
            "SELECT resource FROM audit_records WHERE action = 'outcome.supply_unconfirmed'",
        )
        .fetch_all(&database.pool)
        .await
        .expect("the audit trail");
        lost == [the_attempt(&published).await.as_str()]
    })
    .await;
    let computed: i64 = sqlx::query_scalar("SELECT count(*) FROM cohort_computations")
        .fetch_one(&database.pool)
        .await
        .expect("the computations");
    assert_eq!(computed, 1);
}

/// platform/results#Result that goes without the ability
#[tokio::test]
async fn a_result_given_null_for_an_ability_is_final_without_it() {
    let (published, administrator) = without(ABILITY).await;

    let given = give(&published, &administrator, "THETA", &Value::Null).await;

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    let settled = result(&published, &administrator).await;
    assert_eq!(settled["status"], "final", "{settled}");
    let released: Value = published.release(&administrator, None).await.json();
    assert_eq!(released["not_released"], json!([]), "{released}");
}

/// An outcome that is no number, which an engine set, is taken away as one of
/// a number is.
#[tokio::test]
async fn a_result_given_null_for_a_text_the_engine_set_goes_without_it() {
    let (published, administrator) = without(LEVEL).await;
    let level = json!({ "base": { "identifier": "B2" } });
    // As the CAT engine that sets it would have the kernel hold it.
    published
        .kernel
        .supply_external_scores(
            &the_attempt(&published).await,
            &SupplyScores {
                scorer: "engine",
                scores: &[OutcomeScore {
                    key: None,
                    outcome: "LEVEL",
                    value: &QtiValue(level.clone()),
                }],
            },
            "engine-level",
        )
        .await
        .expect("the kernel takes the level");
    let held = async || {
        let result = result(&published, &administrator).await;
        result["outcomes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|outcome| outcome["identifier"] == "LEVEL")
            .map(|outcome| outcome["value"].clone())
    };
    assert_eq!(held().await, Some(level));

    let given = give(&published, &administrator, "LEVEL", &Value::Null).await;

    assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    assert_eq!(held().await, Some(json!({ "base": null })));
}

/// platform/results#Outcome the test computes
#[tokio::test]
async fn an_outcome_is_given_by_who_releases_results_within_its_range_and_no_other_is() {
    let (published, administrator) = without(ABILITY).await;

    let computed = give(&published, &administrator, "SCORE", &json!(5)).await;
    assert_eq!(computed.status(), StatusCode::NOT_FOUND);
    for value in [json!(4.5), json!("high"), json!([1])] {
        let refused = give(&published, &administrator, "THETA", &value).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/value");
    }
    let invigilator = give(&published, &published.session, "THETA", &json!(1)).await;
    assert_eq!(invigilator.status(), StatusCode::FORBIDDEN);

    assert_eq!(
        result(&published, &administrator).await["status"],
        "awaiting_outcome"
    );
    assert_eq!(recorded(&published).await, 0);
}

/// platform/examinations#Human outcome of an adaptive test
#[tokio::test]
async fn an_adaptive_test_with_an_outcome_a_person_scores_is_refused_naming_it() {
    let engine = TestCatEngine::start().await;
    let declared = r#"<qti-outcome-declaration identifier="INTERVIEW" cardinality="single" base-type="float" external-scored="human"/>"#;
    let draft = Draft::of(&package(&engine, declared)).await;

    let refused = draft
        .publish_with(&credentials(&engine, CLIENT_SECRET))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let detail = refused.json::<Value>()["errors"][0]["detail"].to_string();
    assert!(detail.contains("INTERVIEW"), "{detail}");
}
