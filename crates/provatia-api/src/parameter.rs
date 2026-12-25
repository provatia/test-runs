//! The query parameters several endpoints share: `limit`, the size of a
//! page, and `wait`, how long a request waits for a change; and the forms of
//! a body's member readers that a query parameter takes.

use std::time::Duration;

use serde_json::Value;

use crate::error::InvalidField;
use crate::member;

/// The maximum number of resources a page holds, and the number when the
/// request does not say.
pub const MAX_LIMIT: u16 = 100;
/// The maximum wait of a request for a change, in seconds.
pub const MAX_WAIT_SECONDS: u64 = 55;

/// The number of resources a request's parameter `limit` asks for:
/// [`MAX_LIMIT`] when it is omitted.
///
/// # Errors
///
/// Names the parameter when it is not a whole number from 1 to
/// [`MAX_LIMIT`].
pub fn limit(limit: Option<&str>) -> Result<u16, InvalidField> {
    limit.map_or(Ok(MAX_LIMIT), |limit| {
        limit
            .parse()
            .ok()
            .filter(|limit| (1..=MAX_LIMIT).contains(limit))
            .ok_or_else(|| {
                InvalidField::new(
                    "limit",
                    format!("must be a whole number from 1 to {MAX_LIMIT}"),
                )
            })
    })
}

/// The wait a request's parameter `wait` asks for: none when it is omitted.
///
/// # Errors
///
/// Names the parameter when it is not a whole number of seconds from 0 to
/// [`MAX_WAIT_SECONDS`].
pub fn wait(wait: Option<&str>) -> Result<Duration, InvalidField> {
    wait.map_or(Some(0), |wait| {
        wait.parse::<u64>()
            .ok()
            .filter(|wait| *wait <= MAX_WAIT_SECONDS)
    })
    .map(Duration::from_secs)
    .ok_or_else(|| {
        InvalidField::new(
            "wait",
            format!("must be a whole number of seconds from 0 to {MAX_WAIT_SECONDS}"),
        )
    })
}

/// The value of the query parameter `name`, which must be a string of 1 to
/// 255 characters, as a body's member of that kind
/// ([`member::short_string`]).
///
/// # Errors
///
/// Names the parameter when its value is not such a string.
pub fn short_string(name: &str, value: &str) -> Result<String, InvalidField> {
    member::short_string(&Value::from(value)).map_err(|reason| InvalidField::new(name, reason))
}

/// The value of the query parameter `name`, which must be `true` or
/// `false`.
///
/// # Errors
///
/// Names the parameter when its value is neither.
pub fn boolean(name: &str, value: &str) -> Result<bool, InvalidField> {
    value
        .parse()
        .map_err(|_| InvalidField::new(name, "must be true or false"))
}

/// The value of the query parameter `name`, which must be a whole number
/// from 0, as a body's member of that kind ([`member::non_negative_integer`]).
///
/// # Errors
///
/// Names the parameter when its value is not such a number.
pub fn non_negative_integer(name: &str, value: &str) -> Result<i32, InvalidField> {
    let number = value.parse::<i64>().map_or(Value::Null, Value::from);
    member::non_negative_integer(&number).map_err(|reason| InvalidField::new(name, reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parameter_is_read_within_its_bounds_and_named_when_it_is_refused() {
        assert_eq!((limit(None), limit(Some("1"))), (Ok(100), Ok(1)));
        assert_eq!(wait(None), Ok(Duration::ZERO));
        assert_eq!(wait(Some("55")), Ok(Duration::from_secs(55)));
        assert_eq!(boolean("awaiting", "false"), Ok(false));
        assert_eq!(non_negative_integer("revision", "3"), Ok(3));
        for (refused, name) in [
            (limit(Some("0")).err(), "limit"),
            (limit(Some("101")).err(), "limit"),
            (wait(Some("56")).err(), "wait"),
            (short_string("name", "").err(), "name"),
            (boolean("awaiting", "no").err(), "awaiting"),
            (non_negative_integer("revision", "three").err(), "revision"),
        ] {
            assert_eq!(refused.map(|fault| fault.field).as_deref(), Some(name));
        }
    }
}
