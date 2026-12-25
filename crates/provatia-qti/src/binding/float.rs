//! Floats in JSON: a finite value as a JSON number, any other as the string
//! of its `xs:double` lexical form, `INF`, `-INF`, or `NaN` (interpretation
//! INT-002 of the conformance suite). The value binding and the serialised
//! form of sessions both write floats so.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;

use crate::{Canonical, parse_double};

/// Binds `value`: a JSON number when it is finite, its `xs:double` string
/// otherwise.
pub(crate) fn to_json(value: f64) -> Json {
    if value.is_finite() {
        Json::from(value)
    } else {
        Json::String(value.canonical())
    }
}

/// The float `json` holds: a JSON number, or the string of a value that is
/// not finite. A finite float is bound as a number, never a string.
pub(crate) fn from_json(json: &Json) -> Option<f64> {
    json.as_f64().or_else(|| json.as_str().and_then(not_finite))
}

/// Writes a float field of the serialised form as the binding writes a float, as
/// `#[serde(serialize_with)]` calls it, by reference.
///
/// # Errors
///
/// Returns the failure of `serializer`.
pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    to_json(*value).serialize(serializer)
}

/// Reads a float field of the serialised form, as
/// `#[serde(deserialize_with)]` calls it.
///
/// # Errors
///
/// Fails when the field is not a float of the binding.
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    let json = Json::deserialize(deserializer)?;
    from_json(&json).ok_or_else(|| serde::de::Error::custom(format!("{json} is not a float")))
}

/// Parses the `xs:double` lexical form of a value that is not finite, or
/// returns `None`.
pub(crate) fn not_finite(token: &str) -> Option<f64> {
    parse_double(token).filter(|value| !value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test of interpretation INT-002 of the conformance suite.
    #[test]
    fn every_lexical_form_of_a_value_that_is_not_finite_is_read() {
        assert_eq!(not_finite("INF"), Some(f64::INFINITY));
        assert_eq!(not_finite("+INF"), None);
        assert_eq!(not_finite("-INF"), Some(f64::NEG_INFINITY));
        assert!(not_finite("NaN").is_some_and(f64::is_nan));
        assert_eq!(not_finite("1.5"), None);
        assert_eq!(not_finite("Infinity"), None);
    }
}
