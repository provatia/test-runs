//! The refusal of a request whose method no endpoint at its path takes.

use axum::extract::Request;
use axum::http::StatusCode;
use axum::http::header::CONTENT_LENGTH;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::RequestError;

/// The middleware that gives the empty 405 of the router, whose header
/// `Allow` names the methods an endpoint at the path takes, the body and the
/// media type of the service's error `E`. It keeps the headers the layers
/// under it set, such as those of cross-origin access.
pub async fn refuse_method<E>(request: Request, next: Next) -> Response
where
    E: From<RequestError> + IntoResponse,
{
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    if response.status() != StatusCode::METHOD_NOT_ALLOWED {
        return response;
    }
    let mut refusal = E::from(RequestError::MethodNotAllowed { method, path }).into_response();
    for (name, value) in response.headers() {
        if name != CONTENT_LENGTH {
            let headers = refusal.headers_mut();
            headers.entry(name).or_insert_with(|| value.clone());
        }
    }
    refusal
}
