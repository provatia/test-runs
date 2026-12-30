//! The scores of completed attempts, published to the learning platform.

use std::time::Duration;

use provatia_kernel_testing::{IssuedCredential, reinstate, suspend};
use provatia_lti_tool::score_publication;
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::LogCapture;
use provatia_test_learning_platform::LaunchRequest;
use serde_json::{Value, json};

use crate::support::{
    answer_and_end, answer_with_and_end, attempt_of, bound_tool, complete_attempt, deep_link,
    launch_again, launch_learner, launch_of, learner, open, recorded_scores, recorded_scores_of,
    registered_tool,
};

/// The scopes of the tool's API credential, and that of importing a test.
const SCOPES: [&str; 8] = [
    "content:read",
    "content:write",
    "deliveries:read",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "events:read",
    "results:read",
];

/// lti/launches#Finished quiz opened again
/// lti/launches#Score to be replaced
#[tokio::test]
async fn a_finished_quiz_opened_again_leaves_its_score_in_the_gradebook() {
    let tool = bound_tool().await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    complete_attempt(&tool.platform, "learner-1").await;
    recorded_scores(&tool.platform, 1).await;
    for line_item in [true, false] {
        let launch = LaunchRequest {
            line_item,
            ..learner()
        };
        let page = open(&tool.platform, &launch).await.body;
        assert!(
            page.contains("<p>You have completed this once.</p>"),
            "{page}"
        );
        let replaces = page.contains("the new score replaces the one in the gradebook");
        assert_eq!(replaces, line_item, "{page}");
    }
    // Its score follows any that the launches had published.
    complete_attempt(&tool.platform, "learner-2").await;
    let recorded = recorded_scores(&tool.platform, 2).await;
    let given: Vec<(&Value, &Value)> = recorded
        .iter()
        .map(|score| (&score["userId"], &score["scoreGiven"]))
        .collect();
    let [first, second] = [json!("learner-1"), json!("learner-2")];
    assert_eq!(given, [(&first, &json!(1.0)), (&second, &json!(1.0))]);
    let attempts: i64 = sqlx::query_scalar("SELECT count(*) FROM attempts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the attempts");
    assert_eq!(attempts, 2);
    publishing.abort();
}

/// lti/score-publication#Machine-scored attempt completes
#[tokio::test]
async fn the_score_of_an_attempt_is_published_to_the_line_item_deep_linking_created() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    assert_eq!(link.score_maximum, Some(3.0));
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    answer_and_end(&token).await;
    let recorded = recorded_scores_of(&tool.platform, &link.id, 1).await;
    let [score] = recorded.as_slice() else {
        panic!("one score, not {recorded:?}");
    };
    let mut score = score.clone();
    for time in ["timestamp", "submission"] {
        score.as_object_mut().expect("a score").remove(time);
    }
    assert_eq!(
        score,
        json!({
            "userId": "learner-1",
            "scoreGiven": 1.0,
            "scoreMaximum": 3.0,
            "activityProgress": "Completed",
            "gradingProgress": "FullyGraded",
        })
    );
    publishing.abort();
}

/// lti/score-publication#Score that waits through a suspension
#[tokio::test]
async fn the_score_of_an_attempt_waits_for_the_reinstatement_of_its_suspended_tenant() {
    let logs = LogCapture::start();
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let delivery = provatia_kernel_testing::deliver_planets_in(&credential.secret).await;
    let tool = Installation::start(provatia_kernel_testing::kernel_url().as_str()).await;
    tool.register_platform(&credential.secret).await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    answer_and_end(&token).await;
    suspend(&credential.tenant).await;

    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let issuer = tool.platform.issuer();
    let told = logs
        .record(|record| record["issuer"] == issuer.as_str())
        .await;
    assert_eq!(told["level"], "info", "{told}");
    reinstate(&credential.tenant).await;

    recorded_scores_of(&tool.platform, &link.id, 1).await;
    publishing.abort();
}

/// lti/score-publication#Result revised after rescoring
#[tokio::test]
async fn a_result_a_rescoring_revises_is_published_again() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    answer_and_end(&token).await;
    recorded_scores_of(&tool.platform, &link.id, 1).await;

    provatia_kernel_testing::rescore_planets(&delivery, "ChoiceA").await;
    let recorded = recorded_scores_of(&tool.platform, &link.id, 2).await;
    let given: Vec<(&Value, &Value)> = recorded
        .iter()
        .map(|score| (&score["scoreGiven"], &score["gradingProgress"]))
        .collect();
    assert_eq!(
        given,
        [
            (&json!(1.0), &json!("FullyGraded")),
            (&json!(0.0), &json!("FullyGraded"))
        ]
    );
    assert_eq!(recorded[0]["submission"], recorded[1]["submission"]);
    publishing.abort();
}

/// A teacher deletes an activity and adds it again with the same delivery, or
/// places it twice: the learner, who has completed an attempt, is asked at
/// each launch of either link, and chooses nothing.
///
/// lti/launches#Launch through a second link
/// lti/score-publication#Completed attempt launched through a new link
/// lti/score-publication#Launches through two links in turn
/// lti/score-publication#Result revised after launches through two links
#[tokio::test]
async fn the_line_items_of_two_links_each_receive_the_score_once_and_its_revision() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let choice = [("delivery", delivery.as_str()), ("attempt_limit", "2")];
    let first = deep_link(&tool, &choice).await;
    let second = deep_link(&tool, &choice).await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let token = launch_learner(&tool.platform, &launch_of(&first, "learner-1")).await;
    answer_and_end(&token).await;
    recorded_scores_of(&tool.platform, &first.id, 1).await;

    for link in [&second, &first, &second, &first] {
        open(&tool.platform, &launch_of(link, "learner-1")).await;
    }
    // Its event ends the wait of the read under way, after which the scores
    // that wait are published.
    let token = launch_learner(&tool.platform, &launch_of(&first, "learner-2")).await;
    answer_and_end(&token).await;
    recorded_scores_of(&tool.platform, &first.id, 2).await;
    recorded_scores_of(&tool.platform, &second.id, 1).await;

    provatia_kernel_testing::rescore_planets(&delivery, "ChoiceA").await;
    recorded_scores_of(&tool.platform, &first.id, 4).await;
    recorded_scores_of(&tool.platform, &second.id, 2).await;
    let given_to = |link: &str| -> Vec<Value> {
        tool.platform
            .scores(link)
            .iter()
            .filter(|score| score["userId"] == "learner-1")
            .map(|score| score["scoreGiven"].clone())
            .collect()
    };
    assert_eq!(given_to(&first.id), [json!(1.0), json!(0.0)]);
    assert_eq!(given_to(&second.id), [json!(1.0), json!(0.0)]);
    publishing.abort();
}

/// The first attempt answers with what the rescoring makes correct, and the
/// second with neither, so that only the first gains a point.
///
/// lti/score-publication#Earlier attempt rescored after a later one was scored
#[tokio::test]
async fn the_gradebook_keeps_the_score_of_the_latest_attempt_after_a_rescoring() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let launch = launch_of(&link, "learner-1");
    let first = launch_learner(&tool.platform, &launch).await;
    answer_with_and_end(&first, "ChoiceA").await;
    recorded_scores_of(&tool.platform, &link.id, 1).await;
    let second = launch_again(&tool.platform, &launch).await;
    answer_with_and_end(&second, "ChoiceC").await;
    recorded_scores_of(&tool.platform, &link.id, 2).await;

    provatia_kernel_testing::rescore_planets(&delivery, "ChoiceA").await;
    provatia_kernel_testing::wait_for_revision(&attempt_of(&first).await.0).await;
    // Its score follows those of the rescoring, which come before it in the
    // event log.
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-2")).await;
    answer_and_end(&token).await;
    let given = async || {
        loop {
            let scores = tool.platform.scores(&link.id);
            if scores.iter().any(|score| score["userId"] == "learner-2") {
                return scores;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let scores = tokio::time::timeout(Duration::from_secs(30), given())
        .await
        .expect("the score of the other learner");
    let of_first = scores.iter().filter(|score| score["userId"] == "learner-1");
    let given: Vec<&Value> = of_first.map(|score| &score["scoreGiven"]).collect();
    assert!(given.iter().all(|score| **score == json!(0.0)), "{given:?}");
    publishing.abort();
}

#[tokio::test]
async fn the_learning_platform_records_the_score_of_a_completed_attempt_once_across_a_restart() {
    let tool = bound_tool().await;
    let state = async || {
        ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
            .await
            .expect("the signing key")
    };
    let publishing = tokio::spawn(score_publication::follow_each(state().await));
    complete_attempt(&tool.platform, "learner-1").await;
    let recorded = recorded_scores(&tool.platform, 1).await;
    let [score] = recorded.as_slice() else {
        panic!("one score, not {recorded:?}");
    };
    assert!(
        score["timestamp"]
            .as_str()
            .is_some_and(|time| time.ends_with('Z')),
        "{score}"
    );
    let mut score = score.clone();
    for time in ["timestamp", "submission"] {
        score.as_object_mut().expect("a score").remove(time);
    }
    assert_eq!(
        score,
        json!({
            "userId": "learner-1",
            "scoreGiven": 1.0,
            "scoreMaximum": 3.0,
            "activityProgress": "Completed",
            "gradingProgress": "FullyGraded",
        })
    );

    publishing.abort();
    let restarted = tokio::spawn(score_publication::follow_each(state().await));
    complete_attempt(&tool.platform, "learner-2").await;
    let recorded = recorded_scores(&tool.platform, 2).await;
    let users: Vec<&str> = recorded
        .iter()
        .map(|score| score["userId"].as_str().expect("a user"))
        .collect();
    assert_eq!(users, ["learner-1", "learner-2"]);
    restarted.abort();
}
