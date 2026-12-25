//! Every request the tool makes to the kernel, recorded by a proxy in front
//! of it while the tool handles a deep linking request, a learner's launch,
//! and a score's publication, and checked against `docs/kernel-api/openapi.json`.

use provatia_kernel_testing::documented::check_documented;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_lti_tool::score_publication;
use provatia_lti_tool::state::ToolState;
use provatia_lti_tool_testing::Installation;
use reqwest::Method;

use crate::support::{answer_and_end, deep_link, launch_learner_on, launch_of, recorded_scores_of};

/// lti/operations#Requests made by the tool
#[tokio::test]
async fn every_request_of_the_tool_to_the_kernel_is_to_a_documented_endpoint_with_its_credential() {
    let proxy = RecordingProxy::start().await;

    let credential = provatia_kernel_testing::credential();
    let tool = Installation::start(proxy.url().as_str()).await;
    tool.register_platform(&credential).await;
    let test = provatia_kernel_testing::planets_test().await;
    let link = deep_link(
        &tool,
        &[
            ("test", &test),
            ("review_policy", "none"),
            ("attempt_limit", "1"),
        ],
    )
    .await;
    let state = ToolState::load(tool.database.pool.clone(), tool.configuration.clone())
        .await
        .expect("the signing key");
    let publishing = tokio::spawn(score_publication::follow_each(state));
    let token = launch_learner_on(
        &tool.platform,
        &launch_of(&link, "learner-1"),
        proxy.url().as_str(),
    )
    .await;
    answer_and_end(&token).await;
    recorded_scores_of(&tool.platform, &link.id, 1).await;
    publishing.abort();

    let requests = proxy.recorded();
    check_documented(&requests, &credential);
    for (method, path) in [
        (Method::POST, "/v1/deliveries"),
        (Method::GET, "/v1/events"),
    ] {
        assert!(
            requests
                .iter()
                .any(|request| request.method == method && request.path == path),
            "no {method} {path} among {requests:?}"
        );
    }
    for suffix in ["/attempts", "/result"] {
        assert!(
            requests
                .iter()
                .any(|request| request.path.ends_with(suffix)),
            "no request for {suffix} among {requests:?}"
        );
    }
}
