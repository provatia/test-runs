//! Readers of a JSON body's members, each of which says why a value is not
//! one it reads, for [`Members::required`](crate::Members::required) and
//! [`Members::optional`](crate::Members::optional).

use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

use serde::de::DeserializeOwned;
use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};
use utoipa::PartialSchema;
use utoipa::openapi::{RefOr, Schema};

use crate::identifier::ResourceIdError;
use crate::text;

/// An enumeration of an API: a type whose values are strings, which its
/// schema lists as the values of an `enum`.
pub trait Enumeration: DeserializeOwned + PartialSchema {}

/// What a merge patch makes of a member that `null` removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<T> {
    /// The member becomes this.
    To(T),
    /// The member goes.
    Removed,
}

impl<T> Change<T> {
    /// What the member is after the change.
    #[must_use]
    pub const fn value(&self) -> Option<&T> {
        match self {
            Self::To(value) => Some(value),
            Self::Removed => None,
        }
    }

    /// [`Self::value`], taken out of the change.
    #[must_use]
    pub fn into_value(self) -> Option<T> {
        match self {
            Self::To(value) => Some(value),
            Self::Removed => None,
        }
    }
}

/// Reads a member of a merge patch that `null` removes, and any other value
/// as `read` does.
///
/// # Examples
///
/// ```
/// use provatia_api::member::{Change, boolean, removable};
/// use serde_json::json;
///
/// assert_eq!(removable(boolean)(&json!(true)), Ok(Change::To(true)));
/// assert_eq!(removable(boolean)(&json!(null)), Ok(Change::Removed));
/// assert!(removable(boolean)(&json!("true")).is_err());
/// ```
pub fn removable<T>(
    read: impl FnOnce(&Value) -> Result<T, String>,
) -> impl FnOnce(&Value) -> Result<Change<T>, String> {
    |value| {
        if value.is_null() {
            Ok(Change::Removed)
        } else {
            read(value).map(Change::To)
        }
    }
}

/// Reads a string member as an identifier of the type `T`.
///
/// # Errors
///
/// Says why the value is not such an identifier.
///
/// # Examples
///
/// ```
/// use provatia_api::{Id, Resource, member};
/// use serde_json::json;
///
/// enum Tenant {}
///
/// impl Resource for Tenant {
///     const PREFIX: &'static str = "ten";
///     const NAME: &'static str = "a tenant";
///     const SCHEMA: &'static str = "TenantId";
/// }
///
/// assert!(member::identifier::<Id<Tenant>>(&json!("ten_00000000000000000000000000")).is_ok());
/// assert!(member::identifier::<Id<Tenant>>(&json!(7)).is_err());
/// ```
pub fn identifier<T: FromStr<Err = ResourceIdError>>(value: &Value) -> Result<T, String> {
    value
        .as_str()
        .ok_or_else(|| "must be a string".to_owned())?
        .parse()
        .map_err(|error: ResourceIdError| error.to_string())
}

/// Reads `value` as a value of `T`, an enumeration of the API.
///
/// # Errors
///
/// Names every value of `T`, as the API's description lists them.
///
/// # Examples
///
/// ```
/// use provatia_api::member::{self, Enumeration};
/// use serde_json::json;
///
/// #[derive(Debug, PartialEq, serde::Deserialize, utoipa::ToSchema)]
/// #[serde(rename_all = "snake_case")]
/// enum State {
///     Open,
///     Closed,
/// }
///
/// impl Enumeration for State {}
///
/// assert_eq!(member::enumerated::<State>(&json!("open")), Ok(State::Open));
/// assert_eq!(
///     member::enumerated::<State>(&json!("ajar")),
///     Err("must be one of open and closed".to_owned())
/// );
/// ```
pub fn enumerated<T: Enumeration>(value: &Value) -> Result<T, String> {
    // The error of deserialising says only that the value is none of these.
    T::deserialize(value).map_err(|_| format!("must be one of {}", listed(&values::<T>())))
}

/// Reads a member that must be an array of one or more values of `T`, an
/// enumeration of the API, each once, as a set of roles or of scopes is.
///
/// # Errors
///
/// Says why the value is no such array.
///
/// # Examples
///
/// ```
/// use provatia_api::member::{self, Enumeration};
/// use serde_json::json;
///
/// #[derive(Debug, PartialEq, serde::Deserialize, utoipa::ToSchema)]
/// #[serde(rename_all = "snake_case")]
/// enum State {
///     Open,
///     Closed,
/// }
///
/// impl Enumeration for State {}
///
/// assert_eq!(member::enumerated_set::<State>(&json!(["open"])), Ok(vec![State::Open]));
/// assert!(member::enumerated_set::<State>(&json!([])).is_err());
/// assert!(member::enumerated_set::<State>(&json!(["open", "open"])).is_err());
/// ```
pub fn enumerated_set<T: Enumeration + PartialEq>(value: &Value) -> Result<Vec<T>, String> {
    let refusal = || {
        format!(
            "must be an array of one or more of {}, each once",
            listed(&values::<T>())
        )
    };
    let values = value
        .as_array()
        .filter(|values| !values.is_empty())
        .ok_or_else(refusal)?;
    let mut set = Vec::with_capacity(values.len());
    for value in values {
        let element = enumerated(value)?;
        if set.contains(&element) {
            return Err(refusal());
        }
        set.push(element);
    }
    Ok(set)
}

/// The values of `T`, an enumeration of the API, as its schema lists them.
///
/// # Examples
///
/// ```
/// use provatia_api::member::{self, Enumeration};
///
/// #[derive(serde::Deserialize, utoipa::ToSchema)]
/// #[serde(rename_all = "snake_case")]
/// enum State {
///     Open,
///     Closed,
/// }
///
/// impl Enumeration for State {}
///
/// assert_eq!(member::values::<State>(), ["open", "closed"]);
/// ```
#[must_use]
pub fn values<T: Enumeration>() -> Vec<String> {
    match T::schema() {
        RefOr::T(Schema::Object(object)) => object
            .enum_values
            .unwrap_or_default()
            .into_iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// Reads a member that must be a whole number from 1.
///
/// # Errors
///
/// Says why the value is not such a number.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::positive_integer(&json!(2)), Ok(2));
/// assert!(provatia_api::member::positive_integer(&json!(0)).is_err());
/// ```
pub fn positive_integer(value: &Value) -> Result<i32, String> {
    value
        .as_i64()
        .and_then(|number| i32::try_from(number).ok())
        .filter(|number| *number > 0)
        .ok_or_else(|| "must be a whole number from 1".to_owned())
}

/// Reads a member that must be `true` or `false`.
///
/// # Errors
///
/// Says that the value is neither.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::boolean(&json!(true)), Ok(true));
/// assert!(provatia_api::member::boolean(&json!("true")).is_err());
/// ```
pub fn boolean(value: &Value) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| "must be true or false".to_owned())
}

/// Reads a member that must be a whole number from 0.
///
/// # Errors
///
/// Says why the value is not such a number.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::non_negative_integer(&json!(0)), Ok(0));
/// assert!(provatia_api::member::non_negative_integer(&json!(-1)).is_err());
/// ```
pub fn non_negative_integer(value: &Value) -> Result<i32, String> {
    value
        .as_i64()
        .and_then(|number| i32::try_from(number).ok())
        .filter(|number| *number >= 0)
        .ok_or_else(|| "must be a whole number from 0".to_owned())
}

/// Reads a member that must be a whole number of `range`.
///
/// # Errors
///
/// Says why the value is not such a number, naming the range.
///
/// # Examples
///
/// ```
/// use provatia_api::member;
/// use serde_json::json;
///
/// assert_eq!(member::integer_within(&json!(90), 1..=1440), Ok(90));
/// assert_eq!(
///     member::integer_within(&json!(0), 1..=1440),
///     Err("must be a whole number from 1 to 1440".to_owned())
/// );
/// ```
pub fn integer_within(value: &Value, range: RangeInclusive<i32>) -> Result<i32, String> {
    value
        .as_i64()
        .and_then(|number| i32::try_from(number).ok())
        .filter(|number| range.contains(number))
        .ok_or_else(|| {
            let (least, most) = range.into_inner();
            format!("must be a whole number from {least} to {most}")
        })
}

/// Reads a member that must be a string of 1 to 255 characters.
///
/// # Errors
///
/// Says why the value is not such a string.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::short_string(&json!("Physics")), Ok("Physics".to_owned()));
/// assert!(provatia_api::member::short_string(&json!("")).is_err());
/// ```
pub fn short_string(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .filter(|text| (1..=255).contains(&text.chars().count()))
        .map(str::to_owned)
        .ok_or_else(|| "must be a string of 1 to 255 characters".to_owned())
}

/// Reads a member that must be a string, of any length.
///
/// # Errors
///
/// Says that the value is not a string.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::string(&json!("")), Ok(String::new()));
/// assert!(provatia_api::member::string(&json!(6)).is_err());
/// ```
pub fn string(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "must be a string".to_owned())
}

/// Reads a member that must be a string of one line, of 1 to
/// `max_characters` characters, as [`text::bounded`] bounds it.
///
/// # Errors
///
/// Says why the value is not such a string.
///
/// # Examples
///
/// ```
/// use provatia_api::member;
/// use serde_json::json;
///
/// assert_eq!(member::line(&json!("Physics"), 200), Ok("Physics".to_owned()));
/// assert_eq!(
///     member::line(&json!(""), 200),
///     Err("must have 1 to 200 characters".to_owned())
/// );
/// ```
pub fn line(value: &Value, max_characters: usize) -> Result<String, String> {
    text::bounded(&string(value)?, max_characters).map_err(|error| error.to_string())
}

/// Reads a member that must be a string of one or more lines, of 1 to
/// `max_characters` characters, as [`text::bounded_lines`] bounds it.
///
/// # Errors
///
/// Says why the value is not such a string.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// let read = provatia_api::member::lines(&json!("Left at 09:14.\nBack at 09:20."), 1000);
/// assert!(read.is_ok());
/// ```
pub fn lines(value: &Value, max_characters: usize) -> Result<String, String> {
    text::bounded_lines(&string(value)?, max_characters).map_err(|error| error.to_string())
}

/// Reads a member that must be a string, as a value of `T` parsed from it.
///
/// # Errors
///
/// Says that the value is not a string, or, as `T`'s error does, why it is
/// no value of `T`.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// assert_eq!(provatia_api::member::parsed::<u8>(&json!("42")), Ok(42));
/// assert!(provatia_api::member::parsed::<u8>(&json!("4200")).is_err());
/// assert!(provatia_api::member::parsed::<u8>(&json!(42)).is_err());
/// ```
pub fn parsed<T: FromStr<Err: fmt::Display>>(value: &Value) -> Result<T, String> {
    string(value)?
        .parse()
        .map_err(|error: T::Err| error.to_string())
}

/// Reads a member that must be a time written as RFC 3339 writes one, in the
/// years 1 to 9998 of UTC: PostgreSQL has no year 0, and RFC 3339, its
/// driver, and `OffsetDateTime` end with the year 9999, so that what adds to
/// the time, as a deadline does, stays within them.
///
/// # Errors
///
/// Says why the value is not such a time.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// let time = provatia_api::member::rfc3339_time(&json!("2027-01-11T12:30:00Z")).unwrap();
/// assert_eq!(time.unix_timestamp(), 1_799_670_600);
/// assert!(provatia_api::member::rfc3339_time(&json!("12:30")).is_err());
/// assert!(provatia_api::member::rfc3339_time(&json!("0000-12-31T23:59:59Z")).is_err());
/// assert!(provatia_api::member::rfc3339_time(&json!("9999-12-31T23:59:59Z")).is_err());
/// ```
pub fn rfc3339_time(value: &Value) -> Result<OffsetDateTime, String> {
    value
        .as_str()
        .and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok())
        .and_then(|time| time.checked_to_offset(UtcOffset::UTC))
        .filter(|time| (1..9999).contains(&time.year()))
        .ok_or_else(|| {
            "must be an RFC 3339 time in the years 1 to 9998, such as 2027-01-31T17:00:00Z"
                .to_owned()
        })
}

/// `values` as a list in prose, such as `a, b, and c`.
fn listed(values: &[String]) -> String {
    match values {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [leading @ .., last] => format!("{}, and {last}", leading.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde::Deserialize;
    use serde_json::json;

    #[test]
    fn a_value_of_no_enumeration_value_is_refused_naming_each() {
        #[derive(Debug, PartialEq, Deserialize, utoipa::ToSchema)]
        #[serde(rename_all = "snake_case")]
        enum Planet {
            Venus,
            Mars,
            Jupiter,
        }
        impl Enumeration for Planet {}
        assert_eq!(enumerated::<Planet>(&json!("mars")), Ok(Planet::Mars));
        assert_eq!(
            enumerated::<Planet>(&json!("pluto")),
            Err("must be one of venus, mars, and jupiter".to_owned())
        );
        assert_eq!(
            listed(&["venus".to_owned(), "mars".to_owned()]),
            "venus and mars"
        );
    }

    #[test]
    fn a_string_of_256_characters_is_too_long() {
        assert!(short_string(&json!("a".repeat(255))).is_ok());
        assert!(short_string(&json!("a".repeat(256))).is_err());
    }
}
