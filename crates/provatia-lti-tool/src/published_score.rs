//! Which score of an attempt the tool publishes, and out of what.

use provatia_kernel_client::ContentDescription;

/// The outcome variable whose value and declared maximum the tool publishes.
pub(crate) const SCORE_OUTCOME: &str = "SCORE";

/// The maximum above 0 that the test `description` describes declares for
/// [`SCORE_OUTCOME`], if it declares one; without it the test's scores are
/// not published.
pub(crate) fn maximum(description: &ContentDescription) -> Option<f64> {
    description
        .outcome(SCORE_OUTCOME)
        .and_then(|outcome| outcome.maximum)
        .filter(|maximum| *maximum > 0.0)
}
