//! Deep linking into the tenant of `PROVATIA_CREDENTIAL`, and launches of
//! the links it creates.

use provatia_kernel_client::{DeliveryId, ReviewPolicy};
use provatia_lti_tool_testing::{DeepLinking, Installation};
use provatia_service_testing::http_client;
use provatia_test_learning_platform::CreatedLink;
use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;

use crate::support::{
    answer_and_end, attempt_of, deep_link, kernel, launch_learner, launch_of, registered_tool,
};

/// The delivery and attempt limit the tool bound `link` to at its first
/// launch.
async fn binding(tool: &Installation, link: &CreatedLink) -> (DeliveryId, Option<i32>) {
    let (delivery, limit): (String, Option<i32>) =
        sqlx::query_as("SELECT delivery_id, attempt_limit FROM links WHERE resource_link_id = $1")
            .bind(&link.id)
            .fetch_one(&tool.database.pool)
            .await
            .expect("a bound link");
    (DeliveryId::from(delivery), limit)
}

/// lti/deep-linking#Delivery created from a test by an instructor
#[tokio::test]
async fn a_delivery_created_from_a_test_is_returned_as_a_link_learners_launch() {
    let (tool, _) = registered_tool().await;
    let test = provatia_kernel_testing::planets_test().await;
    let link = deep_link(
        &tool,
        &[
            ("test", &test),
            ("review_policy", "responses"),
            ("attempt_limit", "2"),
        ],
    )
    .await;
    assert_eq!(
        (link.title.as_deref(), link.score_maximum),
        (Some("Planets"), Some(3.0))
    );
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    let (_, state) = attempt_of(&token).await;
    assert_eq!(state, "in_progress");
    let (delivery, limit) = binding(&tool, &link).await;
    assert_eq!(limit, Some(2));
    let delivery = kernel()
        .get_delivery(&delivery)
        .await
        .expect("the delivery");
    assert_eq!(delivery.test.as_str(), test);
    assert_eq!(delivery.review_policy, ReviewPolicy::Responses);
}

/// The tool stops after the kernel created the delivery and before it stored
/// the choice, which is then posted again.
///
/// lti/deep-linking#Choice posted twice
#[tokio::test]
async fn a_choice_of_a_test_posted_again_after_a_stop_creates_no_other_delivery() {
    let (tool, _) = registered_tool().await;
    let pool = &tool.database.pool;
    let test = provatia_kernel_testing::planets_test().await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    for _ in 0..2 {
        // No request stops the tool between the kernel's answer and the store.
        sqlx::query("UPDATE deep_linking_sessions SET deep_link_id = NULL")
            .execute(pool)
            .await
            .expect("the choice is not stored");
        let answer = deep_linking
            .choose(&[("test", &test), ("review_policy", "none")])
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    }
    let deliveries: i64 = sqlx::query_scalar("SELECT count(DISTINCT delivery_id) FROM deep_links")
        .fetch_one(pool)
        .await
        .expect("the deliveries");
    assert_eq!(deliveries, 1);
}

/// The kernel's answer to the first choice is lost, and the instructor
/// chooses otherwise.
///
/// lti/deep-linking#Delivery created from a test by an instructor
#[tokio::test]
async fn another_choice_after_one_that_was_not_stored_is_taken() {
    let (tool, _) = registered_tool().await;
    let test = provatia_kernel_testing::planets_test().await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    for policy in ["none", "responses"] {
        // No request loses the kernel's answer to the tool.
        sqlx::query("UPDATE deep_linking_sessions SET deep_link_id = NULL")
            .execute(&tool.database.pool)
            .await
            .expect("no choice is stored");
        let answer = deep_linking
            .choose(&[("test", &test), ("review_policy", policy)])
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{policy}: {}", answer.body);
    }
}

/// lti/deep-linking#No attempt limit chosen
#[tokio::test]
async fn a_learner_of_a_link_without_an_attempt_limit_starts_a_fourth_attempt() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "")]).await;
    let launch = launch_of(&link, "learner-1");
    let mut attempts = Vec::new();
    for _ in 0..3 {
        let token = launch_learner(&tool.platform, &launch).await;
        attempts.push(attempt_of(&token).await.0);
        answer_and_end(&token).await;
    }
    let token = launch_learner(&tool.platform, &launch).await;
    let (fourth, state) = attempt_of(&token).await;
    assert_eq!(state, "in_progress");
    assert_eq!(binding(&tool, &link).await.1, None);
    assert!(!attempts.contains(&fourth), "{fourth} in {attempts:?}");
}

#[tokio::test]
async fn the_pickers_stylesheets_are_served_from_the_player_bundle_and_the_tool() {
    let (tool, _) = registered_tool().await;
    let picker = DeepLinking::open(&tool.platform).await.picker.body;
    let stylesheets: Vec<&str> = picker
        .split("<link rel=\"stylesheet\" href=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(href, _)| href))
        .collect();
    assert_eq!(stylesheets.len(), 2, "{picker}");
    for stylesheet in stylesheets {
        let answer = http_client()
            .get(stylesheet)
            .send()
            .await
            .expect("a stylesheet");
        assert_eq!(answer.status(), StatusCode::OK, "{stylesheet}");
        let media_type = answer
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok());
        assert!(
            media_type.is_some_and(|media_type| media_type.starts_with("text/css")),
            "{stylesheet}: {media_type:?}"
        );
    }
}
