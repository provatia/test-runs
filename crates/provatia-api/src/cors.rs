//! Cross-origin access granted to a page of any origin: a preflight
//! answered, and every response readable. Endpoints that take a cookie
//! grant none of it, since a page of another origin would act with the
//! browser's cookies.

use axum::extract::{Request, State};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN,
    ACCESS_CONTROL_EXPOSE_HEADERS, ACCESS_CONTROL_MAX_AGE,
};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Answers a CORS preflight with the methods `GET` and `POST`, the request
/// headers `allowed_headers`, a list of names separated by commas, and a
/// day for the browser to keep the answer. A request of another method goes
/// on to its endpoint.
pub async fn answer_preflight(
    State(allowed_headers): State<HeaderValue>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() != Method::OPTIONS {
        return next.run(request).await;
    }
    (
        StatusCode::NO_CONTENT,
        [
            (
                ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("GET, POST"),
            ),
            (ACCESS_CONTROL_ALLOW_HEADERS, allowed_headers),
            (ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400")),
        ],
    )
        .into_response()
}

/// Lets a page of any origin read every response, a refusal included, and
/// its `Retry-After`, which the Fetch standard's safelist leaves hidden.
pub async fn allow_any_origin(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("Retry-After"),
    );
    response
}
