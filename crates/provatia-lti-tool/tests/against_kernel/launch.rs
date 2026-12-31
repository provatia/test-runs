//! Launches into the planets test, which start or resume an attempt, ask a
//! learner who has completed one, or show the latest completed one once no
//! other may be taken.

use provatia_kernel_client::{AttemptId, AttemptQuery, DeliveryId};
use provatia_lti_tool_testing::Installation;
use provatia_service_testing::http_client;
use provatia_test_learning_platform::{Browser, CreatedLink};
use reqwest::{Method, StatusCode};
use serde_json::json;

use crate::support::{
    answer_and_end, attempt_of, bound_tool, deep_link, kernel, launch_again, launch_learner,
    launch_of, learner, open, player_attribute, press, registered_tool,
};

/// The number of attempts of `delivery`, every candidate's.
async fn attempts_of(delivery: &str) -> usize {
    kernel()
        .list_attempts(
            &DeliveryId::from(delivery.to_owned()),
            &AttemptQuery::default(),
        )
        .await
        .expect("the attempts")
        .data
        .len()
}

/// lti/launches#First launch
#[tokio::test]
async fn a_first_launch_of_a_link_with_an_attempt_limit_starts_an_attempt_at_its_first_item() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "2")]).await;
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    let (attempt, state) = attempt_of(&token).await;
    assert_eq!(state, "in_progress");
    // The player shows the current item.
    let item = provatia_kernel_testing::send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &attempt, "item"],
        None,
    )
    .await;
    assert_eq!(
        (&item["item"], &item["position_change"]),
        (&json!("I1"), &json!("started"))
    );
    assert_eq!(attempts_of(&delivery).await, 1);
}

/// lti/launches#Relaunch mid-attempt
#[tokio::test]
async fn a_relaunch_mid_attempt_shows_the_open_attempt_where_the_learner_left_it() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "1")]).await;
    let launch = launch_of(&link, "learner-1");
    let token = launch_learner(&tool.platform, &launch).await;
    let (attempt, _) = attempt_of(&token).await;
    provatia_kernel_testing::send_as_candidate(
        &token,
        Method::POST,
        &["v1", "attempts", &attempt, "moves"],
        Some(json!({ "save": "move-1", "from": "I1", "move": "next" })),
    )
    .await;
    let relaunched = launch_learner(&tool.platform, &launch).await;
    assert_ne!(relaunched, token, "a new candidate session token");
    let (shown, _) = attempt_of(&relaunched).await;
    assert_eq!(shown, attempt);
    // The player shows the current item.
    let item = provatia_kernel_testing::send_as_candidate(
        &relaunched,
        Method::GET,
        &["v1", "attempts", &attempt, "item"],
        None,
    )
    .await;
    assert_eq!(item["item"], "I2");
    assert_eq!(attempts_of(&delivery).await, 1);
}

/// Of two links of one delivery, the second allows fewer attempts than the
/// learner has completed.
///
/// lti/launches#Relaunch mid-attempt
#[tokio::test]
async fn an_open_attempt_is_shown_through_a_link_whose_limit_is_reached() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let [first, second] =
        ["2", "1"].map(|limit| [("delivery", delivery.as_str()), ("attempt_limit", limit)]);
    let first = launch_of(&deep_link(&tool, &first).await, "learner-1");
    let second = launch_of(&deep_link(&tool, &second).await, "learner-1");
    answer_and_end(&launch_learner(&tool.platform, &first).await).await;
    let opened = attempt_of(&launch_again(&tool.platform, &first).await).await;
    let shown = attempt_of(&launch_learner(&tool.platform, &second).await).await;
    assert_eq!(shown, opened);
    assert_eq!(shown.1, "in_progress");
}

/// lti/launches#Attempt limit reached
#[tokio::test]
async fn a_learner_who_completed_the_limit_is_shown_the_latest_completed_attempt() {
    let (tool, _) = registered_tool().await;
    let (link, delivery) = reviewed_link(&tool, "2").await;
    let launch = launch_of(&link, "learner-1");
    answer_and_end(&launch_learner(&tool.platform, &launch).await).await;
    let token = launch_again(&tool.platform, &launch).await;
    let (second, _) = attempt_of(&token).await;
    answer_and_end(&token).await;
    let token = launch_learner(&tool.platform, &launch).await;
    assert_reviews(&token, &second).await;
    assert_eq!(attempts_of(&delivery).await, 2);
}

/// Asserts that the player of the candidate session token `token` shows the
/// answers of `attempt`, which is completed.
async fn assert_reviews(token: &str, attempt: &str) {
    let shown = attempt_of(token).await;
    assert_eq!(shown, (attempt.to_owned(), "completed".to_owned()));
    // The player of a completed attempt shows its review.
    let review = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "review"],
        None,
    )
    .await;
    assert_eq!(
        (&review["attempt"], &review["review_policy"]),
        (&json!(attempt), &json!("responses"))
    );
}

/// A link of the attempt limit `limit` to a new delivery of the planets test
/// that shows a completed attempt's answers, and the delivery.
async fn reviewed_link(tool: &Installation, limit: &str) -> (CreatedLink, String) {
    let test = provatia_kernel_testing::planets_test().await;
    let choice = [
        ("test", test.as_str()),
        ("review_policy", "responses"),
        ("attempt_limit", limit),
    ];
    let link = deep_link(tool, &choice).await;
    let delivery = sqlx::query_scalar("SELECT delivery_id FROM deep_links")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the delivery");
    (link, delivery)
}

/// lti/launches#Answers seen again
/// lti/launches#Assessment closed after an attempt
#[tokio::test]
async fn a_learner_sees_their_answers_again_and_starts_no_attempt() {
    let (tool, _) = registered_tool().await;
    let (link, delivery) = reviewed_link(&tool, "").await;
    let launch = launch_of(&link, "learner-1");
    let token = launch_learner(&tool.platform, &launch).await;
    let (attempt, _) = attempt_of(&token).await;
    answer_and_end(&token).await;

    let asking = open(&tool.platform, &launch).await;
    let review = press(&asking, "review").await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.body);
    assert_reviews(player_attribute(&review.body, "token"), &attempt).await;

    kernel()
        .close_delivery(&DeliveryId::from(delivery.clone()), &delivery)
        .await
        .expect("the delivery closes");
    assert_reviews(&launch_learner(&tool.platform, &launch).await, &attempt).await;
    let refused = press(&asking, "again").await;
    assert_reviews(player_attribute(&refused.body, "token"), &attempt).await;
    assert_eq!(attempts_of(&delivery).await, 1);
}

/// lti/launches#Another attempt
/// lti/launches#Pressed again after the attempt
#[tokio::test]
async fn a_further_attempt_is_started_once_however_often_it_is_asked_for() {
    let (tool, _) = registered_tool().await;
    let (link, delivery) = reviewed_link(&tool, "").await;
    let launch = launch_of(&link, "learner-1");
    let token = launch_learner(&tool.platform, &launch).await;
    let (first, _) = attempt_of(&token).await;
    answer_and_end(&token).await;

    let asking = open(&tool.platform, &launch).await;
    let (once, twice) = tokio::join!(press(&asking, "again"), press(&asking, "again"));
    let [once, twice] = [once, twice].map(|page| player_attribute(&page.body, "token").to_owned());
    let (second, state) = attempt_of(&once).await;
    assert_eq!(attempt_of(&twice).await, (second.clone(), state.clone()));
    assert_eq!(state, "in_progress");
    assert_ne!(second, first);

    answer_and_end(&once).await;
    let after = press(&asking, "again").await;
    assert_reviews(player_attribute(&after.body, "token"), &second).await;
    assert_eq!(attempts_of(&delivery).await, 2);
}

/// lti/launches#Tool stopped after the attempt was started
#[tokio::test]
async fn a_choice_whose_attempt_was_not_recorded_starts_no_other() {
    let (tool, _) = registered_tool().await;
    let (link, delivery) = reviewed_link(&tool, "").await;
    let launch = launch_of(&link, "learner-1");
    answer_and_end(&launch_learner(&tool.platform, &launch).await).await;
    let asking = open(&tool.platform, &launch).await;
    let pool = &tool.database.pool;
    sqlx::raw_sql("ALTER TABLE attempts ADD CONSTRAINT stopped CHECK (false) NOT VALID")
        .execute(pool)
        .await
        .expect("no attempt is recorded from now on");
    let stopped = press(&asking, "again").await;
    assert_eq!(stopped.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(attempts_of(&delivery).await, 2);
    sqlx::raw_sql("ALTER TABLE attempts DROP CONSTRAINT stopped")
        .execute(pool)
        .await
        .expect("attempts are recorded again");

    let token = launch_learner(&tool.platform, &launch).await;
    let (second, _) = attempt_of(&token).await;
    answer_and_end(&token).await;
    let after = press(&asking, "again").await;
    assert_reviews(player_attribute(&after.body, "token"), &second).await;
    assert_eq!(attempts_of(&delivery).await, 2);
}

/// lti/launches#Learner erased meanwhile
#[tokio::test]
async fn a_choice_of_a_learner_erased_meanwhile_is_refused_and_starts_no_attempt() {
    let (tool, _) = registered_tool().await;
    let (link, delivery) = reviewed_link(&tool, "").await;
    let launch = launch_of(&link, "learner-1");
    let token = launch_learner(&tool.platform, &launch).await;
    let attempt = AttemptId::from(attempt_of(&token).await.0);
    answer_and_end(&token).await;
    let asking = open(&tool.platform, &launch).await;
    let candidate = kernel().get_attempt(&attempt).await.expect("the attempt");
    kernel()
        .erase_candidate(&candidate.candidate, attempt.as_str())
        .await
        .expect("the erasure");
    for button in ["review", "again"] {
        let refused = press(&asking, button).await;
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
        let again = "Open it again from the learning platform.";
        assert!(refused.body.contains(again), "{}", refused.body);
    }
    assert_eq!(attempts_of(&delivery).await, 0);
}

/// lti/launches#Page left open
#[tokio::test]
async fn a_choice_made_too_late_is_refused_and_starts_no_attempt() {
    let tool = bound_tool().await;
    answer_and_end(&launch_learner(&tool.platform, &learner()).await).await;
    let asking = open(&tool.platform, &learner()).await;
    sqlx::query("UPDATE launch_choices SET created_at = created_at - interval '11 minutes'")
        .execute(&tool.database.pool)
        .await
        .expect("eleven minutes pass");
    let refused = press(&asking, "again").await;
    assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
    assert!(
        refused
            .body
            .contains("Open it again from the learning platform."),
        "{}",
        refused.body
    );
    let started: i64 = sqlx::query_scalar("SELECT count(*) FROM attempts")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the attempts");
    assert_eq!(started, 1);
}

#[tokio::test]
async fn a_learner_launch_starts_an_attempt_and_shows_the_player() {
    let tool = bound_tool().await;
    let page = Browser::new()
        .open(tool.platform.launch_url(&learner()))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(
        player_attribute(&page.body, "base-url"),
        provatia_kernel_testing::kernel_url().as_str()
    );
    assert!(
        page.body
            .contains(r#"<meta name="google" content="notranslate">"#),
        "{}",
        page.body
    );
    let token = player_attribute(&page.body, "token");

    let session = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "candidate-session"],
        None,
    )
    .await;
    let attempt = session["attempt"].as_str().expect("an attempt");
    let state = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "state"],
        None,
    )
    .await;
    assert_eq!(state["state"], "in_progress");

    let bundle = http_client()
        .get(tool.configuration.public_urls.player.clone())
        .header("accept-encoding", "gzip, br")
        .send()
        .await
        .expect("a response");
    assert_eq!(bundle.status(), StatusCode::OK);
    assert_eq!(
        bundle.headers()["content-type"]
            .to_str()
            .expect("a media type"),
        "text/javascript; charset=utf-8"
    );
    assert_eq!(
        bundle.headers()["content-encoding"],
        "br",
        "the copy the build compressed"
    );
}

/// lti/launches#Launch by a learner
#[tokio::test]
async fn a_learner_is_offered_no_break_and_a_request_for_one_is_refused() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "1")]).await;
    let token = launch_learner(&tool.platform, &launch_of(&link, "learner-1")).await;
    let (attempt, _) = attempt_of(&token).await;

    // The player offers a break where the state holds `breaks`.
    let state = provatia_kernel_testing::send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &attempt, "state"],
        None,
    )
    .await;
    let (status, refusal) = provatia_kernel_testing::post_as_candidate(
        &token,
        &["v1", "attempts", &attempt, "break"],
        Some(json!({ "save": "break-1" })),
    )
    .await;

    assert_eq!(state["state"], "in_progress");
    assert_eq!(state.get("breaks"), None, "{state}");
    assert_eq!(
        (status, &refusal["code"]),
        (StatusCode::FORBIDDEN, &json!("breaks_not_granted"))
    );
}
