//! The foreign keys of a schema that no index serves.

use sqlx::PgPool;

/// The foreign keys of the database of `pool` that no index serves, each as
/// `<table> (<columns>) -> <table referenced>`, in order. Deleting a row
/// looks for those that refer to it, and "a DELETE of a row in the
/// referenced table" without such an index "will require a scan of the
/// referencing table" (PostgreSQL 17 documentation, "Foreign Keys"). An
/// index serves a foreign key when it holds every row, or every one in which
/// a column of the key is not null, and its first two columns, or its first
/// when the key has one, are columns of the key: the first may be the
/// tenant, which the rows of many have in common.
///
/// # Panics
///
/// Panics if the catalogue cannot be read.
pub async fn foreign_keys_without_an_index(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT format('%s (%s) -> %s', key.conrelid::regclass,
                       (SELECT string_agg(named.attname, ', ' ORDER BY place)
                        FROM unnest(key.conkey) WITH ORDINALITY AS listed (number, place)
                        JOIN pg_attribute AS named
                             ON named.attrelid = key.conrelid AND named.attnum = listed.number),
                       key.confrelid::regclass)
         FROM pg_constraint AS key
         WHERE key.contype = 'f' AND key.conparentid = 0
           AND NOT EXISTS (
               SELECT FROM pg_index AS serving
               WHERE serving.indrelid = key.conrelid
                 AND (serving.indpred IS NULL
                      OR pg_get_expr(serving.indpred, serving.indrelid) IN (
                          SELECT format('(%I IS NOT NULL)', named.attname)
                          FROM pg_attribute AS named
                          WHERE named.attrelid = key.conrelid AND named.attnum = ANY (key.conkey)))
                 AND (serving.indkey::int2[])[0:least(cardinality(key.conkey), 2) - 1]
                     <@ key.conkey)
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .expect("the catalogue is read")
}
