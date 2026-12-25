//! Reading the QTI values of the JSON binding that fixtures and reports are
//! written in, for the comparison of one with the other.

use std::borrow::Cow;

use serde_json::{Number, Value, json};

/// The designators of an ISO 8601 duration that have a fixed length, in the
/// order they are written: whether each belongs after `T`, and its length
/// in seconds.
const DESIGNATORS: [(char, bool, f64); 5] = [
    ('W', false, 604_800.0),
    ('D', false, 86_400.0),
    ('H', true, 3_600.0),
    ('M', true, 60.0),
    ('S', true, 1.0),
];

/// The value `value` denotes: NULL, written by its cardinality, for an
/// empty container and an empty string, since "Empty containers and empty
/// strings are always treated as NULL values" (QTI 3.0.1 information model,
/// 2.2.2 "Item Variables"), and otherwise `value` itself.
pub(super) fn null_or(value: &Value) -> Cow<'_, Value> {
    let empty = match value.as_object().filter(|object| object.len() == 1) {
        Some(object) => match object.iter().next() {
            Some((member, Value::Array(fields))) if member == "record" => {
                fields.is_empty().then_some(member)
            }
            Some((member, Value::Object(content))) if content.len() == 1 => {
                let empty_content = match content.iter().next() {
                    Some((_, Value::Array(items))) => member == "list" && items.is_empty(),
                    Some((base_type, Value::String(text))) => {
                        member == "base" && base_type == "string" && text.is_empty()
                    }
                    _ => false,
                };
                empty_content.then_some(member)
            }
            _ => None,
        },
        None => None,
    };
    match empty {
        Some(member) => Cow::Owned(json!({ member.as_str(): null })),
        None => Cow::Borrowed(value),
    }
}

/// The base type and the values of a `list` value, `{"list": {"<base type>":
/// [...]}}`.
pub(super) fn list(value: &Value) -> Option<(&String, &Vec<Value>)> {
    let content = value
        .get("list")?
        .as_object()
        .filter(|content| content.len() == 1)?;
    let (base_type, items) = content.iter().next()?;
    Some((base_type, items.as_array()?))
}

/// The content of a `pair` member, one pair of identifiers or a list of
/// them.
pub(super) fn pair(value: &Value) -> Option<&Vec<Value>> {
    value
        .as_object()
        .filter(|object| object.len() == 1)?
        .get("pair")?
        .as_array()
}

/// The fields of a `record` value, `{"record": [...]}`.
pub(super) fn record(value: &Value) -> Option<&Vec<Value>> {
    value
        .as_object()
        .filter(|object| object.len() == 1)?
        .get("record")?
        .as_array()
}

/// The name of a record field, `{"name": "<identifier>", "base": ...}`, and
/// the value it holds, the field without its name.
pub(super) fn field_value(field: &Value) -> Option<(&str, Value)> {
    let name = field.get("name")?.as_str()?;
    let mut value = field.as_object()?.clone();
    value.remove("name");
    Some((name, Value::Object(value)))
}

/// The integers of an integer value, `{"base": {"integer": n}}` or
/// `{"list": {"integer": [...]}}`, which match only when equal: the
/// tolerance on numbers serves floats, and an integer read as a float
/// loses its exact value beyond 2<sup>53</sup>.
pub(super) fn integers(value: &Value) -> Option<Vec<&Number>> {
    match typed(value, "integer")? {
        ("base", Value::Number(number)) => Some(vec![number]),
        ("list", Value::Array(items)) => items.iter().map(Value::as_number).collect(),
        _ => None,
    }
}

/// The lengths in seconds of a duration value, `{"base": {"duration": ...}}`
/// or `{"list": {"duration": [...]}}`, or `None` for any other value and for
/// one holding a duration in years or months or one that is not finite,
/// which is compared as written (interpretations INT-002 and INT-005). The
/// runner reads durations itself, so that it shares no code with the
/// implementations it judges.
pub(super) fn duration_lengths(value: &Value) -> Option<Vec<f64>> {
    match typed(value, "duration")? {
        ("base", Value::String(text)) => Some(vec![duration_seconds(text)?]),
        ("list", Value::Array(items)) => items
            .iter()
            .map(|item| duration_seconds(item.as_str()?))
            .collect(),
        _ => None,
    }
}

/// The member naming the cardinality, `base` or `list`, and the content of
/// a value of the base type `base_type`, `{"base": {"<base type>": ...}}` or
/// `{"list": {"<base type>": [...]}}`.
fn typed<'a>(value: &'a Value, base_type: &str) -> Option<(&'a str, &'a Value)> {
    let (member, content) = value
        .as_object()
        .filter(|object| object.len() == 1)?
        .iter()
        .next()?;
    let content = content
        .as_object()
        .filter(|content| content.len() == 1)?
        .get(base_type)?;
    Some((member.as_str(), content))
}

/// The length in seconds of an ISO 8601 duration of weeks, days, hours,
/// minutes, and seconds, such as `PT1M5S` or `-P1DT0.5S`: numbers each
/// followed by a designator, the designators in that order and each at most
/// once, `T` before the first of hours, minutes, and seconds, at least one
/// number after `P` and after `T`, and a fraction on the seconds alone.
fn duration_seconds(text: &str) -> Option<f64> {
    let (sign, unsigned) = match text.strip_prefix('-') {
        Some(unsigned) => (-1.0, unsigned),
        None => (1.0, text),
    };
    let mut rest = unsigned.strip_prefix('P')?;
    let mut seconds = 0.0;
    let mut in_time = false;
    let mut allowed = 0;
    let mut numbers_in_part = 0;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('T') {
            if in_time {
                return None;
            }
            in_time = true;
            numbers_in_part = 0;
            rest = after;
            continue;
        }
        let digits = rest
            .find(|character: char| !(character.is_ascii_digit() || character == '.'))
            .unwrap_or(rest.len());
        let (number, after) = rest.split_at(digits);
        let designator = after.chars().next()?;
        let index = DESIGNATORS
            .iter()
            .position(|(unit, time, _)| *unit == designator && *time == in_time)
            .filter(|index| *index >= allowed)?;
        seconds += decimal(number, designator == 'S')? * DESIGNATORS[index].2;
        allowed = index + 1;
        numbers_in_part += 1;
        rest = &after[designator.len_utf8()..];
    }
    (numbers_in_part > 0).then_some(sign * seconds)
}

/// The value of `text`, digits with a fraction only where `fraction` allows
/// one, such as `25` or `0.5`.
fn decimal(text: &str, fraction: bool) -> Option<f64> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let well_formed = match text.split_once('.') {
        None => digits(text),
        Some((whole, part)) => fraction && digits(whole) && digits(part),
    };
    well_formed.then(|| text.parse().ok()).flatten()
}

/// The number held by a bare number or by a single integer or float value.
pub(super) fn single_number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| {
        let base = value.get("base")?;
        base.get("integer").or_else(|| base.get("float"))?.as_f64()
    })
}

/// The identifiers of a list of strings or of a `list` value of identifiers.
pub(super) fn identifiers(value: &Value) -> Option<Vec<String>> {
    let items = value
        .as_array()
        .or_else(|| value.get("list")?.get("identifier")?.as_array())?;
    items
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn strings(value: &Value) -> Vec<String> {
    value.as_array().map_or_default(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_read_as_iso_8601_writes_them() {
        for (text, seconds) in [
            ("PT1M5S", 65.0),
            ("-P1DT0.5S", -86_400.5),
            ("P1DT1H0.5S", 90_000.5),
            ("-P1W", -604_800.0),
            ("P1W1D", 691_200.0),
            ("PT24H", 86_400.0),
            ("PT0S", 0.0),
        ] {
            assert_eq!(duration_seconds(text), Some(seconds), "{text}");
        }
        for text in [
            "", "P", "PT", "-P", "P1DT", "PT5S1M", "PT1M1M", "P1D1W", "PT1", "P1", "PT.5S",
            "PT1.S", "PT1.5M", "P1.5D", "PT+1S", "PT-1S", "T1S", "1S", "PT1s", "P1Y", "P1M",
            "PT1S ", " PT1S", "PT1H2H", "PTT1S", "P1DTT", "INF", "NaN", "1.5",
        ] {
            assert_eq!(duration_seconds(text), None, "{text:?}");
        }
    }
}
