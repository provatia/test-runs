//! Parsing, decompressing, and hashing input as long as a request body may
//! be, run on the runtime's threads for blocking work, so that it does not
//! hold up the other requests of an asynchronous worker.

use provatia_service::log;
use serde_json::json;

use super::problem::ApiError;

/// The result of `work`, run off the asynchronous runtime's workers.
///
/// # Errors
///
/// Returns `work`'s error, or a 500 problem when `work` panics.
pub(crate) async fn run<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work).await.map_err(|error| {
        ApiError::internal(
            "work run off the asynchronous workers did not complete",
            [("error", json!(log::chain(&error)))],
        )
    })?
}
