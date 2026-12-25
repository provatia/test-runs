//! Reading a value from its JSON binding.

use serde_json::{Map, Value as Json};

use super::{BindingError, BindingMember, duration, float};
use crate::variable_value::{File, Single, VariableValue, repeated_field};
use crate::{BaseType, Cardinality, Identifier, Pair, Point};

/// The length of the excerpt of the JSON found that a [`BindingError`]
/// keeps: enough to recognise a value, and bounded so that an error never
/// repeats a large input whole.
const EXCERPT_CHARACTERS: usize = 80;

/// Reads the binding of a value of a variable with `cardinality` and
/// `base_type`.
///
/// ```
/// use provatia_qti::binding::{self, BindingError};
/// use provatia_qti::{BaseType, Cardinality, Single, VariableValue};
///
/// let infinity = serde_json::json!({ "base": { "float": "INF" } });
/// let score = binding::from_json(&infinity, Cardinality::Single, Some(BaseType::Float))?;
/// assert_eq!(score, VariableValue::Single(Single::Float(f64::INFINITY)));
/// let integer = serde_json::json!({ "base": { "integer": 1 } });
/// assert_eq!(
///     binding::from_json(&integer, Cardinality::Single, Some(BaseType::Float)),
///     Err(BindingError::NotABase {
///         base_type: BaseType::Float,
///         found: r#"{"integer":1}"#.to_owned()
///     })
/// );
/// # Ok::<(), binding::BindingError>(())
/// ```
///
/// # Errors
///
/// Returns why `json` is not such a binding; a file value is not read
/// ([`BindingError::File`]).
pub fn from_json(
    json: &Json,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
) -> Result<VariableValue, BindingError> {
    read(json, cardinality, base_type, None)
}

/// Reads the binding of a value of a variable with `cardinality` and
/// `base_type` as [`from_json`] does, each file value by `file`, which
/// takes the object that binds it, of `data`, `mime`, and `name`, and gives
/// the file it holds by reference, the caller storing its octets; or
/// `None` when the object binds no file.
///
/// # Errors
///
/// Returns why `json` is not such a binding, a file object that `file`
/// reads no file from among the reasons.
pub fn from_json_with_files(
    json: &Json,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
    file: &mut dyn FnMut(&Map<String, Json>) -> Option<File>,
) -> Result<VariableValue, BindingError> {
    read(json, cardinality, base_type, Some(file))
}

/// A reader of file values, which only the caller that stores their octets
/// gives.
type FileReader<'f> = Option<&'f mut dyn FnMut(&Map<String, Json>) -> Option<File>>;

/// Reads the binding of a value of a variable with `cardinality` and
/// `base_type`, each file value by `file` when it is given.
fn read(
    json: &Json,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
    mut file: FileReader<'_>,
) -> Result<VariableValue, BindingError> {
    let object = json
        .as_object()
        .ok_or_else(|| BindingError::NotAnObject(excerpt(json)))?;
    let (member, content) = match object.iter().next() {
        Some((member, content)) if object.len() == 1 => (member.as_str(), content),
        _ => return Err(BindingError::NotOneMember(excerpt(json))),
    };
    let expected = BindingMember::of(cardinality);
    if member != expected.token() {
        return Err(BindingError::WrongMember {
            cardinality,
            expected,
            found: member.chars().take(EXCERPT_CHARACTERS).collect(),
        });
    }
    if content.is_null() {
        return Ok(VariableValue::Null);
    }
    let value = match cardinality {
        Cardinality::Single => {
            let base_type = base_type.ok_or(BindingError::NoBaseType(cardinality))?;
            VariableValue::Single(read_base(content, base_type, &mut file)?)
        }
        Cardinality::Multiple | Cardinality::Ordered => {
            let base_type = base_type.ok_or(BindingError::NoBaseType(cardinality))?;
            let list = content
                .as_object()
                .filter(|list| list.len() == 1)
                .and_then(|list| list.get(base_type.token()))
                .and_then(Json::as_array)
                .ok_or_else(|| BindingError::NotAList {
                    base_type,
                    found: excerpt(content),
                })?;
            let singles = list
                .iter()
                .map(|item| read_bare(item, base_type, &mut file))
                .collect::<Result<Vec<_>, _>>()?;
            if cardinality == Cardinality::Multiple {
                VariableValue::Multiple(singles)
            } else {
                VariableValue::Ordered(singles)
            }
        }
        Cardinality::Record => {
            let fields = content
                .as_array()
                .ok_or_else(|| BindingError::NotARecord(excerpt(content)))?;
            let fields = fields
                .iter()
                .map(|field| read_field(field, &mut file))
                .collect::<Result<Vec<_>, BindingError>>()?;
            if let Some(name) = repeated_field(&fields) {
                return Err(BindingError::RepeatedField(name.clone()));
            }
            VariableValue::Record(
                fields
                    .into_iter()
                    .filter_map(|(name, value)| Some((name, value?)))
                    .collect(),
            )
        }
    };
    Ok(value.normalized())
}

/// Parses an object keyed by `base_type`, the inverse of
/// [`base`](super::base).
fn read_base(
    content: &Json,
    base_type: BaseType,
    file: &mut FileReader<'_>,
) -> Result<Single, BindingError> {
    let value = content
        .as_object()
        .filter(|object| object.len() == 1)
        .and_then(|object| object.get(base_type.token()))
        .ok_or_else(|| BindingError::NotABase {
            base_type,
            found: excerpt(content),
        })?;
    read_bare(value, base_type, file)
}

/// Parses a value of `base_type` without its key, the inverse of
/// [`bare`](super::bare), a file by `file`.
fn read_bare(
    value: &Json,
    base_type: BaseType,
    file: &mut FileReader<'_>,
) -> Result<Single, BindingError> {
    let wrong = || BindingError::WrongValue {
        value: excerpt(value),
        base_type,
    };
    let pair = || -> Option<Pair> {
        let [first, second] = value.as_array()?.as_slice() else {
            return None;
        };
        Some(Pair {
            first: identifier(first)?,
            second: identifier(second)?,
        })
    };
    Ok(match base_type {
        BaseType::Boolean => Single::Boolean(value.as_bool().ok_or_else(wrong)?),
        BaseType::DirectedPair => Single::DirectedPair(pair().ok_or_else(wrong)?),
        BaseType::Duration => Single::Duration(duration::from_json(value).ok_or_else(wrong)?),
        BaseType::File => match file {
            None => return Err(BindingError::File),
            Some(file) => Single::File(value.as_object().and_then(&mut **file).ok_or_else(wrong)?),
        },
        BaseType::Float => Single::Float(float::from_json(value).ok_or_else(wrong)?),
        BaseType::Identifier => Single::Identifier(identifier(value).ok_or_else(wrong)?),
        BaseType::Integer => Single::Integer(value.as_i64().ok_or_else(wrong)?),
        BaseType::Pair => Single::Pair(pair().ok_or_else(wrong)?),
        BaseType::Point => {
            let point = value
                .as_array()
                .and_then(|coordinates| match coordinates.as_slice() {
                    [x, y] => Some(Point {
                        x: x.as_i64()?,
                        y: y.as_i64()?,
                    }),
                    _ => None,
                });
            Single::Point(point.ok_or_else(wrong)?)
        }
        BaseType::String => Single::String(value.as_str().ok_or_else(wrong)?.to_owned()),
        BaseType::Uri => Single::Uri(value.as_str().ok_or_else(wrong)?.to_owned()),
    })
}

/// A record field, `{"name": ..., "base": {<base type>: ...}}`: its name,
/// and its value, or `None` when its base is `null`.
fn read_field(
    field: &Json,
    file: &mut FileReader<'_>,
) -> Result<(Identifier, Option<Single>), BindingError> {
    let name = field
        .get("name")
        .and_then(identifier)
        .ok_or_else(|| BindingError::FieldName(excerpt(field)))?;
    let base = match field.get("base") {
        // A field whose value is NULL, as in the guide's example of a
        // record, is a field the record does not hold.
        Some(Json::Null) => return Ok((name, None)),
        Some(Json::Object(base)) => base,
        _ => return Err(BindingError::FieldWithoutBase(name)),
    };
    let (key, value) = base
        .iter()
        .next()
        .filter(|_| base.len() == 1)
        .ok_or_else(|| BindingError::FieldBaseNotOneKey(name.clone()))?;
    let base_type = BaseType::from_token(key).ok_or_else(|| {
        BindingError::UnknownBaseType(key.chars().take(EXCERPT_CHARACTERS).collect())
    })?;
    Ok((name, Some(read_bare(value, base_type, file)?)))
}

/// The identifier a JSON string holds; any other value holds none, which
/// the caller reports with the value.
fn identifier(value: &Json) -> Option<Identifier> {
    value.as_str()?.parse().ok()
}

/// The text of `json`, cut to its first [`EXCERPT_CHARACTERS`] characters.
fn excerpt(json: &Json) -> String {
    let text = json.to_string();
    match text.char_indices().nth(EXCERPT_CHARACTERS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}
