//! JSON merge patches (RFC 7396): the body of a `PATCH` request, and the
//! change it makes.

use axum::extract::{FromRequest, Request};
use axum::response::IntoResponse;
use serde_json::{Map, Value};

use crate::body::{MERGE_PATCH, declared_media_type};
use crate::error::RequestError;
use crate::members::Members;

/// The members of a JSON merge patch (RFC 7396), the body of a `PATCH`
/// request. As an extractor it refuses a body that is not declared as
/// [`MERGE_PATCH`], naming it as the format the endpoint takes, and
/// otherwise as [`Members`] does.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
/// use axum::extract::{FromRequest, Request};
/// use provatia_api::{MergePatch, RequestError};
/// # use axum::http::StatusCode;
/// # use axum::response::{IntoResponse, Response};
/// # #[derive(Debug)]
/// # struct ServiceError(RequestError);
/// # impl From<RequestError> for ServiceError {
/// #     fn from(error: RequestError) -> Self { Self(error) }
/// # }
/// # impl IntoResponse for ServiceError {
/// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
/// # }
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let request = Request::builder()
///     .header("content-type", "application/json")
///     .body(Body::from("{}"))
///     .unwrap();
/// let ServiceError(refused) = MergePatch::<ServiceError>::from_request(request, &()).await.unwrap_err();
/// assert!(matches!(
///     refused,
///     RequestError::UnsupportedMediaType { accept_patch: Some(provatia_api::MERGE_PATCH), .. }
/// ));
/// # });
/// ```
#[derive(Debug)]
pub struct MergePatch<E>(pub Members<E>);

impl<S, E> FromRequest<S> for MergePatch<E>
where
    S: Send + Sync,
    E: From<RequestError> + IntoResponse,
{
    type Rejection = E;

    async fn from_request(request: Request, _: &S) -> Result<Self, E> {
        let declared = declared_media_type(request.headers());
        if !declared.is_some_and(|declared| declared.eq_ignore_ascii_case(MERGE_PATCH)) {
            return Err(RequestError::UnsupportedMediaType {
                expected: "a PATCH request's body is sent as application/merge-patch+json",
                accept_patch: Some(MERGE_PATCH),
            }
            .into());
        }
        Ok(Self(Members::read(request).await?))
    }
}

/// Makes the JSON merge patch `patch` to `target`, as section 2 of RFC 7396
/// defines: a member of an object of the patch replaces the target's, merged
/// with it when both are objects, and one that is `null` removes it.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// let mut target = json!({ "a": { "b": 1, "c": 2 }, "d": 3 });
/// provatia_api::merge_patch(&mut target, &json!({ "a": { "b": null, "e": [4] }, "d": 5 }));
/// assert_eq!(target, json!({ "a": { "c": 2, "e": [4] }, "d": 5 }));
/// ```
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(members) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(held) = target else {
        return;
    };
    for (name, value) in members {
        if value.is_null() {
            held.remove(name);
        } else {
            merge_patch(held.entry(name.clone()).or_insert(Value::Null), value);
        }
    }
}
