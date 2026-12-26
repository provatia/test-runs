//! Which score of an attempt the tool publishes, and out of what.

use provatia_kernel_client::{Client, Delivery, RequestError, TestId};

/// The outcome variable whose value and declared maximum the tool publishes.
pub(crate) const SCORE_OUTCOME: &str = "SCORE";

/// The maximum above 0 that `version` of `test` declares for
/// [`SCORE_OUTCOME`], if it declares one; without it the scores that the
/// version gives are not published.
///
/// # Errors
///
/// Returns a failure of the request.
pub(crate) async fn load_maximum(
    kernel: &Client,
    test: &TestId,
    version: u32,
) -> Result<Option<f64>, RequestError> {
    let description = kernel.describe_content_version(test, version).await?;
    Ok(description
        .outcome(SCORE_OUTCOME)
        .and_then(|outcome| outcome.maximum)
        .filter(|maximum| *maximum > 0.0))
}

/// [`load_maximum`] of the version that scores the attempts of `delivery`:
/// the one it delivers, or the one a rescoring put in its place.
///
/// # Errors
///
/// Returns a failure of the request.
pub(crate) async fn load_maximum_of(
    kernel: &Client,
    delivery: &Delivery,
) -> Result<Option<f64>, RequestError> {
    let version = delivery
        .scored_test_version
        .unwrap_or(delivery.test_version);
    load_maximum(kernel, &delivery.test, version).await
}
