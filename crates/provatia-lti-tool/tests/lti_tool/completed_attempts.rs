//! Launches by a learner who has completed an attempt.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use provatia_kernel_client::DeliveryId;
use provatia_lti_tool::binding::Binding;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::links::{self, Link};
use provatia_lti_tool::score_publication;
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};
use provatia_test_learning_platform::{Browser, LaunchRequest, Page, Role};

use crate::support::{
    ResultStatus, StandInKernel, UNUSED_CREDENTIAL, kernel, kernel_answering, stop,
};

/// A tool on `kernel` with its learning platform registered, and that
/// registration, whose links `link-1` and `link-2` are bound to one delivery.
async fn with_two_links(kernel: &StandInKernel) -> (Installation, RegistrationId) {
    let tool = Installation::start(kernel.url().as_str()).await;
    let registration_id = tool.register_platform(UNUSED_CREDENTIAL).await;
    let binding = Binding {
        delivery: DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
        attempt_limit: None,
    };
    for resource_link_id in ["link-1", "link-2"] {
        let link = Link {
            registration_id,
            deployment_id: DEPLOYMENT_ID,
            resource_link_id,
        };
        links::insert(&tool.database.pool, &link, &binding, None)
            .await
            .expect("a bound link");
    }
    (tool, registration_id)
}

/// What a learner sees who launches `link`, which has a line item.
async fn launched(tool: &Installation, link: &str) -> Page {
    let request = LaunchRequest {
        line_item: true,
        ..LaunchRequest::of("learner-1", link, Role::Learner)
    };
    Browser::new()
        .open(tool.platform.launch_url(&request))
        .await
        .expect("a page")
}

/// The line items for which a score waits.
async fn line_items_scored(tool: &Installation) -> Vec<String> {
    sqlx::query_scalar("SELECT line_item FROM pending_scores ORDER BY line_item")
        .fetch_all(&tool.database.pool)
        .await
        .expect("the scores that wait")
}

/// As where the registration was removed and made anew, or the tool restored
/// from a backup.
///
/// lti/score-publication#Completed attempt that the tool does not hold
#[tokio::test]
async fn a_completed_attempt_that_the_tool_does_not_hold_gives_its_line_item_a_score() {
    let kernel = kernel(StatusCode::OK, 1.0, 1.0).await;
    let (tool, _) = with_two_links(&kernel).await;
    let page = launched(&tool, "link-1").await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let line_item = tool.platform.line_item_url("link-1").to_string();
    assert_eq!(line_items_scored(&tool).await, [line_item]);
}

/// lti/score-publication#Result refused to a launch
#[tokio::test]
async fn a_result_refused_to_a_launch_is_asked_for_again_once_the_launch_is_settled() {
    let status = ResultStatus::new(Mutex::new(StatusCode::OK));
    let kernel = kernel_answering(Arc::clone(&status), "final", 1.0, 1.0, Vec::new()).await;
    let (tool, registration_id) = with_two_links(&kernel).await;
    launched(&tool, "link-1").await;
    let answer_with = |answer| *status.lock().unwrap_or_else(PoisonError::into_inner) = answer;
    answer_with(StatusCode::FORBIDDEN);
    let refused = launched(&tool, "link-2").await;
    assert_eq!(refused.status, StatusCode::BAD_GATEWAY, "{}", refused.body);

    answer_with(StatusCode::OK);
    for later in [
        "UPDATE launch_starts SET started_at = now() - interval '61 minutes'",
        "INSERT INTO event_positions SELECT registration_id, '1' FROM registrations",
    ] {
        sqlx::query(later)
            .execute(&tool.database.pool)
            .await
            .expect("an hour, and a read of the event log");
    }
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let follower = tokio::spawn(score_publication::follow(state, registration_id));
    let scores = tool.platform.wait_for_scores("link-2", 1);
    let published = tokio::time::timeout(Duration::from_secs(10), scores).await;
    stop(follower).await;
    published.expect("a score for the line item of the refused launch");
}

/// lti/launches#Test without a score
#[tokio::test]
async fn a_test_that_gives_the_gradebook_no_score_is_taken_again_without_a_word_of_it() {
    for (maximum, tells) in [(1.0, true), (0.0, false)] {
        let kernel = kernel(StatusCode::OK, 1.0, maximum).await;
        let (tool, _) = with_two_links(&kernel).await;
        let page = launched(&tool, "link-1").await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        assert_eq!(page.body.contains("gradebook"), tells, "{}", page.body);
    }
}
