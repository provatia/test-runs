//! JSON merge patches (RFC 7396): the body of a `PATCH` request, and the
//! change it makes.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::marker::PhantomData;

use axum::extract::{FromRequest, Request};
use axum::response::IntoResponse;
use serde::Serialize;
use serde_json::{Map, Value};
use utoipa::openapi::schema::{AnyOfBuilder, Object, ObjectBuilder, OneOfBuilder, Schema, Type};
use utoipa::openapi::{Ref, RefOr};
use utoipa::{PartialSchema, ToSchema};

use crate::body::{MERGE_PATCH, declared_media_type};
use crate::error::RequestError;
use crate::members::{Members, json_pointer, members_of};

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

/// What a merge patch gives a member that is an object, a `T`: the members in
/// it take the place of the object's, `null` removes one, and those left out
/// stay. The body of the request names it by an alias, such as
/// `type UpdateRank = ObjectPatch<Rank>`, the name its schema has as well.
#[derive(Debug, Clone)]
pub struct ObjectPatch<T> {
    /// The name of the member.
    name: &'static str,
    /// The patch, an object.
    patch: Value,
    object: PhantomData<T>,
}

impl<T: Serialize> ObjectPatch<T> {
    /// What `members`, a merge patch, gives the member `name`, when it is
    /// present. `read` reads the object whole, as it reads one that a request
    /// states anew: each fault it finds that no object held would mend is
    /// recorded.
    pub fn read<E: From<RequestError>>(
        members: &mut Members<E>,
        name: &'static str,
        read: impl FnOnce(&mut Members<E>) -> Option<T>,
    ) -> Option<Self> {
        let patch = members.optional(name, members_of)?;
        members.read_nested(patch.clone(), &[name], true, read);
        Some(Self {
            name,
            patch: Value::Object(patch),
            object: PhantomData,
        })
    }

    /// What the patch gives at the JSON pointer `place` within the object.
    #[must_use]
    pub fn given(&self, place: &str) -> Option<&Value> {
        self.patch.pointer(place)
    }

    /// What the patch makes of the object `held`, if any, which `read` reads
    /// whole, as in [`Self::read`].
    ///
    /// # Errors
    ///
    /// Refuses the request as [`RequestError::Invalid`], naming each member
    /// of the object that is then missing, invalid, or unknown.
    ///
    /// # Panics
    ///
    /// Panics if `held` is not written as JSON, which every view is.
    pub fn made_to<E: From<RequestError>>(
        &self,
        held: Option<&T>,
        read: impl FnOnce(&mut Members<E>) -> Option<T>,
    ) -> Result<T, E> {
        let mut changed = serde_json::to_value(held).expect("a view is written as JSON");
        merge_patch(&mut changed, &self.patch);
        let Value::Object(changed) = changed else {
            unreachable!("a patch that is an object makes one");
        };
        let mut members = Members::of(changed, json_pointer(&[self.name]));
        let value = read(&mut members);
        members.finish(value)
    }
}

impl<T: ToSchema> PartialSchema for ObjectPatch<T> {
    fn schema() -> RefOr<Schema> {
        let mut described = Vec::new();
        T::schemas(&mut described);
        patch_schema((&T::name(), &T::schema()), &described, &mut Vec::new())
    }
}

impl<T: ToSchema> ToSchema for ObjectPatch<T> {
    fn name() -> Cow<'static, str> {
        patch_name(&T::name()).into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        let mut described = Vec::new();
        T::schemas(&mut described);
        patch_schema((&T::name(), &T::schema()), &described, schemas);
        schemas.append(&mut described);
    }
}

/// The name of the schema of a merge patch of the object `name`.
fn patch_name(name: &str) -> String {
    format!("Update{name}")
}

/// The schema of a merge patch of the object `name`, which `object` describes:
/// each member may be left out, and takes `null` where the object can be
/// without it. That of an object within, one of `described`, joins `patches`.
fn patch_schema(
    (name, object): (&str, &RefOr<Schema>),
    described: &[(String, RefOr<Schema>)],
    patches: &mut Vec<(String, RefOr<Schema>)>,
) -> RefOr<Schema> {
    let Some(mut patch) = members_described(object) else {
        return object.clone();
    };
    let needed = std::mem::take(&mut patch.required);
    let removes = if patch
        .properties
        .keys()
        .all(|member| needed.contains(member))
    {
        ""
    } else {
        ", and `null` removes one"
    };
    patch.description = Some(format!(
        "What a merge patch changes of `{name}`: a member left out stays{removes}."
    ));
    for (member, schema) in &mut patch.properties {
        if let RefOr::Ref(reference) = schema
            && let Some((within, object)) = described.iter().find(|(within, _)| {
                reference.ref_location == Ref::from_schema_name(within).ref_location
            })
            && members_described(object).is_some()
        {
            let within_patch = patch_schema((within, object), described, patches);
            reference.ref_location = Ref::from_schema_name(patch_name(within)).ref_location;
            patches.push((patch_name(within), within_patch));
        }
        if !needed.contains(member) {
            let null = ObjectBuilder::new().schema_type(Type::Null);
            *schema = OneOfBuilder::new().item(schema.clone()).item(null).into();
        }
    }
    patch.into()
}

/// The object that `schema` describes, if it is one with a member: one that
/// has one of several forms has the members of each, and needs those that
/// every form needs.
fn members_described(schema: &RefOr<Schema>) -> Option<Object> {
    let forms = match schema {
        RefOr::T(Schema::Object(object)) if !object.properties.is_empty() => {
            return Some(object.clone());
        }
        RefOr::T(Schema::OneOf(forms)) => &forms.items,
        _ => return None,
    };
    let forms: Vec<Object> = forms.iter().map(members_described).collect::<Option<_>>()?;
    let members: BTreeSet<&String> = forms
        .iter()
        .flat_map(|form| form.properties.keys())
        .collect();
    let mut object = ObjectBuilder::new();
    for member in members {
        let schemas: Vec<RefOr<Schema>> = forms
            .iter()
            .filter_map(|form| form.properties.get(member).cloned())
            .collect();
        let schema = match <[_; 1]>::try_from(schemas) {
            Ok([alone]) => alone,
            Err(several) => several
                .into_iter()
                .fold(AnyOfBuilder::new(), AnyOfBuilder::item)
                .into(),
        };
        object = object.property(member, schema);
        if forms.iter().all(|form| form.required.contains(member)) {
            object = object.required(member);
        }
    }
    Some(object.build())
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
    use serde_json::json;

    use super::*;
    use crate::member;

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

    /// An object with a member it needs, one it can be without, and another
    /// object.
    #[derive(Debug, Serialize, ToSchema)]
    struct Rank {
        outcome: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schema(nullable = false)]
        cut: Option<Cut>,
    }

    #[derive(Debug, Serialize, ToSchema)]
    struct Cut {
        places: u64,
    }

    /// The rank whose members `rank` holds.
    fn stated(rank: &mut Members<RequestError>) -> Option<Rank> {
        let outcome = rank.required("outcome", member::string);
        let cut = rank.optional_object("cut", |cut| {
            let places = cut.required("places", |value| value.as_u64().ok_or("no number".into()));
            places.map(|places| Cut { places })
        });
        outcome.map(|outcome| Rank { outcome, cut })
    }

    /// The patch of the member `rank` of a request, or the refusal of it.
    fn read(rank: &Value) -> Result<ObjectPatch<Rank>, RequestError> {
        let body = Map::from_iter([("rank".to_owned(), rank.clone())]);
        let mut members = Members::of(body, String::new());
        let patch = ObjectPatch::read(&mut members, "rank", stated);
        members.finish(patch)
    }

    #[test]
    fn an_object_keeps_what_its_patch_leaves_out_and_is_refused_without_what_it_needs() {
        let held = Rank {
            outcome: "SKD".to_owned(),
            cut: Some(Cut { places: 3 }),
        };
        let made = |held: Option<&Rank>, patch: &Value| read(patch)?.made_to(held, stated);
        for (patch, changed) in [
            (
                json!({}),
                json!({ "outcome": "SKD", "cut": { "places": 3 } }),
            ),
            (
                json!({ "outcome": "SKB" }),
                json!({ "outcome": "SKB", "cut": { "places": 3 } }),
            ),
            (
                json!({ "cut": { "places": 4 } }),
                json!({ "outcome": "SKD", "cut": { "places": 4 } }),
            ),
            (json!({ "cut": null }), json!({ "outcome": "SKD" })),
        ] {
            assert_eq!(json!(made(Some(&held), &patch).expect("a rank")), changed);
        }
        for (held, patch, fault) in [
            (None, json!({ "cut": { "places": 1 } }), "/rank/outcome"),
            (Some(&held), json!({ "outcome": null }), "/rank/outcome"),
            (
                Some(&held),
                json!({ "cut": { "places": null } }),
                "/rank/cut/places",
            ),
            (Some(&held), json!({ "cuts": 1 }), "/rank/cuts"),
        ] {
            let Err(RequestError::Invalid(faults)) = made(held, &patch) else {
                panic!("{patch} is refused");
            };
            let faults: Vec<_> = faults.iter().map(|fault| fault.field.as_str()).collect();
            assert_eq!(faults, [fault]);
        }
    }

    #[test]
    fn a_patch_of_an_object_is_refused_for_each_fault_that_no_object_held_would_mend() {
        for (patch, faults) in [
            (json!({}), vec![]),
            (json!({ "cut": {} }), vec![]),
            (json!({ "cut": null }), vec![]),
            (
                json!({ "outcome": null, "cut": { "places": "3", "label": "" }, "cuts": 1 }),
                vec![
                    "/rank/outcome",
                    "/rank/cut/places",
                    "/rank/cut/label",
                    "/rank/cuts",
                ],
            ),
            (json!([]), vec!["/rank"]),
        ] {
            let found = match read(&patch) {
                Ok(_) => Vec::new(),
                Err(RequestError::Invalid(faults)) => faults,
                Err(error) => panic!("{patch}: {error:?}"),
            };
            let found: Vec<_> = found.iter().map(|fault| fault.field.as_str()).collect();
            assert_eq!(found, faults, "{patch}");
        }
    }

    #[test]
    fn a_patch_of_an_object_is_described_with_no_member_required_and_null_for_what_may_go() {
        let mut schemas = Vec::new();
        ObjectPatch::<Rank>::schemas(&mut schemas);
        let within = schemas.iter().find(|(name, _)| name == "UpdateCut");

        assert_eq!(ObjectPatch::<Rank>::name(), "UpdateRank");
        let patch = json!(ObjectPatch::<Rank>::schema());
        assert_eq!(patch.get("required"), None);
        assert_eq!(patch["properties"]["outcome"]["type"], "string");
        assert_eq!(
            patch["properties"]["cut"]["oneOf"],
            json!([{ "$ref": "#/components/schemas/UpdateCut" }, { "type": "null" }])
        );
        let (_, within) = within.expect("the patch of the cut");
        assert_eq!(json!(within).get("required"), None);
    }

    #[test]
    fn a_patch_of_an_object_of_several_forms_is_described_with_the_members_of_each() {
        let form = |kind: &str| {
            let kind = ObjectBuilder::new()
                .schema_type(Type::String)
                .enum_values(Some([kind]));
            ObjectBuilder::new().property("kind", kind).required("kind")
        };
        let minutes = ObjectBuilder::new().schema_type(Type::Integer);
        let forms: RefOr<Schema> = OneOfBuilder::new()
            .item(
                form("minutes")
                    .property("minutes", minutes)
                    .required("minutes"),
            )
            .item(form("unlimited"))
            .into();
        let patch = json!(patch_schema(("Time", &forms), &[], &mut Vec::new()));

        assert_eq!(patch.get("required"), None);
        assert_eq!(
            patch["properties"],
            json!({
                "kind": { "anyOf": [
                    { "type": "string", "enum": ["minutes"] },
                    { "type": "string", "enum": ["unlimited"] },
                ] },
                "minutes": { "oneOf": [{ "type": "integer" }, { "type": "null" }] },
            })
        );
    }
}
