//! Requests that change data run to their end though their client leaves.

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use opentelemetry::context::FutureExt;

/// Handles `request` with `next`, one of a method that may change data in a
/// task of its own: a server drops the handler of a connection its client
/// closed, which would leave what the kernel had carried out for the
/// request unrecorded.
pub(crate) async fn complete(request: Request, next: Next) -> Response {
    if request.method().is_safe() {
        return next.run(request).await;
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole request goes on in it, with the layer that ends its silence"
    )]
    let handled = tokio::spawn(next.run(request).with_current_context());
    match handled.await {
        Ok(response) => response,
        // The task is aborted by no one, so its error is the handler's panic.
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}
