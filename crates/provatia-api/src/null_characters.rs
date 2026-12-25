//! The refusal of U+0000 in what a request gives: a JSON string may hold
//! it, written `\u0000`, and so may a query, written `%00`, while
//! PostgreSQL stores it in no text and no `jsonb` value.

use std::borrow::Cow;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use crate::error::{InvalidField, RequestError};
use crate::members::json_pointer;
use crate::problem::MAX_ERRORS_LISTED;

/// What is wrong with a text that holds the character.
const DETAIL: &str = "must not hold the control character U+0000";

/// The middleware that refuses a request whose query gives a parameter a
/// value that holds U+0000, naming the parameter, with the service's error
/// `E`.
///
/// # Examples
///
/// ```
/// use axum::{Router, middleware, routing::get};
/// # use axum::http::StatusCode;
/// # use axum::response::{IntoResponse, Response};
/// # use provatia_api::RequestError;
/// # struct ServiceError;
/// # impl From<RequestError> for ServiceError { fn from(_: RequestError) -> Self { Self } }
/// # impl IntoResponse for ServiceError {
/// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
/// # }
///
/// let router: Router = Router::new()
///     .route("/content", get(async || "the item bank"))
///     .route_layer(middleware::from_fn(provatia_api::refuse_null_characters::<ServiceError>));
/// ```
pub async fn refuse_null_characters<E>(request: Request, next: Next) -> Response
where
    E: From<RequestError> + IntoResponse,
{
    let invalid = in_query(request.uri().query().unwrap_or_default());
    if invalid.is_empty() {
        next.run(request).await
    } else {
        E::from(RequestError::Invalid(invalid)).into_response()
    }
}

/// Each parameter of `query` whose value holds the character.
fn in_query(query: &str) -> Vec<InvalidField> {
    query
        .split('&')
        .filter_map(|parameter| parameter.split_once('='))
        .filter(|(_, value)| value.contains("%00"))
        .map(|(name, _)| InvalidField::new(name, DETAIL))
        .collect()
}

/// Each string of `body` that holds the character, a member's name
/// included, by its JSON pointer. Past the first [`MAX_ERRORS_LISTED`] a
/// string is counted and not named, since a problem lists no more: each
/// pointer may be nearly as long as the body, and a body holds thousands of
/// strings. The body nests no deeper than
/// [`MAX_NESTING_LEVELS`](crate::MAX_NESTING_LEVELS), so neither does the
/// walk.
pub(crate) fn in_body(body: &Value) -> Vec<InvalidField> {
    let mut invalid = Vec::new();
    walk(body, &mut Vec::new(), &mut invalid);
    invalid
}

/// Adds to `invalid` each string of `value`, which `path` leads to, that
/// holds the character.
fn walk<'a>(value: &'a Value, path: &mut Vec<Cow<'a, str>>, invalid: &mut Vec<InvalidField>) {
    match value {
        Value::String(text) if text.contains('\0') => found(path, invalid),
        Value::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                path.push(Cow::Owned(position.to_string()));
                walk(item, path, invalid);
                path.pop();
            }
        }
        Value::Object(members) => {
            for (name, member) in members {
                path.push(Cow::Borrowed(name));
                if name.contains('\0') {
                    found(path, invalid);
                } else {
                    walk(member, path, invalid);
                }
                path.pop();
            }
        }
        _ => {}
    }
}

/// Adds to `invalid` the string at `path`, named while a problem lists it.
fn found(path: &[Cow<'_, str>], invalid: &mut Vec<InvalidField>) {
    let field = if invalid.len() < MAX_ERRORS_LISTED {
        let segments: Vec<&str> = path.iter().map(AsRef::as_ref).collect();
        json_pointer(&segments)
    } else {
        String::new()
    };
    invalid.push(InvalidField::new(field, DETAIL));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The fields `invalid` names.
    fn named(invalid: &[InvalidField]) -> Vec<&str> {
        invalid.iter().map(|field| field.field.as_str()).collect()
    }

    #[test]
    fn each_parameter_whose_value_holds_the_character_is_named() {
        assert_eq!(
            named(&in_query("title=Mars%00&kind=item&cursor=%00abc&%00")),
            ["title", "cursor"]
        );
        assert_eq!(named(&in_query("title=Mars%2000")), Vec::<&str>::new());
        assert_eq!(named(&in_query("")), Vec::<&str>::new());
    }

    #[test]
    fn each_string_that_holds_the_character_is_named_at_its_depth() {
        let body = json!({
            "title": "Mars",
            "sections": [{ "title": "A" }, { "title": "B\0", "items": ["\0", "C"] }],
            "val\0ues": 1,
        });
        assert_eq!(
            named(&in_body(&body)),
            ["/sections/1/items/0", "/sections/1/title", "/val\0ues"]
        );
        assert_eq!(
            named(&in_body(&json!({ "title": "\\u0000" }))),
            Vec::<&str>::new()
        );
    }
}
