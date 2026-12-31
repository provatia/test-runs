//! What the endpoints of every subject share. The endpoints of a subject
//! stand with its storage and its rules.

pub(crate) mod authenticated;
pub(crate) mod change;
pub(crate) mod completion;
pub mod idempotency;
pub(crate) mod kernel;
pub(crate) mod parts;
pub(crate) mod path_id;
pub(crate) mod problem;
pub(crate) mod session;

use axum::Json;
use axum::http::{HeaderName, StatusCode, header};
use provatia_api::InvalidField;
use provatia_api::text::check_one_line;
use sqlx::{Postgres, QueryBuilder};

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

/// The condition, after `AND`, that one of `columns` starts with the text
/// beside it, compared without regard to case, through the index of each. Each
/// column holds text in lower case, in the order of its code points.
pub(crate) fn push_starting(
    statement: &mut QueryBuilder<Postgres>,
    columns: [(&'static str, &str); 2],
) {
    // No text holds the last code point, a noncharacter, so a text that
    // starts with another comes before the other followed by it.
    for (before, (column, starting)) in [" AND ((", " OR ("].into_iter().zip(columns) {
        statement
            .push(before)
            .push(column)
            .push(" >= lower(")
            .push_bind(starting.to_owned())
            .push(" COLLATE pg_c_utf8) AND ")
            .push(column)
            .push(" < lower(")
            .push_bind(starting.to_owned())
            .push(" COLLATE pg_c_utf8) || chr(1114111))");
    }
    statement.push(")");
}
