//! The context of an examination's attempts: values of context variables,
//! which the kernel is given with each attempt the assessment platform starts
//! (`specs/platform/attempt-settings` "Context of the attempts"). The module
//! `held` checks that the test declares each variable, with its base type.

use std::collections::BTreeMap;

use provatia_api::{InvalidField, Members, json_pointer};
use provatia_kernel_client::QtiValue;
use serde::Serialize;
use serde_json::{Map, Value};
use thiserror::Error;
use utoipa::openapi::Ref;
use utoipa::openapi::schema::{Object, ObjectBuilder, OneOfBuilder, Schema, SchemaType, Type};

use crate::api::problem::ApiError;

/// The member that holds the values of context variables.
const CONTEXT_VALUES: &str = "context_values";

/// The merge patch of values that `members` gives as `context_values`, when it
/// is present: `null`, or an object, with a fault recorded for each variable
/// whose value is none whatever it is merged with.
pub(crate) fn read_patch(members: &mut Members<ApiError>) -> Option<Value> {
    let is_object = |value: &Value| value.is_null() || value.is_object();
    let patch = members.optional(CONTEXT_VALUES, |value| {
        if is_object(value) {
            Ok(value.clone())
        } else {
            Err("must be an object of values by context variable, or null".to_owned())
        }
    })?;
    for (variable, value) in patch.as_object().into_iter().flatten() {
        if !is_object(value) {
            let fault = ContextError::NoBinding(variable.clone()).to_string();
            members.fault_within(CONTEXT_VALUES, variable, &fault);
        }
    }
    Some(patch)
}

/// The schema of a merge patch of the values of context variables, which
/// `description` describes: by the variable's identifier, a value in the
/// JSON binding of QTI values, or `null` to remove it; or `null` in place of
/// the object.
pub(crate) fn values_patch_schema(description: &str) -> Object {
    let value = OneOfBuilder::new()
        .item(Ref::from_schema_name("QtiValue"))
        .item(ObjectBuilder::new().schema_type(Type::Null))
        .build();
    ObjectBuilder::new()
        .description(Some(description))
        .schema_type(SchemaType::from_iter([Type::Object, Type::Null]))
        .property_names(Some(ObjectBuilder::new().schema_type(Type::String)))
        .additional_properties(Some(Schema::OneOf(value)))
        .build()
}

/// How long the values of context variables may be: in bytes of their JSON,
/// and in JSON values, counted as those of a request's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContextBound {
    bytes: usize,
    values: usize,
}

/// The bound of an examination's values: the bound of a PNP document in
/// bytes, which each start of an attempt carries as well, and room for a few
/// variables, each a value or a list of hundreds. Read as values, 64 KiB of
/// records of empty objects took 6.4 MB, read for each examination of a list
/// and each candidate admitted; 1,000 values take about 0.5 MB. Chosen.
const OF_EXAMINATION: ContextBound = ContextBound {
    bytes: 65_536,
    values: 1_000,
};

/// The bound of an entry's values, which are read with the entry: room for
/// the subjects a candidate chose, a sixteenth of an examination's. Chosen.
pub(crate) const OF_ENTRY: ContextBound = ContextBound {
    bytes: 4_096,
    values: 100,
};

/// The value of each context variable an examination states, by identifier,
/// in the JSON binding of QTI values.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(into = "String")]
pub(crate) struct ContextValues(BTreeMap<String, QtiValue>);

impl ContextValues {
    /// The values the members of `values` hold.
    ///
    /// # Errors
    ///
    /// Refuses a value that is not of the form of the JSON binding of QTI
    /// values, naming its variable, and values longer than an examination's
    /// bound.
    pub(crate) fn read(values: Map<String, Value>) -> Result<Self, ContextError> {
        Self::read_within(values, OF_EXAMINATION)
    }

    /// The values the members of `values` hold, within `bound`.
    ///
    /// # Errors
    ///
    /// As [`Self::read`], with `bound`.
    fn read_within(values: Map<String, Value>, bound: ContextBound) -> Result<Self, ContextError> {
        if let Some((variable, _)) = values.iter().find(|(_, value)| !is_binding(value)) {
            return Err(ContextError::NoBinding(variable.clone()));
        }
        let values = Self(
            values
                .into_iter()
                .map(|(variable, value)| (variable, QtiValue(value)))
                .collect(),
        );
        let json = values.to_json();
        if json.len() > bound.bytes || !provatia_api::json_within(json.as_bytes(), bound.values) {
            return Err(ContextError::TooLong(bound));
        }
        Ok(values)
    }

    /// The values once `patch`, a JSON merge patch, is made to them.
    ///
    /// # Errors
    ///
    /// As [`Self::read`].
    pub(crate) fn patched(&self, patch: &Value) -> Result<Self, ContextError> {
        self.patched_within(patch, OF_EXAMINATION)
    }

    /// The values once `patch` is made to them, within `bound`.
    ///
    /// # Errors
    ///
    /// As [`Self::read_within`].
    pub(crate) fn patched_within(
        &self,
        patch: &Value,
        bound: ContextBound,
    ) -> Result<Self, ContextError> {
        let mut values = Value::Object(self.to_members());
        provatia_api::merge_patch(&mut values, patch);
        match values {
            Value::Object(values) => Self::read_within(values, bound),
            _ => Ok(Self::default()),
        }
    }

    /// These values, with those of `over` in the place of these for each
    /// variable `over` names, as an entry's take the place of its
    /// examination's.
    pub(crate) fn with(&self, over: &Self) -> Self {
        let mut values = self.0.clone();
        values.extend(
            over.0
                .iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
        Self(values)
    }

    /// Drops the value of each variable that is not `kept`.
    pub(crate) fn retain(&mut self, kept: impl Fn(&str) -> bool) {
        self.0.retain(|variable, _| kept(variable));
    }

    /// Whether no variable has a value.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The values by variable, as an attempt starts with them.
    pub(crate) fn by_variable(&self) -> BTreeMap<&str, &QtiValue> {
        self.0
            .iter()
            .map(|(variable, value)| (variable.as_str(), value))
            .collect()
    }

    /// The identifiers that the value of `variable` lists, as of the test parts
    /// a candidate chose; none where it has no such value.
    pub(crate) fn identifiers(&self, variable: &str) -> impl Iterator<Item = &str> {
        let value = self.0.get(variable);
        let listed = value.and_then(|value| value.0["list"]["identifier"].as_array());
        listed.into_iter().flatten().filter_map(Value::as_str)
    }

    /// The values as the members of a JSON object.
    pub(crate) fn to_members(&self) -> Map<String, Value> {
        self.0
            .iter()
            .map(|(variable, value)| (variable.clone(), value.0.clone()))
            .collect()
    }

    /// The values as the database holds them: the text of a JSON object
    /// whose members are in the order of their names.
    pub(crate) fn to_json(&self) -> String {
        Value::Object(self.to_members()).to_string()
    }
}

impl From<ContextValues> for String {
    /// The values as [`ContextValues::to_json`] writes them.
    fn from(values: ContextValues) -> Self {
        values.to_json()
    }
}

impl TryFrom<String> for ContextValues {
    type Error = serde_json::Error;

    /// The values `held` holds, as [`Self::to_json`] writes them.
    fn try_from(held: String) -> Result<Self, Self::Error> {
        serde_json::from_str(&held).map(Self)
    }
}

/// Values of context variables an examination does not take.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum ContextError {
    /// The value of the variable named is not of the form of the JSON
    /// binding.
    #[error(
        "must be a value in the JSON binding of QTI values, such as \
                 {{\"base\": {{\"string\": \"B2\"}}}}, of one base type"
    )]
    NoBinding(String),
    /// The values are longer than the bound.
    #[error(
        "must be at most {} bytes of JSON and hold at most {} values",
        .0.bytes,
        .0.values
    )]
    TooLong(ContextBound),
}

impl ContextError {
    /// The field at fault, in the member `context_values`.
    pub(crate) fn field(&self) -> InvalidField {
        let field = match self {
            Self::NoBinding(variable) => json_pointer(&[CONTEXT_VALUES, variable]),
            Self::TooLong(_) => json_pointer(&[CONTEXT_VALUES]),
        };
        InvalidField::new(field, self.to_string())
    }
}

/// Whether `value` has the form of a value in the JSON binding: an object
/// whose one member is `base` or `list`, each `null` or an object of one
/// member, its base type, or `record`, `null` or an array.
fn is_binding(value: &Value) -> bool {
    let Some(value) = value.as_object().filter(|value| value.len() == 1) else {
        return false;
    };
    let of_one_type =
        |held: &Value| held.is_null() || held.as_object().is_some_and(|typed| typed.len() == 1);
    value.iter().all(|(member, held)| match member.as_str() {
        "base" | "list" => of_one_type(held),
        "record" => held.is_null() || held.is_array(),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The values the object `values` holds.
    fn read(values: &Value) -> Result<ContextValues, ContextError> {
        ContextValues::read(values.as_object().expect("an object").clone())
    }

    #[test]
    fn values_of_the_binding_are_read_and_written_back() {
        let values = json!({
            "COHORT": { "base": { "string": "B2" } },
            "EMPTY": { "base": null },
            "FIELDS": { "record": [{ "name": "A", "base": { "integer": 1 } }] },
            "TERMS": { "list": { "identifier": ["A", "B"] } },
        });
        let read = read(&values).expect("values of the binding");
        assert_eq!(Value::Object(read.to_members()), values);
        assert_eq!(
            ContextValues::try_from(read.to_json()).expect("the stored form"),
            read
        );
    }

    #[test]
    fn a_value_of_no_binding_is_refused_naming_its_variable() {
        for value in [
            json!("B2"),
            json!(null),
            json!({}),
            json!({ "base": "B2" }),
            json!({ "base": { "string": "B2", "integer": 2 } }),
            json!({ "record": { "name": "A" } }),
            json!({ "value": { "string": "B2" } }),
        ] {
            assert_eq!(
                read(&json!({ "COHORT": value })),
                Err(ContextError::NoBinding("COHORT".to_owned())),
                "{value}"
            );
        }
        let long = json!({ "COHORT": { "base": { "string": "a".repeat(OF_EXAMINATION.bytes) } } });
        assert_eq!(read(&long), Err(ContextError::TooLong(OF_EXAMINATION)));
        // The values, the variable's value, and its record are three of them.
        let fields = |count: usize| json!({ "FIELDS": { "record": vec![json!({}); count] } });
        assert!(read(&fields(OF_EXAMINATION.values - 3)).is_ok());
        assert_eq!(
            read(&fields(OF_EXAMINATION.values - 2)),
            Err(ContextError::TooLong(OF_EXAMINATION))
        );
    }

    /// platform/entries#Context of an entry too long
    #[test]
    fn an_entrys_values_are_bounded_to_4096_bytes_and_100_values() {
        let within = |values: &Value| {
            ContextValues::read_within(values.as_object().expect("an object").clone(), OF_ENTRY)
        };
        // Of {"S":{"base":{"string":"…"}}}, the text is 28 bytes besides.
        let text = |length: usize| json!({ "S": { "base": { "string": "a".repeat(length) } } });
        assert!(within(&text(4_096 - 28)).is_ok());
        assert_eq!(
            within(&text(4_096 - 27)),
            Err(ContextError::TooLong(OF_ENTRY))
        );
        let fields = |count: usize| json!({ "FIELDS": { "record": vec![json!({}); count] } });
        assert!(within(&fields(100 - 3)).is_ok());
        assert_eq!(
            within(&fields(100 - 2)),
            Err(ContextError::TooLong(OF_ENTRY))
        );
    }

    #[test]
    fn an_entrys_values_take_the_place_of_the_examinations() {
        let examination = read(&json!({
            "COHORT": { "base": { "string": "B2" } },
            "ROOM": { "base": { "integer": 3 } },
        }))
        .expect("values of the binding");
        let entry = read(&json!({ "COHORT": { "base": { "string": "C1" } } }))
            .expect("values of the binding");
        assert_eq!(
            Value::Object(examination.with(&entry).to_members()),
            json!({
                "COHORT": { "base": { "string": "C1" } },
                "ROOM": { "base": { "integer": 3 } },
            })
        );
    }

    #[test]
    fn a_patch_replaces_adds_and_removes_variables() {
        let values = read(&json!({
            "COHRT": { "base": { "string": "B2" } },
            "ROOM": { "base": { "integer": 3 } },
        }))
        .expect("values of the binding");
        let patched = values
            .patched(&json!({
                "COHRT": null,
                "COHORT": { "base": { "string": "B2" } },
                "ROOM": { "base": { "integer": 4 } },
            }))
            .expect("values of the binding");
        assert_eq!(
            Value::Object(patched.to_members()),
            json!({
                "COHORT": { "base": { "string": "B2" } },
                "ROOM": { "base": { "integer": 4 } },
            })
        );
        assert_eq!(values.patched(&Value::Null), Ok(ContextValues::default()));
        assert_eq!(
            values.patched(&json!({ "ROOM": { "base": { "string": "B2" } } })),
            Err(ContextError::NoBinding("ROOM".to_owned())),
            "a merge keeps the value of the earlier base type"
        );
    }
}
