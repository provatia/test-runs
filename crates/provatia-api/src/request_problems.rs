//! The problems that follow from what an operation of an API takes, which its
//! description states for each alike.

use axum::http::StatusCode;
use utoipa::openapi::path::{Operation, Parameter, ParameterIn};
use utoipa::openapi::request_body::RequestBody;
use utoipa::openapi::response::Response;
use utoipa::openapi::{OpenApi, RefOr, Required};

use crate::body::MERGE_PATCH;
use crate::description::operations_mut;
use crate::responses::{described, hold_problem, not_a_merge_patch};

/// Why an idempotency key is refused.
const KEY_REFUSED: &str = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`";

/// Adds to each operation of `description` the problems that follow from what
/// it takes, so that its handler states the others alone:
///
/// | It takes | The problems |
/// |---|---|
/// | Parameters, or a body | 400, that one cannot be decoded |
/// | A path with parameters | 404, that they name no resource |
/// | A JSON body, or a merge patch | 413, 415, and 422, that it is too long, of another media type, or invalid |
/// | `If-Match` | 412 and 428, that the resource was changed since, or that the header is missing |
/// | `Idempotency-Key` | 422, that the key is refused |
///
/// A status that the handler states keeps the handler's words, to which the
/// refusal of a key is added; one stated without a word goes, as that of an
/// operation that never answers so. Each response from 400 on that states no
/// body holds a problem document, and a 503 the header `Retry-After` too.
///
/// # Examples
///
/// ```
/// use utoipa_axum::router::OpenApiRouter;
/// use utoipa_axum::routes;
///
/// #[utoipa::path(
///     put,
///     path = "/groups/{group}",
///     params(("group" = String, Path)),
///     responses((status = 204), (status = 409, description = "The group is full: `group_full`")),
/// )]
/// async fn join() {}
///
/// let (_, mut description) = provatia_api::described::<()>(OpenApiRouter::new().routes(routes!(join)));
/// provatia_api::describe_request_problems(&mut description);
/// let description = serde_json::to_value(&description).unwrap();
/// let responses = &description["paths"]["/groups/{group}"]["put"]["responses"];
/// assert_eq!(responses["400"]["description"], "The path cannot be decoded: `malformed_request`");
/// assert!(responses["409"]["content"]["application/problem+json"].is_object());
/// ```
pub fn describe_request_problems(description: &mut OpenApi) {
    for (_, operation) in operations_mut(description) {
        let problems = problems(operation);
        let refuses_a_key = takes_header(operation, "Idempotency-Key");
        let stated = &mut operation.responses.responses;
        for (status, response) in problems {
            stated.entry(status).or_insert(response);
        }
        if refuses_a_key {
            let (status, refusal) = described(StatusCode::UNPROCESSABLE_ENTITY, KEY_REFUSED);
            if let Some(RefOr::T(stated)) = stated.get_mut(&status) {
                stated.description.push_str(". ");
                stated.description.push_str(KEY_REFUSED);
            } else {
                stated.insert(status, refusal);
            }
        }
        stated.retain(|status, response| match response {
            RefOr::T(problem) if status.as_str() >= "400" => {
                hold_problem(status, problem);
                !problem.description.is_empty()
            }
            _ => true,
        });
    }
}

/// The parameters of `operation`, which a derived description holds none of
/// by reference.
fn parameters(operation: &Operation) -> impl Iterator<Item = &Parameter> {
    let parameters = operation.parameters.iter().flatten();
    parameters.filter_map(|parameter| match parameter {
        RefOr::T(parameter) => Some(parameter),
        RefOr::Ref(_) => None,
    })
}

/// Whether `operation` takes the header `name`.
fn takes_header(operation: &Operation, name: &str) -> bool {
    parameters(operation)
        .any(|parameter| parameter.parameter_in == ParameterIn::Header && parameter.name == name)
}

/// The problems that follow from what `operation` takes, but the refusal of
/// an idempotency key.
fn problems(operation: &Operation) -> Vec<(String, RefOr<Response>)> {
    let takes = |place| parameters(operation).any(|parameter| parameter.parameter_in == place);
    let mut decoded = Vec::new();
    let mut problems = Vec::new();
    if takes(ParameterIn::Path) {
        decoded.push("path");
        problems.push(described(
            StatusCode::NOT_FOUND,
            "No resource has the identifiers in the path, or one names another type: `not_found`",
        ));
    }
    if takes(ParameterIn::Query) {
        decoded.push("query");
    }
    if let Some(body) = &operation.request_body {
        decoded.push("body");
        problems.extend(other_media_type(body).into_iter().flat_map(|refusal| {
            [
                described(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "The body is longer than the endpoint accepts: `body_too_large`",
                ),
                refusal,
                described(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "The body is invalid: `invalid_request`",
                ),
            ]
        }));
    }
    if !decoded.is_empty() {
        let decoded = decoded.join(" or the ");
        problems.push(described(
            StatusCode::BAD_REQUEST,
            &format!("The {decoded} cannot be decoded: `malformed_request`"),
        ));
    }
    if takes_header(operation, "If-Match") {
        problems.extend([
            described(
                StatusCode::PRECONDITION_FAILED,
                "The resource was changed since it was read, as `If-Match` names it: `precondition_failed`",
            ),
            described(
                StatusCode::PRECONDITION_REQUIRED,
                "The request has no `If-Match`: `precondition_required`",
            ),
        ]);
    }
    problems
}

/// The refusal of a body of another media type than `body`, where that is
/// JSON or a merge patch.
fn other_media_type(body: &RefOr<RequestBody>) -> Option<(String, RefOr<Response>)> {
    let RefOr::T(body) = body else {
        return None;
    };
    if body.content.contains_key(MERGE_PATCH) {
        return Some(not_a_merge_patch());
    }
    let refusal = if matches!(body.required, Some(Required::True)) {
        "The body is not `application/json`: `unsupported_media_type`"
    } else {
        "A body is sent and is not `application/json`: `unsupported_media_type`"
    };
    body.content
        .contains_key("application/json")
        .then(|| described(StatusCode::UNSUPPORTED_MEDIA_TYPE, refusal))
}
