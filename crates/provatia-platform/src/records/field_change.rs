//! What a change gave other values, as its audit record tells it: each field
//! by its place, and its value before and after where that says nothing of a
//! person (`specs/platform/audit` "Changes named by their fields").

use std::collections::{BTreeMap, BTreeSet};

use provatia_api::json_pointer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use utoipa::ToSchema;

use crate::examinations::context::CONTEXT_VALUES;

/// A field of a resource that a change gave another value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = AuditedField)]
pub(crate) struct FieldChange {
    /// Its place in the resource, as a JSON Pointer: `/ends_at`,
    /// `/rooms/0/closes_at`, or `/additional_seconds/P1`.
    pub(crate) field: String,
    /// Its value before: a time, a number, a choice, a staff member's roles,
    /// the QTI identifier of deleted content, or, of a room or a test part that
    /// is gone, an object of its times, empty if it had none of its own. Absent
    /// where there was none, and, with `after`, where the record names the
    /// field alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) before: Option<Value>,
    /// Its value after, as `before` gives the one before.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) after: Option<Value>,
}

impl FieldChange {
    /// The field at the place `field`, named without its values.
    pub(crate) fn alone(field: String) -> Self {
        Self {
            field,
            before: None,
            after: None,
        }
    }
}

/// The lists whose objects are told apart by one of their members, each with
/// that member. Any other list is named alone.
const TOLD_APART: [(&str, &str); 2] = [("part_schedule", "test_part"), ("rooms", "name")];

/// The fields in which the states `before` and `after` of a resource differ.
/// An object is compared member by member, but for the value of a context
/// variable, which is one, and a list of [`TOLD_APART`] as [`compare_each`]
/// says. A field has its values if `is_told` takes its name: its place,
/// without the indexes of lists, as `rooms/closes_at`.
pub(crate) fn between(
    before: &Value,
    after: &Value,
    is_told: &impl Fn(&str) -> bool,
) -> Vec<FieldChange> {
    compare(("", ""), (before, after), is_told)
}

/// The fields in which the two values of what is at `place`, of the name
/// `name`, differ.
fn compare(
    (place, name): (&str, &str),
    values: (&Value, &Value),
    is_told: &impl Fn(&str) -> bool,
) -> Vec<FieldChange> {
    let is_of_variable = name
        .strip_prefix(CONTEXT_VALUES)
        .is_some_and(|of| !of.is_empty());
    match values {
        (before, after) if before == after => Vec::new(),
        (Value::Object(before), Value::Object(after)) if !is_of_variable => {
            let members: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
            let of = |state: &Map<String, Value>, member: &str| {
                state.get(member).cloned().unwrap_or_default()
            };
            (members.into_iter())
                .flat_map(|member| {
                    let place = format!("{place}{}", json_pointer(&[member]));
                    let name = format!("{name}/{member}");
                    let values = (&of(before, member), &of(after, member));
                    compare((&place, name.trim_start_matches('/')), values, is_told)
                })
                .collect()
        }
        (before, after) => {
            if let Some((_, key)) = TOLD_APART.iter().find(|(list, _)| *list == name) {
                return compare_each((place, name), key, (before, after), is_told);
            }
            let told = |value: &Value| (is_told(name) && !value.is_null()).then(|| value.clone());
            vec![FieldChange {
                field: place.to_owned(),
                before: told(before),
                after: told(after),
            }]
        }
    }
}

/// What changed of the list at `place`, of the name `name`, whose objects the
/// member `key` tells apart: each that is gone, at its place before, and each
/// that is new, at its place after, with the values told of it; and the fields
/// of each that stayed, at its place after. A list in another order alone is
/// named alone.
fn compare_each(
    (place, name): (&str, &str),
    key: &str,
    (before, after): (&Value, &Value),
    is_told: &impl Fn(&str) -> bool,
) -> Vec<FieldChange> {
    let [before, after] = [before, after].map(|list| list.as_array().into_iter().flatten());
    let at = |index| format!("{place}/{index}");
    let told = |object: &Value| -> Value {
        (object.as_object().into_iter().flatten())
            .filter(|(member, _)| is_told(&format!("{name}/{member}")))
            .map(|(member, value)| (member.clone(), value.clone()))
            .collect()
    };
    let former: BTreeMap<_, _> = (before.clone())
        .map(|object| (object[key].as_str(), object))
        .collect();
    let held: BTreeSet<_> = after.clone().map(|object| object[key].as_str()).collect();
    let gone = (before.enumerate())
        .filter(|(_, object)| !held.contains(&object[key].as_str()))
        .map(|(index, object)| FieldChange {
            before: Some(told(object)),
            ..FieldChange::alone(at(index))
        });
    let others = after.enumerate().flat_map(|(index, object)| {
        if let Some(former) = former.get(&object[key].as_str()) {
            return compare((&at(index), name), (former, object), is_told);
        }
        vec![FieldChange {
            after: Some(told(object)),
            ..FieldChange::alone(at(index))
        }]
    });
    let mut changes: Vec<_> = gone.chain(others).collect();
    if changes.is_empty() {
        changes.push(FieldChange::alone(place.to_owned()));
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn a_field_is_named_by_its_place_and_told_by_its_name() {
        let before = json!({
            "title": "Mock",
            "ends_at": "2027-01-11T03:00:00Z",
            "keys": ["a"],
            "marking": { "markers": 1 },
            "context_values": { "COHORT": { "base": { "string": "B1" } }, "TERM": 1 },
        });
        let after = json!({
            "title": "Mock 2",
            "keys": ["a", "b"],
            "marking": { "markers": 2 },
            "context_values": { "COHORT": { "base": { "string": "B2" } }, "TERM": 1 },
        });
        let told = ["ends_at", "marking/markers"];

        assert_eq!(
            json!(between(&before, &after, &|name| told.contains(&name))),
            json!([
                { "field": "/context_values/COHORT" },
                { "field": "/ends_at", "before": "2027-01-11T03:00:00Z" },
                { "field": "/keys" },
                { "field": "/marking/markers", "before": 1, "after": 2 },
                { "field": "/title" },
            ])
        );
        assert_eq!(json!(between(&after, &after, &|_| true)), json!([]));
    }

    /// platform/audit#Room taken out and another added
    #[test]
    fn a_room_is_compared_with_itself_wherever_it_stands() {
        let rooms = |rooms: &[(&str, &str)]| {
            let room =
                |(name, closes_at): &(&str, &str)| json!({ "name": name, "closes_at": closes_at });
            json!({ "rooms": rooms.iter().map(room).collect::<Vec<_>>() })
        };
        let told = |before: &[(&str, &str)], after: &[(&str, &str)]| {
            let is_told = |name: &str| name == "rooms/closes_at";
            json!(between(&rooms(before), &rooms(after), &is_told))
        };
        let [one, two, three, four] = [
            ("Lab 1", "08:10"),
            ("Lab 2", "08:20"),
            ("Lab 3", "08:30"),
            ("Lab 4", "08:40"),
        ];

        assert_eq!(
            told(&[one, two, three], &[two, three, four]),
            json!([
                { "field": "/rooms/0", "before": { "closes_at": "08:10" } },
                { "field": "/rooms/2", "after": { "closes_at": "08:40" } },
            ])
        );
        assert_eq!(
            told(&[one, two], &[four, ("Lab 2", "08:25"), one]),
            json!([
                { "field": "/rooms/0", "after": { "closes_at": "08:40" } },
                { "field": "/rooms/1/closes_at", "before": "08:20", "after": "08:25" },
            ])
        );
        assert_eq!(
            told(&[one, two], &[two, one]),
            json!([{ "field": "/rooms" }])
        );
    }
}
