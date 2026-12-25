//! The query of a page of a list whose conditions depend on the filters a
//! request gives, which `provatia_api::PageQuery` validates.

use sqlx::Postgres;
use sqlx::postgres::PgArguments;
use sqlx::query::QueryAs;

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
