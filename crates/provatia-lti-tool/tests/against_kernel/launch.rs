//! Launches into the planets test, which start or resume an attempt, or show
//! the latest completed one once the link's attempt limit is reached.

use provatia_kernel_client::{AttemptQuery, DeliveryId};
use provatia_service_testing::http_client;
use provatia_test_learning_platform::Browser;
use reqwest::{Method, StatusCode};
use serde_json::json;

use crate::support::{
    answer_and_end, attempt_of, bound_tool, deep_link, kernel, launch_learner, launch_of, learner,
    player_attribute, registered_tool,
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
    let opened = attempt_of(&launch_learner(&tool.platform, &first).await).await;
    let shown = attempt_of(&launch_learner(&tool.platform, &second).await).await;
    assert_eq!(shown, opened);
    assert_eq!(shown.1, "in_progress");
}

/// lti/launches#Attempt limit reached
#[tokio::test]
async fn a_learner_who_completed_the_limit_is_shown_the_latest_completed_attempt() {
    let (tool, _) = registered_tool().await;
    let delivery = provatia_kernel_testing::deliver_planets().await;
    let link = deep_link(&tool, &[("delivery", &delivery), ("attempt_limit", "2")]).await;
    let launch = launch_of(&link, "learner-1");
    let mut completed = Vec::new();
    for _ in 0..2 {
        let token = launch_learner(&tool.platform, &launch).await;
        completed.push(attempt_of(&token).await.0);
        answer_and_end(&token).await;
    }
    let token = launch_learner(&tool.platform, &launch).await;
    let (shown, state) = attempt_of(&token).await;
    assert_eq!(
        (shown.as_str(), state.as_str()),
        (completed[1].as_str(), "completed")
    );
    // The player of a completed attempt shows its review.
    let review = provatia_kernel_testing::send_as_candidate(
        &token,
        Method::GET,
        &["v1", "attempts", &shown, "review"],
        None,
    )
    .await;
    assert_eq!(
        (&review["attempt"], &review["state"]),
        (&json!(completed[1]), &json!("completed"))
    );
    assert_eq!(attempts_of(&delivery).await, 2);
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
