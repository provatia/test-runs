//! Changes made on the resource as its client read it (RFC 9110, section
//! 13.1.1): the entity tag a `GET` and a `PATCH` answer with, and the
//! `If-Match` every `PATCH` carries (`specs/services/api-conventions`
//! "Changes made on what was read").
//!
//! The tag of what a `PATCH` changes is the digest of the members it changes,
//! as its answer writes them, so that a member derived from other resources,
//! such as an entry's state, changes none.

use std::collections::BTreeMap;
use std::convert::Infallible;

use axum::Json;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use utoipa::PartialSchema;
use utoipa::openapi::{RefOr, Schema};

use crate::RequestError;

/// The entity tag of a resource, as a header holds it: quoted, of 22
/// characters, the first 128 bits of a SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityTag(String);

impl EntityTag {
    /// The tag of `view`, of the members of the merge patch `Change`.
    ///
    /// # Panics
    ///
    /// Panics if `view` or `Change` is no JSON object, which every view and
    /// every merge patch is.
    #[must_use]
    pub fn of<Change: PartialSchema>(view: &impl Serialize) -> Self {
        let Ok(Value::Object(mut members)) = serde_json::to_value(view) else {
            unreachable!("a view is a JSON object");
        };
        let RefOr::T(Schema::Object(change)) = Change::schema() else {
            unreachable!("a merge patch is a JSON object");
        };
        // A map orders its keys, so that a tag does not follow the order of
        // the members.
        let changed: BTreeMap<String, Value> = change
            .properties
            .keys()
            .filter_map(|name| members.remove_entry(name))
            .collect();
        let changed = serde_json::to_vec(&changed).expect("members are written as JSON");
        Self::of_digest(&Sha256::digest(changed).into())
    }

    /// The tag of a resource whose SHA-256 digest is `digest`.
    #[must_use]
    pub fn of_digest(digest: &[u8; 32]) -> Self {
        Self(format!("\"{}\"", URL_SAFE_NO_PAD.encode(&digest[..16])))
    }
}

/// A view answered as JSON with its entity tag.
#[derive(Debug)]
pub struct Tagged<T> {
    tag: EntityTag,
    view: T,
}

impl<T: Serialize> Tagged<T> {
    /// `view`, tagged with the members the merge patch `Change` changes.
    #[must_use]
    pub fn of<Change: PartialSchema>(view: T) -> Self {
        Self::new(EntityTag::of::<Change>(&view), view)
    }

    /// `view`, tagged with `tag`.
    #[must_use]
    pub const fn new(tag: EntityTag, view: T) -> Self {
        Self { tag, view }
    }
}

impl<T: Serialize> IntoResponse for Tagged<T> {
    fn into_response(self) -> Response {
        let tag = HeaderValue::from_str(&self.tag.0).expect("a tag is visible ASCII");
        ([(header::ETAG, tag)], Json(self.view)).into_response()
    }
}

/// The entity tags of a request's `If-Match`, which a `PATCH` needs.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Header)]
pub struct IfMatch {
    /// The `ETag` of the resource as the client read it, from its `GET` or
    /// its last change: the change is refused with `precondition_failed`
    /// when another has changed it since.
    #[param(rename = "If-Match", required = true)]
    tags: Option<String>,
}

impl IfMatch {
    /// Refuses unless the request's `If-Match` names `current`, the tag of
    /// the resource as it is now; with `precondition_required` when it has
    /// none. A weak tag names none, as strong comparison has it (RFC 9110,
    /// section 8.8.3.2).
    ///
    /// # Errors
    ///
    /// [`RequestError::PreconditionRequired`] and
    /// [`RequestError::PreconditionFailed`], as described.
    pub fn check(&self, current: &EntityTag) -> Result<(), RequestError> {
        let Some(tags) = &self.tags else {
            return Err(RequestError::PreconditionRequired);
        };
        if tags.trim() == "*" || tags.split(',').any(|named| named.trim() == current.0) {
            Ok(())
        } else {
            Err(RequestError::PreconditionFailed)
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for IfMatch {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> impl Future<Output = Result<Self, Infallible>> + Send {
        // A field of several lines is one list (RFC 9110, section 5.3); one
        // that is not visible ASCII names no tag.
        let tags = parts
            .headers
            .get_all(header::IF_MATCH)
            .iter()
            .map(|line| line.to_str().unwrap_or_default())
            .collect::<Vec<_>>();
        std::future::ready(Ok(Self {
            tags: (!tags.is_empty()).then(|| tags.join(",")),
        }))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use utoipa::ToSchema;

    use super::*;

    /// A merge patch of the member `name` alone.
    #[derive(ToSchema)]
    #[expect(dead_code, reason = "read for its schema alone")]
    struct NameChange {
        name: Option<String>,
    }

    fn if_match(tags: Option<&str>) -> IfMatch {
        IfMatch {
            tags: tags.map(str::to_owned),
        }
    }

    #[test]
    fn tag_follows_the_members_a_change_changes_alone() {
        let tag = EntityTag::of::<NameChange>(&json!({ "name": "Ani", "state": "waiting" }));
        assert_eq!(
            tag,
            EntityTag::of::<NameChange>(&json!({ "state": "admitted", "name": "Ani" }))
        );
        assert_ne!(tag, EntityTag::of::<NameChange>(&json!({ "name": "Budi" })));
        assert_eq!(tag.0.len(), 24);
    }

    #[test]
    fn if_match_is_compared_strongly() {
        let current = EntityTag::of::<NameChange>(&json!({ "name": "Ani" }));
        let tag = &current.0;
        for named in [tag.clone(), format!("\"other\", {tag}"), "*".to_owned()] {
            assert!(if_match(Some(&named)).check(&current).is_ok());
        }
        for named in [format!("W/{tag}"), "\"other\"".to_owned()] {
            let refused = if_match(Some(&named)).check(&current);
            assert!(matches!(refused, Err(RequestError::PreconditionFailed)));
        }
        let refused = if_match(None).check(&current);
        assert!(matches!(refused, Err(RequestError::PreconditionRequired)));
    }
}
