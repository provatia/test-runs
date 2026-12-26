//! The lists of the API, each read a page at a time.

use serde::{Deserialize, Serialize};

use crate::identifiers::Cursor;

/// The page of a list that is not narrowed.
#[derive(Debug, Default, Serialize)]
pub struct ListQuery<'a> {
    /// The entries of a page, from 1 to 100, or `None` for 100.
    pub limit: Option<u16>,
    /// The `next_cursor` of the page read before this one, or `None` for
    /// the first page.
    pub cursor: Option<&'a Cursor>,
}

/// Which resource of a list leads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ListOrder {
    /// The one created first.
    #[default]
    OldestFirst,
    /// The one created last.
    NewestFirst,
}

/// A page of a list.
#[derive(Debug, Deserialize)]
pub struct Page<T> {
    /// The resources of the page.
    pub data: Vec<T>,
    /// The cursor of the next page, when more resources follow.
    pub next_cursor: Option<Cursor>,
}
