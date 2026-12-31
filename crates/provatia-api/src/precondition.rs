//! Changes made on the resource as its client read it (RFC 9110, section
//! 13.1.1): the entity tag a `GET` and a `PATCH` answer with, and the
//! `If-Match` every `PATCH` carries (`specs/services/api-conventions`
//! "Changes made on what was read"), and each request that replaces a score
//! (`specs/platform/results` "Scores replaced as they were read"). One that
//! supplies the kernel with scores may carry it (`specs/kernel/results`
//! "Scores supplied on what was read"), and so may one that publishes an
//! examination (`specs/platform/examinations` "Publication of what was read"),
//! deletes content (`specs/platform/item-bank` "Deletion of what was read"),
//! or gives an examination a list of candidates (`specs/platform/entries` "List
//! taken as it was looked at").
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntityTag(String);

impl EntityTag {
    /// The tag of `view`, of the members of the merge patch `Change` that it
    /// holds. One that no view holds, such as a secret, is not in it: the tag
    /// of its resource is made with [`of_value`](Self::of_value), of this one
    /// and of what changes with that member.
    ///
    /// # Panics
    ///
    /// Panics if `view` or `Change` is no JSON object, which every view and
    /// every merge patch is.
    #[must_use]
    pub fn of<Change: PartialSchema>(view: &impl Serialize) -> Self {
        Self::of_value(&changed_members::<Change>(view))
    }

    /// The tag of a resource of which a request changes `value`, which holds
    /// no map without an order.
    ///
    /// # Panics
    ///
    /// Panics if `value` is not written as JSON, which every view is.
    #[must_use]
    pub fn of_value(value: &impl Serialize) -> Self {
        let written = serde_json::to_vec(value).expect("a view is written as JSON");
        Self::of_digest(&Sha256::digest(written).into())
    }

    /// The tag of a resource whose SHA-256 digest is `digest`.
    #[must_use]
    pub fn of_digest(digest: &[u8; 32]) -> Self {
        Self(format!("\"{}\"", URL_SAFE_NO_PAD.encode(&digest[..16])))
    }
}

/// The members of `view` that the merge patch `Change` changes, ordered by
/// their names, so that a tag of them does not follow the order in the view.
///
/// # Panics
///
/// Panics if `view` or `Change` is no JSON object, which every view and
/// every merge patch is.
#[must_use]
pub fn changed_members<Change: PartialSchema>(view: &impl Serialize) -> BTreeMap<String, Value> {
    let Ok(Value::Object(mut members)) = serde_json::to_value(view) else {
        unreachable!("a view is a JSON object");
    };
    let RefOr::T(Schema::Object(change)) = Change::schema() else {
        unreachable!("a merge patch is a JSON object");
    };
    change
        .properties
        .keys()
        .filter_map(|name| members.remove_entry(name))
        .collect()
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

    /// The view without its tag, for who reads it and changes nothing.
    #[must_use]
    pub fn into_view(self) -> T {
        self.view
    }
}

impl<T: Serialize> IntoResponse for Tagged<T> {
    fn into_response(self) -> Response {
        let tag = HeaderValue::from_str(&self.tag.0).expect("a tag is visible ASCII");
        ([(header::ETAG, tag)], Json(self.view)).into_response()
    }
}

/// The entity tags of a request's `If-Match`, which a conditional request
/// needs.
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
    /// The condition, if the request has one, where it may be made without.
    #[must_use]
    pub fn given(self) -> Option<Self> {
        self.tags.is_some().then_some(self)
    }

    /// Refuses unless the request's `If-Match` names `current`, the tag of
    /// the resource as it is now, or is `*`, which names any; with
    /// `precondition_required` when it has none. A weak tag names none, as
    /// strong comparison has it (RFC 9110, section 8.8.3.2).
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

    /// As [`check`](Self::check), for a `PUT` that `is_carried_out` when the
    /// resource holds already what it puts there: whoever got no answer sends
    /// it again with the tag it was made on, and is answered as at first
    /// (RFC 9110, section 13.1.1).
    ///
    /// # Errors
    ///
    /// As [`check`](Self::check).
    pub fn check_put(&self, current: &EntityTag, is_carried_out: bool) -> Result<(), RequestError> {
        match self.check(current) {
            Err(RequestError::PreconditionFailed) if is_carried_out => Ok(()),
            checked => checked,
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

    #[test]
    fn a_put_that_is_carried_out_already_needs_a_tag_but_not_the_current_one() {
        let current = EntityTag::of_value(&"0.7");
        let before = if_match(Some(&EntityTag::of_value(&"0.4").0));
        assert!(before.check_put(&current, true).is_ok());
        let refused = before.check_put(&current, false);
        assert!(matches!(refused, Err(RequestError::PreconditionFailed)));
        let refused = if_match(None).check_put(&current, true);
        assert!(matches!(refused, Err(RequestError::PreconditionRequired)));
    }
}
