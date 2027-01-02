//! The stages an attempt takes from the CAT engine of an adaptive section, and
//! what the trail and the result hold of them.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_test_cat_engine::{Operation, Received, SectionSettings, TestCatEngine};
use reqwest::StatusCode;
use serde_json::json;

use crate::support::adaptive::{
    AdaptiveSection, CAT_ENGINE_VARIABLES, adaptive_attempt, adaptive_attempt_of_package,
    adaptive_package, adaptive_section, answer_and_move, awaiting_second_stage,
    awaiting_second_stage_of, presented, queued_end_sessions, stages_received, two_stages,
};
use crate::support::documents::item_ref;
use crate::support::{
    SCOPES, Tenant, WAIT_SECONDS, choice, end_now, intervene, poll, reads_attempt_state,
};

/// kernel/adaptive-delivery#Next stage from the engine
/// kernel/candidate-session#Adaptive section in a linear part
#[tokio::test]
async fn the_last_item_of_a_stage_submitted_sends_its_results_and_presents_the_next_stage() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    let first = presented(&attempt, None).await;
    assert_eq!(first["position"], "Q1", "the engine's first stage");
    // How many stages follow is the engine's to say, so no last question is.
    let numbers = async || {
        let view = attempt.item().await.json();
        (
            view["number"].clone(),
            view.get("test_part_last_number").cloned(),
        )
    };
    assert_eq!(numbers().await, (json!(1), None));
    let moved = answer_and_move(&attempt, "Q1").await;
    assert_eq!(moved.get("position"), None, "the next stage is awaited");

    let next = presented(&attempt, Some("Q1")).await;
    assert_eq!(next["position"], "Q2", "the first item of the next stage");
    assert_eq!(numbers().await, (json!(2), None));
    let submissions = engine.received_for(Operation::SubmitResults);
    assert_eq!(submissions.len(), 1);
    assert_eq!(submissions[0].status, StatusCode::CREATED);
    assert_eq!(
        submissions[0].body["assessmentResult"]["itemResult"][0]["identifier"],
        "Q1"
    );
    assert_eq!(stages_received(&attempt).await, [json!("S1"), json!("S1")]);
    answer_and_move(&attempt, "Q2").await;
    assert_eq!(numbers().await, (json!(3), None));
}

/// kernel/candidate-session#Stage between questions already listed
#[tokio::test]
async fn a_stage_between_questions_already_listed_follows_them_in_the_list_and_in_the_review() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let mut files = adaptive_package(&[section]);
    let (_, test) = files
        .iter_mut()
        .find(|(path, _)| path == "test.xml")
        .expect("the package holds its test");
    let beside = |identifier: &str, reference: &str| {
        let reference = item_ref(reference, "items/Q1.xml");
        format!(
            r#"<qti-assessment-section identifier="{identifier}" title="Planets" visible="true">{reference}</qti-assessment-section>"#
        )
    };
    let written = String::from_utf8(std::mem::take(test)).expect("the test is text");
    *test = written
        .replace(
            r#"navigation-mode="linear" submission-mode="individual">"#,
            &format!(
                r#"navigation-mode="nonlinear" submission-mode="individual">{}"#,
                beside("S0", "I1")
            ),
        )
        .replace(
            "</qti-test-part>",
            &format!("{}</qti-test-part>", beside("S2", "I2")),
        )
        .into_bytes();
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    assert_eq!(attempt.item().await.json()["number"], 1);
    let awaited = attempt.move_from("I1", "next").await;
    assert_eq!(awaited.status, StatusCode::OK, "{}", awaited.text());
    assert_eq!(presented(&attempt, Some("I1")).await["position"], "Q1");
    let stage = attempt.item().await.json();
    assert_eq!(
        (
            &stage["number"],
            &stage["moves"]["items"],
            &stage["moves"]["first_number"],
            stage.get("test_part_last_number")
        ),
        (&json!(3), &json!(["I1", "I2", "Q1"]), &json!(1), None)
    );
    assert_eq!(attempt.move_to("Q1", "I2").await.json()["number"], 2);

    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let reviewed = review["items"].as_array().expect("the review holds items");
    let reviewed: Vec<_> = reviewed
        .iter()
        .map(|item| (&item["item"], &item["number"]))
        .collect();
    assert_eq!(
        reviewed,
        [
            (&json!("I1"), &json!(1)),
            (&json!("I2"), &json!(2)),
            (&json!("Q1"), &json!(3))
        ]
    );
}

/// kernel/adaptive-delivery#Answer reported before its submission
#[tokio::test]
async fn an_answer_left_unsubmitted_reaches_the_engine_with_its_score_and_may_change_after() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    let mut files = adaptive_package(&[section]);
    let (_, test) = files
        .iter_mut()
        .find(|(path, _)| path == "test.xml")
        .expect("the package holds its test");
    let written = String::from_utf8(std::mem::take(test)).expect("the test is text");
    *test = written
        .replace(
            r#"navigation-mode="linear""#,
            r#"navigation-mode="nonlinear""#,
        )
        .into_bytes();
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let right = attempt.save("Q1", "save-right", 0, "ChoiceB").await;
    assert_eq!(right.status, StatusCode::OK, "{}", right.text());
    let moved = attempt.move_from("Q1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());

    let submissions = engine.received_until(Operation::SubmitResults, 1).await;
    let told = &submissions[0].body["assessmentResult"]["itemResult"][0];
    let outcomes = told["outcomeVariables"].as_array();
    let score = outcomes
        .into_iter()
        .flatten()
        .find(|outcome| outcome["identifier"] == "SCORE")
        .map(|outcome| &outcome["value"]);
    assert_eq!(
        (&told["identifier"], &told["sessionStatus"], score),
        (
            &json!("Q1"),
            &json!("final"),
            Some(&json!([{ "value": "1" }]))
        ),
        "{told}"
    );

    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let back = attempt.move_to("Q2", "Q1").await;
    assert_eq!(back.status, StatusCode::OK, "{}", back.text());
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let wrong = attempt.save("Q1", "save-wrong", 1, "ChoiceA").await;
    assert_eq!(wrong.status, StatusCode::OK, "{}", wrong.text());
}

/// The test of interpretation INT-115 of the conformance suite.
/// kernel/adaptive-delivery#Second stage reported
#[tokio::test]
async fn a_stage_is_reported_without_the_items_beside_it_the_test_or_a_context() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3", "Q4", "Q5"];
    let stages = [&pool[..1], &pool[1..2], &pool[2..]];
    let settings = SectionSettings {
        stages: stages
            .iter()
            .map(|stage| stage.iter().map(|item| (*item).to_owned()).collect())
            .collect(),
        ..two_stages(&pool)
    };
    let section = AdaptiveSection {
        settings: Some(settings),
        ..adaptive_section("S1", engine.url().as_str(), &pool)
    };
    let attempt = adaptive_attempt(&[&engine], &[section], None).await;
    for (left, item) in [(None, "Q1"), (Some("Q1"), "Q2")] {
        assert_eq!(presented(&attempt, left).await["position"], item);
        answer_and_move(&attempt, item).await;
    }
    let submissions = engine.received_until(Operation::SubmitResults, 2).await;
    let report = submissions[1].body["assessmentResult"]
        .as_object()
        .expect("the results are an object");
    assert_eq!(report.keys().collect::<Vec<_>>(), ["itemResult"]);
    let items: Vec<_> = report["itemResult"]
        .as_array()
        .expect("the item results are an array")
        .iter()
        .map(|item| &item["identifier"])
        .collect();
    assert_eq!(items, ["Q2"]);
}

/// kernel/adaptive-delivery#PNP document sent to the engine
#[tokio::test]
async fn an_attempt_with_a_pnp_document_sends_it_when_it_creates_its_engine_session() {
    let engine = TestCatEngine::start().await;
    let document = "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\"/>";
    let sections = [adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"])];
    let attempt = adaptive_attempt(&[&engine], &sections, Some(document)).await;
    presented(&attempt, None).await;
    let created = engine.received_for(Operation::CreateSession);
    assert_eq!(created.len(), 1);
    assert_eq!(
        created[0].body["personalNeedsAndPreferences"],
        json!(BASE64.encode(document))
    );
}

/// kernel/candidate-session#Version after a stage arrives
/// kernel/adaptive-delivery#Stages of one item each
#[tokio::test]
async fn each_stage_is_asked_for_as_soon_as_the_candidate_moves_on() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3", "Q4", "Q5"];
    let mut section = adaptive_section("S1", engine.url().as_str(), &pool);
    section.settings = Some(SectionSettings {
        stages: pool.iter().map(|item| vec![(*item).to_owned()]).collect(),
        ..two_stages(&pool)
    });
    let attempt = adaptive_attempt(&[&engine], &[section], None).await;
    presented(&attempt, None).await;
    let mut waited = Duration::ZERO;
    for (item, next) in pool.iter().zip(&pool[1..]) {
        let moved = answer_and_move(&attempt, item).await;
        assert_eq!(moved["awaiting_stage"], true, "{moved}");
        let left = Instant::now();
        let arrived = attempt
            .follow(moved["version"].as_i64(), WAIT_SECONDS)
            .await;
        waited += left.elapsed();
        assert_eq!(arrived["position"], *next);
    }
    // Four looks of the worker, one a second, would take 3 s or more.
    assert!(
        waited < Duration::from_secs(2),
        "the four stages took {waited:?}"
    );
}

/// kernel/candidate-session#Reason after a stage arrives
#[tokio::test]
async fn a_waiting_request_returns_with_the_next_item_when_the_held_stage_is_answered() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.hold(Operation::SubmitResults);
    let tenant = Tenant::logging_statements_with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let (attempt, moved) = awaiting_second_stage_of(tenant, &engine, section).await;
    assert_eq!(moved["awaiting_stage"], true);
    let version = moved["version"].as_i64().expect("a version");
    let pending = attempt.item().await;
    assert_eq!(pending.status, StatusCode::CONFLICT);
    assert_eq!(pending.code(), "awaiting_stage");
    engine.received_until(Operation::SubmitResults, 1).await;
    let reads = attempt
        .tenant
        .statements_once(|_| true)
        .await
        .iter()
        .filter(|statement| reads_attempt_state(statement))
        .count();

    let waited = Instant::now();
    let (arrived, ()) = tokio::join!(attempt.follow(Some(version), WAIT_SECONDS), async {
        // The stage is released only once the request has read the state it
        // then waits on.
        attempt.state_read(reads + 1).await;
        engine.release(Operation::SubmitResults);
    });
    assert!(
        waited.elapsed() < Duration::from_secs(WAIT_SECONDS),
        "the stage ended the wait"
    );
    assert_eq!(
        (
            &arrived["version"],
            &arrived["position"],
            &arrived["awaiting_stage"]
        ),
        (&json!(version + 1), &json!("Q2"), &json!(false))
    );
    assert_eq!(arrived["position_change"], "moved", "no time limit elapsed");
}

/// kernel/candidate-session#Attempt completed at the end while a stage is awaited
#[tokio::test]
async fn an_attempt_completed_while_it_awaits_a_stage_reports_why() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2"]);
    engine.hold(Operation::SubmitResults);
    let (attempt, moved) = awaiting_second_stage(&engine, section).await;
    assert!(moved.get("position").is_none(), "{moved}");
    let changed = attempt
        .tenant
        .client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": "2099-01-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    end_now(&attempt.tenant.database(), &attempt.delivery).await;
    let ended = attempt.follow(None, 0).await;
    assert_eq!(
        (&ended["state"], &ended["position_change"]),
        (&json!("completed"), &json!("delivery_ended"))
    );
}

/// kernel/attempts#Suspension while a stage is awaited
#[tokio::test]
async fn an_attempt_suspended_while_it_awaits_a_stage_continues_at_the_stage_once_resumed() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.hold(Operation::SubmitResults);
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let client = &attempt.tenant.client;
    let suspended = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    assert_eq!(suspended.json()["state"], "suspended");
    let waiting = attempt.follow(None, 0).await;
    assert_eq!(
        (&waiting["state"], &waiting["awaiting_stage"]),
        (&json!("suspended"), &json!(true))
    );
    let late = attempt
        .save_responses("Q1", "late", 2, &choice("ChoiceB"))
        .await;
    assert_eq!(late.code(), "attempt_suspended", "{}", late.text());
    let version = waiting["version"].as_i64().expect("a version");
    engine.release(Operation::SubmitResults);
    let arrived = attempt.follow(Some(version), WAIT_SECONDS).await;
    assert_eq!(
        (
            &arrived["state"],
            &arrived["awaiting_stage"],
            &arrived["position"]
        ),
        (&json!("suspended"), &json!(false), &json!("Q2")),
        "the stage arrived, and the attempt stays suspended"
    );
    let refused = attempt.item().await;
    assert_eq!(refused.code(), "attempt_suspended");
    let resumed = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    let next = attempt.follow(None, 0).await;
    assert_eq!(
        (&next["state"], &next["position"]),
        (&json!("in_progress"), &json!("Q2"))
    );
}

/// An attempt suspended and resumed while it awaits a stage awaits it
/// again once resumed.
#[tokio::test]
async fn an_attempt_resumed_before_the_stage_arrives_awaits_it_again() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2", "Q3"];
    let section = adaptive_section("S1", engine.url().as_str(), &pool);
    engine.hold(Operation::SubmitResults);
    let (attempt, _) = awaiting_second_stage(&engine, section).await;
    let client = &attempt.tenant.client;
    assert_eq!(
        intervene(client, &attempt.id, "suspension", None)
            .await
            .status,
        StatusCode::OK
    );
    let resumed = intervene(client, &attempt.id, "resumption", None).await;
    assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
    let waiting = attempt.follow(None, 0).await;
    assert_eq!(
        (
            &waiting["state"],
            &waiting["awaiting_stage"],
            waiting.get("position")
        ),
        (&json!("in_progress"), &json!(true), None)
    );
    engine.release(Operation::SubmitResults);
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    assert_eq!(
        engine.received_for(Operation::SubmitResults).len(),
        1,
        "the call was sent once"
    );
}

/// The test of interpretation INT-069 of the conformance suite.
/// kernel/candidate-session#Last section of a test ended by its engine, or cut short
///
/// The test outcomes the engine returns with its last stage are those of
/// the attempt's result, and the engine, having ended the session, is sent
/// no End Session.
#[tokio::test]
async fn the_result_of_a_completed_attempt_holds_the_outcomes_the_engine_returned() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2"];
    let sections = [adaptive_section("S1", engine.url().as_str(), &pool)];
    let attempt = adaptive_attempt(&[&engine], &sections, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    answer_and_move(&attempt, "Q2").await;

    let completed = poll(
        async || attempt.follow(None, 0).await,
        |state| state["state"] == "completed",
    )
    .await;
    assert_eq!(
        (&completed["state"], &completed["position_change"]),
        (&json!("completed"), &json!("section_ended"))
    );
    // End Session would have been queued with the completion.
    assert_eq!(queued_end_sessions(&attempt.tenant.database()).await, 0);
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    assert_eq!(
        result.json()["test_outcomes"]["THETA"],
        json!({ "base": { "float": 0.4 } })
    );
    assert_eq!(
        engine.received_for(Operation::EndSession),
        Vec::<Received>::new(),
        "the engine ended the session with its last stage"
    );
}

/// kernel/adaptive-delivery#Outcome of an item in the result
#[tokio::test]
async fn an_outcome_the_engine_returned_for_an_item_is_in_the_result_and_not_in_the_review() {
    let engine = TestCatEngine::start().await;
    let pool = ["Q1", "Q2"];
    let exposure = json!({
        "identifier": "EXPOSURE",
        "cardinality": "single",
        "baseType": "float",
        "value": [{ "value": "0.2" }],
    });
    let mut section = adaptive_section("S1", engine.url().as_str(), &pool);
    section.settings = Some(SectionSettings {
        item_outcomes: BTreeMap::from([("Q1".to_owned(), vec![exposure])]),
        ..two_stages(&pool)
    });
    let mut files = adaptive_package(&[section]);
    for (path, content) in &mut files {
        if path == "test.xml" {
            let test = String::from_utf8(std::mem::take(content)).expect("the test is text");
            *content = test
                .replace(
                    "<qti-assessment-section ",
                    r#"<qti-item-session-control show-solution="true"/><qti-assessment-section "#,
                )
                .into_bytes();
        }
    }
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    assert_eq!(attempt.end().await.status, StatusCode::OK);

    let client = &attempt.tenant.client;
    let result = client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    assert_eq!(result.status, StatusCode::OK, "{}", result.text());
    assert_eq!(
        result.json()["items"][0]["outcomes"]["EXPOSURE"],
        json!({ "base": { "float": 0.2 } }),
        "{}",
        result.text()
    );
    let updated = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "review_policy": "responses_and_solutions" }),
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text());
    let review = attempt
        .get(
            &format!("/v1/attempts/{}/review", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.text());
    let shown = review.json()["items"][0]["outcomes"].clone();
    assert!(
        shown.get("SCORE").is_some() && shown.get("EXPOSURE").is_none(),
        "{shown}"
    );
}

/// kernel/candidate-session#Default chosen before a stage arrives
#[tokio::test]
async fn a_default_the_candidate_saved_stays_an_answer_as_a_stage_arrives() {
    let engine = TestCatEngine::start().await;
    let section = adaptive_section("S1", engine.url().as_str(), &["Q1", "Q2", "Q3"]);
    let mut files = adaptive_package(&[section]);
    for (path, content) in &mut files {
        if path == "items/Q1.xml" {
            let item = String::from_utf8(std::mem::take(content)).expect("the item is text");
            *content = item
                .replace(
                    "<qti-correct-response>",
                    "<qti-default-value><qti-value>ChoiceB</qti-value></qti-default-value><qti-correct-response>",
                )
                .into_bytes();
        }
    }
    let tenant = Tenant::with_variables(&SCOPES, &CAT_ENGINE_VARIABLES).await;
    let attempt = adaptive_attempt_of_package(tenant, &[&engine], &files, None).await;
    assert_eq!(presented(&attempt, None).await["position"], "Q1");
    answer_and_move(&attempt, "Q1").await;
    assert_eq!(presented(&attempt, Some("Q1")).await["position"], "Q2");
    let path = format!("/v1/attempts/{}", attempt.id);
    let observed = attempt.tenant.client.get(&path).await.json();
    assert_eq!(observed["items_responded"], 1, "{observed}");
}
