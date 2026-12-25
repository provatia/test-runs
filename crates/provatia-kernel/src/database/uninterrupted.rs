//! Work that a request began and that runs to its end though the request is
//! dropped, as when its client leaves.

use opentelemetry::context::FutureExt;

use super::unless_server_gone;

/// What `work` comes to, as [`unless_server_gone`] gives it. It runs in a task
/// of its own, in the trace of the request, which dropping this future does
/// not end.
pub(crate) async fn uninterrupted<T, E>(
    work: impl Future<Output = Result<T, E>> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: From<sqlx::Error> + Send + 'static,
{
    match tokio::spawn(unless_server_gone(work).with_current_context()).await {
        Ok(done) => done,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // The runtime ends, and every request with it.
            Err(_) => std::future::pending().await,
        },
    }
}
