//! A page of a list whose filters and order a request gives, beside
//! `provatia_api::PageQuery`, which gives its size and place.

use sqlx::Postgres;
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;

provatia_api::named_values! {
    /// Which entry of a list leads.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum ListOrder("an order of a list", "Which entry of a list leads.") {
        /// The one created first leads.
        #[default]
        OldestFirst = "oldest_first",
        /// The one created last leads.
        NewestFirst = "newest_first",
    }
}

/// `query`, a list's query whose conditions depend on the filters a
/// request gives, prepared for this execution alone, so that PostgreSQL
/// plans it for the filters given, as it plans the first five executions of
/// a statement (PREPARE, "Notes"), and reads the index of a filter given; a
/// plan made for every filter reads each of the tenant's rows.
pub(crate) fn planned_for_filters<O>(
    query: QueryAs<'_, Postgres, O, PgArguments>,
) -> QueryAs<'_, Postgres, O, PgArguments> {
    query.persistent(false)
}
