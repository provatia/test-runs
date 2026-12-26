//! The results whose scores are due, as the kernel holds them.

use provatia_kernel_client::{AttemptId, Client, ProblemCode, RequestError};
use time::OffsetDateTime;

/// A revision of an attempt's result, whose score is due.
#[derive(Debug, PartialEq)]
pub struct ResultRevision {
    /// The attempt.
    pub attempt: AttemptId,
    /// The number of the revision.
    pub revision: u32,
    /// When the kernel made it, the earliest timestamp its score may carry.
    pub made_at: OffsetDateTime,
}

impl ResultRevision {
    /// The current revision `kernel` holds of the result of `attempt`;
    /// `None` without a result.
    ///
    /// # Errors
    ///
    /// Returns a failure of the request.
    pub(crate) async fn load(
        kernel: &Client,
        attempt: &AttemptId,
    ) -> Result<Option<Self>, RequestError> {
        match kernel.get_result_scores(attempt).await {
            Ok(result) => Ok(Some(Self {
                attempt: attempt.clone(),
                revision: result.revision,
                made_at: result.revised_at,
            })),
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }
}
