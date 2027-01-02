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

/// Reads a member that must be a whole number from 1 to `i32::MAX`.
///
/// # Errors
///
/// Says why the value is not such a number, as [`integer_within`] does.
pub fn positive_integer(value: &Value) -> Result<i32, String> {
    integer_within(value, 1..=i32::MAX)
}

/// Reads a member that must be `true` or `false`.
///
/// # Errors
///
/// Says that the value is neither.
pub fn boolean(value: &Value) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| "must be true or false".to_owned())
}

/// Reads a member that must be a whole number from 0 to `i32::MAX`.
///
/// # Errors
///
/// Says why the value is not such a number, as [`integer_within`] does.
pub fn non_negative_integer(value: &Value) -> Result<i32, String> {
    integer_within(value, 0..=i32::MAX)
}

/// Reads a member that must be a whole number of `range`.
///
/// # Errors
///
/// Says why the value is not such a number, naming the range.
pub fn integer_within<T>(value: &Value, range: RangeInclusive<T>) -> Result<T, String>
where
    T: TryFrom<i64> + PartialOrd + fmt::Display,
{
    value
        .as_i64()
        .and_then(|number| T::try_from(number).ok())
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
pub fn line(value: &Value, max_characters: usize) -> Result<String, String> {
    text::bounded(&string(value)?, max_characters).map_err(|error| error.to_string())
}

/// Reads a member that must be a string of one or more lines, of 1 to
/// `max_characters` characters, as [`text::bounded_lines`] bounds it.
///
/// # Errors
///
/// Says why the value is not such a string.
pub fn lines(value: &Value, max_characters: usize) -> Result<String, String> {
    text::bounded_lines(&string(value)?, max_characters).map_err(|error| error.to_string())
}

/// Reads a member that must be a string, as a value of `T` parsed from it.
///
/// # Errors
///
/// Says that the value is not a string, or, as `T`'s error does, why it is
/// no value of `T`.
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

    #[derive(Debug, PartialEq, Deserialize, utoipa::ToSchema)]
    #[serde(rename_all = "snake_case")]
    enum Planet {
        Venus,
        Mars,
        Jupiter,
    }

    impl Enumeration for Planet {}

    #[test]
    fn a_value_of_no_enumeration_value_is_refused_naming_each() {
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
    fn a_set_holds_one_or_more_values_each_once() {
        assert_eq!(
            enumerated_set(&json!(["mars", "venus"])),
            Ok(vec![Planet::Mars, Planet::Venus])
        );
        let refusal = "must be an array of one or more of venus, mars, and jupiter, each once";
        for refused in [json!([]), json!(["mars", "mars"]), json!("mars")] {
            assert_eq!(
                enumerated_set::<Planet>(&refused),
                Err(refusal.to_owned()),
                "{refused}"
            );
        }
    }

    #[test]
    fn null_removes_a_member_that_may_go() {
        let read = |value| removable(boolean)(&value);
        assert_eq!(read(json!(true)), Ok(Change::To(true)));
        assert_eq!(read(json!(null)), Ok(Change::Removed));
        assert_eq!(read(json!("true")), Err("must be true or false".to_owned()));
    }

    #[test]
    fn a_whole_number_is_read_within_its_range_alone() {
        assert_eq!(integer_within(&json!(1), 1..=1440), Ok(1));
        assert_eq!(integer_within(&json!(1440), 1..=1440), Ok(1440));
        for refused in [json!(0), json!(1441), json!(1.5), json!("2")] {
            let detail = "must be a whole number from 1 to 1440".to_owned();
            assert_eq!(integer_within(&refused, 1..=1440), Err(detail), "{refused}");
        }
        assert_eq!(non_negative_integer(&json!(0)), Ok(0));
        for refused in [json!(0), json!(2_147_483_648_i64)] {
            assert!(positive_integer(&refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn a_string_of_256_characters_is_too_long() {
        assert!(short_string(&json!("a".repeat(255))).is_ok());
        assert!(short_string(&json!("a".repeat(256))).is_err());
    }

    #[test]
    fn a_time_is_read_at_its_offset_in_the_years_1_to_9998() {
        let read = |text| rfc3339_time(&json!(text)).map(OffsetDateTime::unix_timestamp);
        assert_eq!(read("2027-01-11T19:30:00+07:00"), Ok(1_799_670_600));
        for refused in [
            "12:30",
            "9998-12-31T23:30:00-01:00",
            "0001-01-01T00:30:00+01:00",
        ] {
            assert!(read(refused).is_err(), "{refused}");
        }
    }
}
