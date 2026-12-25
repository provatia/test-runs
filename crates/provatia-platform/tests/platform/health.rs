//! The health endpoints, which answer without a credential: liveness, and
//! readiness, which depends on reading the database and on no kernel, which
//! these tests' instances, configured with an invalid domain, never reach.

use provatia_service_testing::http_client;
use reqwest::{StatusCode, Url};

use crate::instance::{Instance, readiness_once};
use crate::support::KERNEL;

/// The status of `path` of the instance at `url`, requested without a
/// credential.
async fn status(url: &Url, path: &str) -> StatusCode {
    http_client()
        .get(url.join(path).expect("a path"))
        .send()
        .await
        .expect("the instance answers")
        .status()
}

/// platform/operations#Kernel unreachable
#[tokio::test]
async fn readiness_and_liveness_answer_200_while_the_database_answers_and_the_kernel_does_not() {
    let instance = Instance::start(KERNEL).await;
    assert_eq!(
        readiness_once(instance.url(), StatusCode::OK).await,
        Some(StatusCode::OK)
    );
    assert_eq!(status(instance.url(), "/health/live").await, StatusCode::OK);
}

/// platform/operations#Database unreachable
#[tokio::test]
async fn readiness_answers_503_and_liveness_200_once_the_database_is_unreachable() {
    let instance = Instance::start(KERNEL).await;

    instance.database.allow_connections(false).await;
    let unreachable = readiness_once(instance.url(), StatusCode::SERVICE_UNAVAILABLE).await;
    let live = status(instance.url(), "/health/live").await;
    instance.database.allow_connections(true).await;

    assert_eq!(unreachable, Some(StatusCode::SERVICE_UNAVAILABLE));
    assert_eq!(live, StatusCode::OK);
    assert_eq!(
        readiness_once(instance.url(), StatusCode::OK).await,
        Some(StatusCode::OK),
        "the database is reachable again"
    );
}
