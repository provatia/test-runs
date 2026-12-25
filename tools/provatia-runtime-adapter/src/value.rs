//! Values of variables in requests.

use std::collections::BTreeMap;

use provatia_qti::{BaseType, Cardinality, File, Identifier, VariableValue, binding};
use serde_json::{Map, Value as Json};

use crate::Refusal;

/// The cardinality and the base type of a value or a variable.
pub(crate) type Type = (Cardinality, Option<BaseType>);

/// The value `json` binds, read as `declared` states the type of its
/// variable. A value of another type, or of a variable nothing declares, is
/// read by its own form, for the runtime to reject.
pub(crate) fn bound(json: &Json, declared: Option<Type>) -> Result<VariableValue, Refusal> {
    declared
        .and_then(|declared| read(json, declared).ok())
        .map_or_else(|| read(json, own_type(json)), Ok)
        .map_err(|error| Refusal::Error(format!("{json}: {error}")))
}

/// The value of each variable of `values`, whose types `declared` gives, as
/// [`bound`] reads it.
pub(crate) fn bound_each(
    values: BTreeMap<Identifier, Json>,
    declared: impl Fn(&Identifier) -> Option<Type>,
) -> Result<BTreeMap<Identifier, VariableValue>, Refusal> {
    values
        .into_iter()
        .map(|(variable, json)| {
            let value = bound(&json, declared(&variable))?;
            Ok((variable, value))
        })
        .collect()
}

fn read(
    json: &Json,
    (cardinality, base_type): Type,
) -> Result<VariableValue, binding::BindingError> {
    binding::from_json_with_files(json, cardinality, base_type, &mut file)
}

/// The type `json` has by its form, in which a multiple and an ordered value
/// look alike.
fn own_type(json: &Json) -> Type {
    let base_type = |held: &Json| {
        let (token, _) = held.as_object()?.iter().next()?;
        BaseType::from_token(token)
    };
    if json.get("record").is_some() {
        (Cardinality::Record, None)
    } else if let Some(list) = json.get("list") {
        (Cardinality::Multiple, base_type(list))
    } else {
        (Cardinality::Single, base_type(&json["base"]))
    }
}

/// The file `json` binds, which no store holds: what it holds stands for its
/// reference.
fn file(json: &Map<String, Json>) -> Option<File> {
    let member = |name| json.get(name).and_then(Json::as_str);
    Some(File {
        reference: member("data")?.to_owned(),
        media_type: member("mime")?.parse().ok()?,
        name: member("name").map(str::to_owned),
    })
}
