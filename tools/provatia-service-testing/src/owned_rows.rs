//! The rows of a database that belong to one owner, such as a tenant, and
//! their deletion with it.

use sqlx::{AssertSqlSafe, PgPool};

/// Each table of the database of `pool` that has the column `column`, in the
/// order of their names, with how many of its rows hold `owner` there. The
/// catalogue names the tables, so that one a migration adds is among them.
///
/// # Panics
///
/// Panics if the catalogue or a table cannot be read.
pub async fn rows_by_table(pool: &PgPool, column: &str, owner: &str) -> Vec<(String, i64)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT held.relname::text FROM pg_attribute AS named
         JOIN pg_class AS held ON held.oid = named.attrelid
         WHERE named.attname = $1 AND held.relkind = 'r'
           AND held.relnamespace = 'public'::regnamespace
         ORDER BY held.relname",
    )
    .bind(column)
    .fetch_all(pool)
    .await
    .expect("the tables are listed");
    let mut rows = Vec::with_capacity(tables.len());
    for table in tables {
        // Both names are those of the catalogue of a test's own database.
        let count = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE {column}::text = $1"
        )))
        .bind(owner)
        .fetch_one(pool)
        .await
        .expect("the rows are counted");
        rows.push((table, count));
    }
    rows
}

/// Makes the database of `pool` refuse to delete a row of `table` in a
/// statement with a time limit. A test learns so that the removal of an
/// owner, whose one statement takes longer the more rows go with it, is never
/// cancelled, without the many rows.
///
/// # Panics
///
/// Panics if the trigger cannot be created.
pub async fn refuse_limited_deletions(pool: &PgPool, table: &str) {
    sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE FUNCTION refuse_a_limit() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF current_setting('statement_timeout') <> '0' THEN
                 RAISE 'the deletion would be cancelled after %', current_setting('statement_timeout');
             END IF;
             RETURN OLD;
         END $$;
         CREATE TRIGGER refuse_a_limit BEFORE DELETE ON {table}
             FOR EACH ROW EXECUTE FUNCTION refuse_a_limit()"
    )))
    .execute(pool)
    .await
    .expect("the trigger is created");
}
