//! What the kernel answers, for a stand-in that answers in its place.

use serde_json::{Value, json};

use crate::documented::DESCRIPTION;

/// `given` as the kernel answers it by the schema `schema` of
/// `docs/kernel-api/openapi.json`. A member that the kernel always gives and
/// `given` leaves out is empty, `false`, the least number, or the first value
/// that it can have. One of several forms, such as an `EventActor`, is given
/// whole.
///
/// # Panics
///
/// Panics if the description has no such schema.
#[must_use]
pub fn answer(schema: &str, given: Value) -> Value {
    let schema = DESCRIPTION["components"]["schemas"].get(schema);
    completed(schema.expect("a schema of the description"), given)
}

fn completed(schema: &Value, mut given: Value) -> Value {
    let schema = resolved(schema);
    for part in schema["allOf"].as_array().into_iter().flatten() {
        given = completed(part, given);
    }
    match &mut given {
        Value::Object(members) => {
            let required = schema["required"].as_array().into_iter().flatten();
            for name in required.filter_map(Value::as_str) {
                let member = members.entry(name);
                member.or_insert_with(|| blank(resolved(&schema["properties"][name])));
            }
            for (name, member) in members {
                *member = completed(&schema["properties"][name], member.take());
            }
        }
        Value::Array(entries) => {
            for entry in entries {
                *entry = completed(&schema["items"], entry.take());
            }
        }
        _ => {}
    }
    given
}

/// The schema that `schema` refers to, or itself.
fn resolved(schema: &Value) -> &Value {
    let referred = schema["$ref"].as_str().map(|name| &name[1..]);
    referred.map_or(schema, |name| DESCRIPTION.pointer(name).expect("a schema"))
}

fn blank(schema: &Value) -> Value {
    if let Some(first) = schema["enum"].get(0) {
        return first.clone();
    }
    match schema["type"].as_str() {
        Some("array") => json!([]),
        Some("boolean") => json!(false),
        Some("integer" | "number") => schema["minimum"].clone(),
        Some("string") if schema["format"] == "date-time" => json!("2026-12-05T10:00:00Z"),
        Some("string") => json!(""),
        _ => json!({}),
    }
}
