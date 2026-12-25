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
///
/// # Examples
///
/// ```
/// use provatia_api::parameter;
///
/// assert_eq!(parameter::limit(None), Ok(100));
/// assert_eq!(parameter::limit(Some("25")), Ok(25));
/// assert!(parameter::limit(Some("101")).is_err());
/// ```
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
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use provatia_api::parameter;
///
/// assert_eq!(parameter::wait(None), Ok(Duration::ZERO));
/// assert_eq!(parameter::wait(Some("30")), Ok(Duration::from_secs(30)));
/// assert!(parameter::wait(Some("56")).is_err());
/// ```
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
///
/// # Examples
///
/// ```
/// use provatia_api::parameter;
///
/// assert_eq!(parameter::short_string("name", "notes.pdf"), Ok("notes.pdf".to_owned()));
/// assert!(parameter::short_string("name", "").is_err());
/// ```
pub fn short_string(name: &str, value: &str) -> Result<String, InvalidField> {
    member::short_string(&Value::from(value)).map_err(|reason| InvalidField::new(name, reason))
}

/// The value of the query parameter `name`, which must be `true` or
/// `false`.
///
/// # Errors
///
/// Names the parameter when its value is neither.
///
/// # Examples
///
/// ```
/// use provatia_api::parameter;
///
/// assert_eq!(parameter::boolean("awaiting", "false"), Ok(false));
/// assert!(parameter::boolean("awaiting", "no").is_err());
/// ```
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
///
/// # Examples
///
/// ```
/// use provatia_api::parameter;
///
/// assert_eq!(parameter::non_negative_integer("revision", "3"), Ok(3));
/// assert!(parameter::non_negative_integer("revision", "three").is_err());
/// ```
pub fn non_negative_integer(name: &str, value: &str) -> Result<i32, InvalidField> {
    let number = value.parse::<i64>().map_or(Value::Null, Value::from);
    member::non_negative_integer(&number).map_err(|reason| InvalidField::new(name, reason))
}
