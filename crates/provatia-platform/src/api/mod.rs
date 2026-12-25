//! What the endpoints of every subject share. The endpoints of a subject
//! stand with its storage and its rules.

pub(crate) mod authenticated;
pub(crate) mod change;
pub(crate) mod completion;
pub(crate) mod health;
pub mod idempotency;
pub(crate) mod kernel;
pub(crate) mod path_id;
pub(crate) mod problem;
pub(crate) mod session;

use axum::Json;
use axum::http::{HeaderName, StatusCode, header};
use provatia_api::InvalidField;

use crate::text::check_one_line;

/// The answer to a creation: 201, the path at which a `GET` reads what it
/// created in `Location`, which RFC 9110, section 15.3.2, takes to
/// identify it, and its representation.
pub(crate) type Created<T> = (StatusCode, [(HeaderName, String); 1], Json<T>);

/// The answer to a creation of `value`, which `GET location` reads.
pub(crate) fn created<T>(location: String, value: T) -> Created<T> {
    (
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(value),
    )
}

/// Refuses `text`, the parameter `parameter` a list is limited by, when it
/// holds a control character, since no text the list is searched for holds
/// one.
pub(crate) fn filter_text(parameter: &'static str, text: Option<&str>) -> Result<(), InvalidField> {
    text.map_or(Ok(()), check_one_line)
        .map_err(|error| InvalidField::new(parameter, error.to_string()))
}
