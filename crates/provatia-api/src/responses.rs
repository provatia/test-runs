//! The descriptions of problem responses in an API description, each a pair
//! of a status and a response whose body is the schema named `Problem`, as
//! an `IntoResponses` implementation lists them.

use axum::http::StatusCode;
use utoipa::PartialSchema;
use utoipa::openapi::header::Header;
use utoipa::openapi::response::{Response, ResponseBuilder};
use utoipa::openapi::schema::{Object, Type};
use utoipa::openapi::{Content, Ref, RefOr};

use crate::problem::PROBLEM_MEDIA_TYPE;

/// The name of the problem document's schema in each API's description.
const PROBLEM_SCHEMA: &str = "Problem";

/// The 401 response, described by `description`, whose header
/// `WWW-Authenticate` holds the challenge.
///
/// # Examples
///
/// ```
/// let (status, _) = provatia_api::responses::unauthenticated("No valid credential: `unauthenticated`");
/// assert_eq!(status, "401");
/// ```
#[must_use]
pub fn unauthenticated(description: &str) -> (String, RefOr<Response>) {
    challenged(
        StatusCode::UNAUTHORIZED,
        description,
        "The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the \
         endpoint takes, and its error is `invalid_token` when the request carried a bearer token",
    )
}

/// The response with `status`, described by `description`, whose header
/// `WWW-Authenticate`, described by `challenge`, holds the challenge.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
///
/// let (status, _) = provatia_api::responses::challenged(
///     StatusCode::FORBIDDEN,
///     "The credential lacks the scope: `missing_scope`",
///     "The `Bearer` challenge of RFC 6750, section 3",
/// );
/// assert_eq!(status, "403");
/// ```
#[must_use]
pub fn challenged(
    status: StatusCode,
    description: &str,
    challenge: &str,
) -> (String, RefOr<Response>) {
    let challenge = Header::builder()
        .schema(Some(Object::with_type(Type::String)))
        .description(Some(challenge))
        .build();
    let response = problem(description)
        .header("WWW-Authenticate", challenge)
        .build();
    (status.as_str().to_owned(), RefOr::T(response))
}

/// The 503 response, described by `description`, whose header `Retry-After`
/// gives the seconds after which to repeat the request.
///
/// # Examples
///
/// ```
/// let (status, _) = provatia_api::responses::unavailable(
///     "The database did not answer in time: `temporarily_unavailable`",
/// );
/// assert_eq!(status, "503");
/// ```
#[must_use]
pub fn unavailable(description: &str) -> (String, RefOr<Response>) {
    described(StatusCode::SERVICE_UNAVAILABLE, description)
}

/// The 415 response of an endpoint that takes a JSON merge patch, whose
/// header `Accept-Patch` names that media type.
///
/// # Examples
///
/// ```
/// let (status, _) = provatia_api::responses::not_a_merge_patch();
/// assert_eq!(status, "415");
/// ```
#[must_use]
pub fn not_a_merge_patch() -> (String, RefOr<Response>) {
    let taken = Header::builder()
        .schema(Some(Object::with_type(Type::String)))
        .description(Some(
            "`application/merge-patch+json`, the patch format the endpoint takes",
        ))
        .build();
    let response =
        problem("The body is not `application/merge-patch+json`: `unsupported_media_type`")
            .header("Accept-Patch", taken)
            .build();
    (
        StatusCode::UNSUPPORTED_MEDIA_TYPE.as_str().to_owned(),
        RefOr::T(response),
    )
}

/// The response with `status`, described by `description`.
///
/// # Examples
///
/// ```
/// use axum::http::StatusCode;
///
/// let (status, _) = provatia_api::responses::described(
///     StatusCode::INTERNAL_SERVER_ERROR,
///     "The service failed; the request may be repeated: `internal_error`",
/// );
/// assert_eq!(status, "500");
/// ```
#[must_use]
pub fn described(status: StatusCode, description: &str) -> (String, RefOr<Response>) {
    let mut response = Response::new(description);
    hold_problem(status.as_str(), &mut response);
    (status.as_str().to_owned(), RefOr::T(response))
}

/// Gives `response`, with `status`, the problem document as its body where it
/// states none, and a 503 its `Retry-After`.
pub(crate) fn hold_problem(status: &str, response: &mut Response) {
    if response.content.is_empty() {
        let problem = Content::new(Some(Ref::from_schema_name(PROBLEM_SCHEMA)));
        response
            .content
            .insert(PROBLEM_MEDIA_TYPE.to_owned(), problem.into());
    }
    if status == "503" {
        let wait = Header::builder()
            .schema(Some(u64::schema()))
            .description(Some("The seconds after which to repeat the request"))
            .build();
        response
            .headers
            .entry("Retry-After".to_owned())
            .or_insert_with(|| wait.into());
    }
}

/// A response described by `description`, whose body is a problem details
/// document.
fn problem(description: &str) -> ResponseBuilder {
    ResponseBuilder::new().description(description).content(
        PROBLEM_MEDIA_TYPE,
        Content::new(Some(Ref::from_schema_name(PROBLEM_SCHEMA))),
    )
}
