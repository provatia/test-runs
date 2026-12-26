//! An examination of the planets test held through a proxy that records every
//! request the assessment platform sends the kernel: an import, a publication,
//! an entry admitted to an attempt the candidate takes, which its completion
//! completes; each request checked against `docs/kernel-api/openapi.json` and
//! the organisation's API credential. `scripts/test-with-kernel.sh` tells the
//! platform neither the kernel's database, which refuses the platform's role,
//! nor its object store.

use provatia_kernel_testing::documented::check_documented;
use provatia_kernel_testing::recording::RecordingProxy;
use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::support::Published;

/// platform/organisations#Kernel database unreachable from the assessment platform
#[tokio::test]
async fn an_examination_reaches_the_kernel_through_its_documented_api_alone() {
    let proxy = RecordingProxy::start().await;
    let published = Published::through(
        proxy.url().as_str(),
        &provatia_service_testing::content::files(),
        1,
    )
    .await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());

    let access: Value = published.start(&entry_token).await.json();
    let token = access["candidate_session_token"]
        .as_str()
        .expect("a candidate session token");
    let attempt = access["attempt"].as_str().expect("an attempt");
    let item = provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "attempts", attempt, "item"],
        None,
    )
    .await;
    assert_eq!(
        (item["attempt"].as_str(), item["state"].as_str()),
        (Some(attempt), Some("in_progress")),
        "{item}"
    );
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "end"],
        None,
    )
    .await;
    published.completed(1).await;

    let requests = proxy.recorded();
    check_documented(&requests, &published.api_credential);
    for (method, path) in [
        (Method::POST, "/v1/packages"),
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
    for suffix in ["/attempts", "/candidate-session-tokens", "/result"] {
        assert!(
            requests
                .iter()
                .any(|request| request.path.ends_with(suffix)),
            "no request for {suffix} among {requests:?}"
        );
    }
}
