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

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of RFC 7396, Appendix A.
    #[test]
    fn a_patch_changes_its_target_as_the_standard_shows() {
        for [target, patch, changed] in [
            [r#"{"a":"b"}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#],
            [r#"{"a":"b"}"#, r#"{"b":"c"}"#, r#"{"a":"b","b":"c"}"#],
            [r#"{"a":"b"}"#, r#"{"a":null}"#, "{}"],
            [r#"{"a":"b","b":"c"}"#, r#"{"a":null}"#, r#"{"b":"c"}"#],
            [r#"{"a":["b"]}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#],
            [r#"{"a":"c"}"#, r#"{"a":["b"]}"#, r#"{"a":["b"]}"#],
            [
                r#"{"a":{"b":"c"}}"#,
                r#"{"a":{"b":"d","c":null}}"#,
                r#"{"a":{"b":"d"}}"#,
            ],
            [r#"{"a":[{"b":"c"}]}"#, r#"{"a":[1]}"#, r#"{"a":[1]}"#],
            [r#"["a","b"]"#, r#"["c","d"]"#, r#"["c","d"]"#],
            [r#"{"a":"b"}"#, r#"["c"]"#, r#"["c"]"#],
            [r#"{"a":"foo"}"#, "null", "null"],
            [r#"{"a":"foo"}"#, r#""bar""#, r#""bar""#],
            [r#"{"e":null}"#, r#"{"a":1}"#, r#"{"a":1,"e":null}"#],
            ["[1,2]", r#"{"a":"b","c":null}"#, r#"{"a":"b"}"#],
            ["{}", r#"{"a":{"bb":{"ccc":null}}}"#, r#"{"a":{"bb":{}}}"#],
        ] {
            let read = |text| serde_json::from_str::<Value>(text).expect("JSON");
            let mut target = read(target);
            merge_patch(&mut target, &read(patch));
            assert_eq!(target.to_string(), changed, "{patch}");
        }
    }
}
