//! Cursor pagination of list endpoints.
//!
//! A list is ordered by identifier or by sequence number, an order that
//! never changes. A page holds the resources after the cursor, and the
//! cursor of the next page names the last resource of this one, so no
//! resource that existed when iteration began is skipped or returned twice.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::error::{InvalidField, RequestError};
use crate::identifier::{base32_decode, base32_encode};
use crate::parameter;

/// The page a list request asks for, as its query gives it.
///
/// # Examples
///
/// ```
/// use provatia_api::PageQuery;
///
/// let query: PageQuery = serde_json::from_str(r#"{"limit": "2"}"#).unwrap();
/// let page = query.validate().unwrap().page(vec![1_u128, 2, 3], |row| *row);
/// assert_eq!(page.data, [1, 2]);
/// assert!(page.next_cursor.is_some());
/// ```
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageQuery {
    /// The number of resources on the page, from 1 to 100; 100 when omitted.
    #[param(value_type = Option<u16>, nullable = false, minimum = 1, maximum = 100)]
    limit: Option<String>,
    /// The `next_cursor` of the previous page; the first page when omitted.
    #[param(nullable = false)]
    cursor: Option<String>,
}

impl PageQuery {
    /// The page requested.
    ///
    /// # Errors
    ///
    /// Refuses a limit outside 1 to [`parameter::MAX_LIMIT`] and a cursor
    /// this API did not issue, naming each.
    pub fn validate(self) -> Result<PageRequest, RequestError> {
        self.check().map_err(RequestError::Invalid)
    }

    /// The page requested, with `filter`, the outcome of checking the list's
    /// other parameters.
    ///
    /// # Errors
    ///
    /// As [`Self::validate`], naming each invalid parameter of both.
    pub fn validate_with<F>(
        self,
        filter: Result<F, Vec<InvalidField>>,
    ) -> Result<(PageRequest, F), RequestError> {
        match (self.check(), filter) {
            (Ok(page), Ok(filter)) => Ok((page, filter)),
            (page, filter) => Err(RequestError::Invalid(
                page.err()
                    .into_iter()
                    .chain(filter.err())
                    .flatten()
                    .collect(),
            )),
        }
    }

    /// The page requested, or each invalid parameter.
    fn check(self) -> Result<PageRequest, Vec<InvalidField>> {
        let limit = parameter::limit(self.limit.as_deref());
        let after = self.cursor.map_or(Ok(None), |cursor| {
            base32_decode(&cursor)
                .map(|cursor| Some(cursor.as_u128()))
                .ok_or_else(|| InvalidField::new("cursor", "is not a cursor this list returned"))
        });
        match (limit, after) {
            (Ok(limit), Ok(after)) => Ok(PageRequest { limit, after }),
            (limit, after) => Err([limit.err(), after.err()].into_iter().flatten().collect()),
        }
    }
}

/// A validated request for a page.
#[derive(Debug, Clone, Copy)]
pub struct PageRequest {
    limit: u16,
    after: Option<u128>,
}

impl PageRequest {
    /// The identifier the page starts after, `None` for the first page.
    #[must_use]
    pub fn after(self) -> Option<Uuid> {
        self.after.map(Uuid::from_u128)
    }

    /// The sequence number the page starts after, for a list ordered by
    /// sequence number, `None` for the first page. A cursor beyond every
    /// sequence number gives an empty page.
    #[must_use]
    pub fn after_sequence(self) -> Option<i64> {
        self.after
            .map(|after| i64::try_from(after).unwrap_or(i64::MAX))
    }

    /// The resources the page holds at most.
    #[must_use]
    pub const fn limit(self) -> u16 {
        self.limit
    }

    /// The cursor of the page, for a service that has another give it.
    #[must_use]
    pub fn cursor(self) -> Option<String> {
        self.after().map(base32_encode)
    }

    /// The rows to fetch: one more than the page holds, which tells whether
    /// another page follows.
    #[must_use]
    pub fn rows_to_fetch(self) -> i64 {
        i64::from(self.limit) + 1
    }

    /// The request for a page of at most `rows`, as one whose rows take more
    /// room than a page has ends early.
    #[must_use]
    pub fn at_most(self, rows: usize) -> Self {
        Self {
            limit: u16::try_from(rows).map_or(self.limit, |rows| rows.min(self.limit)),
            ..self
        }
    }

    /// The page of `rows`, fetched in order with [`Self::rows_to_fetch`] as
    /// the limit; `key` gives a row's place in the order, its identifier or
    /// its sequence number.
    pub fn page<T, K: Into<u128>>(self, mut rows: Vec<T>, key: impl Fn(&T) -> K) -> Page<T> {
        let more = rows.len() > usize::from(self.limit);
        rows.truncate(usize::from(self.limit));
        let next_cursor = more
            .then(|| {
                rows.last()
                    .map(|row| base32_encode(Uuid::from_u128(key(row).into())))
            })
            .flatten();
        Page {
            data: rows,
            next_cursor,
        }
    }
}

/// A page of a list.
#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
    /// The resources of the page.
    pub data: Vec<T>,
    /// The cursor of the next page, present when another page follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next_cursor: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page query with `limit` and `cursor`.
    fn query(limit: Option<&str>, cursor: Option<&str>) -> PageQuery {
        PageQuery {
            limit: limit.map(str::to_owned),
            cursor: cursor.map(str::to_owned),
        }
    }

    #[test]
    fn the_cursor_of_a_page_starts_the_next_after_its_last_row() {
        let first = query(Some("2"), None)
            .validate()
            .expect("the query is valid")
            .page(vec![10_u128, 20, 30], |row| *row);
        assert_eq!(first.data, [10, 20]);
        let cursor = first.next_cursor.expect("another page follows");
        let next = query(Some("2"), Some(&cursor))
            .validate()
            .expect("the cursor is one this list returned");
        assert_eq!(next.after(), Some(Uuid::from_u128(20)));
        assert_eq!(next.after_sequence(), Some(20));
        let last = next.page(vec![30_u128], |row| *row);
        assert_eq!(last.next_cursor, None);
    }

    #[test]
    fn a_limit_and_a_cursor_that_are_invalid_are_each_named() {
        let Err(RequestError::Invalid(errors)) =
            query(Some("101"), Some("not-a-cursor")).validate_with(Err::<(), _>(vec![
                InvalidField::new("state", "must be one of open and closed"),
            ]))
        else {
            panic!("the query is refused as invalid");
        };
        let fields: Vec<&str> = errors.iter().map(|error| error.field.as_str()).collect();
        assert_eq!(fields, ["limit", "cursor", "state"]);
    }
}
