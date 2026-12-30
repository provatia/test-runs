//! The problems that follow from what an operation of an API takes, which its
//! description states for each alike.

use axum::http::StatusCode;
use utoipa::openapi::path::{Operation, Parameter, ParameterIn};
use utoipa::openapi::request_body::RequestBody;
use utoipa::openapi::response::Response;
use utoipa::openapi::{OpenApi, RefOr, Required};

use crate::body::MERGE_PATCH;
use crate::description::{operations_mut, parameters};
use crate::responses::{described, hold_problem, not_a_merge_patch};

/// Why an idempotency key is refused.
const KEY_REFUSED: &str = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`";

/// Why a body is refused with 408.
const BODY_STOPPED: &str = "Nothing of the body arrived for 1 minute, or, where the endpoint takes at most 2 MiB, it was not whole within 1 minute; the request may be sent again: `request_timeout`";

/// Adds to each operation of `description` the problems that follow from what
/// it takes, but the 422 of a query or a body that is invalid, which it holds
/// already.
///
/// | It takes | The problems |
/// |---|---|
/// | Parameters, or a body | 400, that one cannot be decoded or received |
/// | A path with parameters | 404, that they name no resource |
/// | A body | 408, that it stopped arriving |
/// | A JSON body, or a merge patch | 413 and 415, that it is too long, or of another media type |
/// | `If-Match` | 412, that the resource was changed since, and 428, that a header required is missing |
/// | `Idempotency-Key` | 422, that the key is refused |
///
/// A status that the handler states keeps the handler's words, to which the
/// refusal of a key is added; one stated without a word goes, as that of an
/// operation that never answers so. Each response from 400 on that states no
/// body holds a problem document, but for a 416, which has none, and a 503
/// the header `Retry-After` too.
pub(crate) fn describe_request_problems(description: &mut OpenApi) {
    for (_, operation) in operations_mut(description) {
        let problems = problems(operation);
        let refuses_a_key = header(operation, "Idempotency-Key").is_some();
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
            RefOr::T(problem) if status.as_str() >= "400" && status != "416" => {
                hold_problem(status, problem);
                !problem.description.is_empty()
            }
            _ => true,
        });
    }
}

/// The header `name` that `operation` takes.
fn header<'a>(operation: &'a Operation, name: &str) -> Option<&'a Parameter> {
    parameters(operation)
        .find(|parameter| parameter.parameter_in == ParameterIn::Header && parameter.name == name)
}

/// The problems that follow from what `operation` takes, but the refusal of
/// an idempotency key.
fn problems(operation: &Operation) -> Vec<(String, RefOr<Response>)> {
    let takes = |place| parameters(operation).any(|parameter| parameter.parameter_in == place);
    let mut problems = Vec::new();
    let mut malformed = Vec::new();
    if takes(ParameterIn::Path) {
        problems.push(described(
            StatusCode::NOT_FOUND,
            "No resource has the identifiers in the path, or one names another type: `not_found`",
        ));
    }
    match (takes(ParameterIn::Path), takes(ParameterIn::Query)) {
        (true, true) => malformed.push("path or the query cannot be decoded"),
        (true, false) => malformed.push("path cannot be decoded"),
        (false, true) => malformed.push("query cannot be decoded"),
        (false, false) => {}
    }
    if let Some(body) = &operation.request_body {
        problems.push(described(StatusCode::REQUEST_TIMEOUT, BODY_STOPPED));
        if let Some(refusal) = other_media_type(body) {
            malformed.push("body cannot be received whole or is not JSON within its bounds");
            problems.push(refusal);
            problems.push(described(
                StatusCode::PAYLOAD_TOO_LARGE,
                "The body is longer than the endpoint accepts: `body_too_large`",
            ));
        } else {
            malformed.push("body cannot be received whole");
        }
    }
    if !malformed.is_empty() {
        let malformed = malformed.join(", or the ");
        problems.push(described(
            StatusCode::BAD_REQUEST,
            &format!("The {malformed}: `malformed_request`"),
        ));
    }
    if let Some(tag) = header(operation, "If-Match") {
        problems.push(described(
            StatusCode::PRECONDITION_FAILED,
            "The resource was changed since it was read, as `If-Match` names it: `precondition_failed`",
        ));
        if matches!(tag.required, Required::True) {
            problems.push(described(
                StatusCode::PRECONDITION_REQUIRED,
                "The request has no `If-Match`: `precondition_required`",
            ));
        }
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use utoipa_axum::router::OpenApiRouter;
    use utoipa_axum::routes;

    use super::*;

    #[utoipa::path(get, path = "/moons", params(("title" = Option<String>, Query)), responses())]
    async fn list() {}

    #[utoipa::path(
        post,
        path = "/moons",
        params(("Idempotency-Key" = Option<String>, Header)),
        request_body(content = String, content_type = "application/json"),
        responses((status = 409, description = "A moon has the title: `title_in_use`"))
    )]
    async fn create() {}

    #[utoipa::path(
        patch,
        path = "/moons/{moon}",
        params(("moon" = String, Path), ("If-Match" = String, Header)),
        request_body(content = String, content_type = MERGE_PATCH),
        responses((status = 413, description = ""), (status = 422, description = "The title is empty: `invalid_request`"))
    )]
    async fn change() {}

    #[utoipa::path(
        put,
        path = "/moons/{moon}/picture",
        params(("moon" = String, Path), ("If-Match" = Option<String>, Header), ("Idempotency-Key" = Option<String>, Header)),
        request_body(content = Vec<u8>, content_type = "image/png"),
        responses((status = 416, description = "The body is empty"), (status = 422, description = "The body is no picture: `invalid_request`"))
    )]
    async fn draw() {}

    /// What the description says of each status `method` at `path` is refused
    /// with, and whether a problem document comes with it.
    fn refusals(path: &str, method: &str) -> Value {
        let endpoints: OpenApiRouter = OpenApiRouter::new()
            .routes(routes!(list, create))
            .routes(routes!(change))
            .routes(routes!(draw));
        let (_, description) = crate::router_and_description(endpoints);
        let mut description = serde_json::to_value(description).expect("a description");
        let responses = description["paths"][path][method]["responses"].take();
        let Value::Object(responses) = responses else {
            panic!("{method} {path} is described");
        };
        let told = responses.into_iter().map(|(status, response)| {
            let held = response.get("content").is_some();
            (status, json!([response["description"], held]))
        });
        told.collect()
    }

    #[test]
    fn an_operation_is_refused_for_what_it_takes_beside_what_its_handler_states() {
        let key = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`";
        let missing =
            "No resource has the identifiers in the path, or one names another type: `not_found`";
        let changed = "The resource was changed since it was read, as `If-Match` names it: `precondition_failed`";
        let stopped = "Nothing of the body arrived for 1 minute, or, where the endpoint takes at most 2 MiB, it was not whole within 1 minute; the request may be sent again: `request_timeout`";
        assert_eq!(
            refusals("/moons", "get"),
            json!({
                "400": ["The query cannot be decoded: `malformed_request`", true],
                "422": ["The query is invalid: `invalid_request`", true],
            })
        );
        assert_eq!(
            refusals("/moons", "post"),
            json!({
                "400": ["The body cannot be received whole or is not JSON within its bounds: `malformed_request`", true],
                "408": [stopped, true],
                "409": ["A moon has the title: `title_in_use`", true],
                "413": ["The body is longer than the endpoint accepts: `body_too_large`", true],
                "415": ["The body is not `application/json`: `unsupported_media_type`", true],
                "422": [format!("The query or the body is invalid: `invalid_request`. {key}"), true],
            })
        );
        assert_eq!(
            refusals("/moons/{moon}", "patch"),
            json!({
                "400": ["The path cannot be decoded, or the body cannot be received whole or is not JSON within its bounds: `malformed_request`", true],
                "404": [missing, true],
                "408": [stopped, true],
                "412": [changed, true],
                "415": ["The body is not `application/merge-patch+json`: `unsupported_media_type`", true],
                "422": ["The title is empty: `invalid_request`", true],
                "428": ["The request has no `If-Match`: `precondition_required`", true],
            })
        );
        assert_eq!(
            refusals("/moons/{moon}/picture", "put"),
            json!({
                "400": ["The path cannot be decoded, or the body cannot be received whole: `malformed_request`", true],
                "404": [missing, true],
                "408": [stopped, true],
                "412": [changed, true],
                "416": ["The body is empty", false],
                "422": [format!("The body is no picture: `invalid_request`. {key}"), true],
            })
        );
    }
}
