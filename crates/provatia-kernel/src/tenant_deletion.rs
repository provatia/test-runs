//! The deletion of a tenant with everything the kernel holds of it, at the
//! operator's command (`specs/kernel/access` "Tenant deletion").
//!
//! The tenant is first marked as being deleted, from when on its requests are
//! refused; its rows are then deleted, a bounded number in each transaction;
//! then its objects; and last its entry in the tenant directory, so that a
//! deletion interrupted anywhere before is seen there, and given again finds
//! what is left.

use provatia_service::log;
use serde_json::json;
use sqlx::AssertSqlSafe;
use thiserror::Error;
use uuid::Uuid;

use crate::attempts::removal;
use crate::database::{Database, Transaction, directory_transaction, tenant_transaction};
use crate::deliveries;
use crate::id::{AttemptId, DeliveryId, TenantId};
use crate::storage::Storage;
use crate::tenancy::tenants::TenantState;
use crate::tenancy::{Directory, TenantLookupError};

/// The attempts, or the deliveries, whose rows one transaction deletes, as a
/// bulk job's does. Chosen, not measured.
const SLICE: usize = 10;

/// The rows of a table that one transaction deletes, some of which hold a
/// document or a file. Chosen, not measured.
const ROWS_AT_ONCE: i64 = 100;

/// How many times the rows are gone through before the deletion fails: a
/// request accepted before the tenant was marked may add rows to a table
/// already gone through, and none is accepted after.
const MAX_PASSES: usize = 10;

/// A table whose rows are deleted in the order of its key's first column
/// after the tenant, from the least value of the column's type on.
#[derive(Debug)]
struct Table {
    name: &'static str,
    key: &'static str,
    /// The type of the key, and its least value.
    from: (&'static str, &'static str),
}

/// A [`Table`] keyed by a UUID.
const fn by_uuid(name: &'static str, key: &'static str) -> Table {
    Table {
        name,
        key,
        from: ("uuid", "00000000-0000-0000-0000-000000000000"),
    }
}

/// The queues of background work, deleted first, so that no worker goes on
/// with what is being deleted.
const QUEUES: [Table; 4] = [
    by_uuid("bulk_jobs", "job_id"),
    by_uuid("cat_engine_calls", "call_id"),
    by_uuid("attempt_deadlines", "attempt_id"),
    by_uuid("delivery_ends", "delivery_id"),
];

/// The tables left once the attempts and the deliveries are deleted, each
/// before those its rows reference.
const TABLES: [Table; 16] = [
    Table {
        name: "idempotency_keys",
        key: "key",
        from: ("text", ""),
    },
    by_uuid("event_reads", "credential_id"),
    Table {
        name: "events",
        key: "sequence",
        from: ("bigint", "0"),
    },
    by_uuid("package_imports", "root_id"),
    by_uuid("item_modules", "item_id"),
    by_uuid("test_version_items", "test_id"),
    by_uuid("test_version_documents", "test_id"),
    by_uuid("content_references", "content_id"),
    by_uuid("parts", "root_id"),
    by_uuid("root_paths", "root_id"),
    by_uuid("assets", "asset_id"),
    by_uuid("content_versions", "content_id"),
    by_uuid("content_objects", "content_id"),
    by_uuid("topics", "topic_id"),
    by_uuid("content_roots", "root_id"),
    by_uuid("api_credentials", "credential_id"),
];

/// Deletes `tenant` with everything the kernel holds of it, or completes a
/// deletion that was interrupted; a tenant already deleted is left as it is.
/// `even_if_open` deletes one with an open delivery, or an attempt not
/// completed, all the same.
///
/// # Errors
///
/// Refuses, changing nothing, a tenant the directory does not know, and one
/// with an open delivery or attempt unless `even_if_open`. Any other failure
/// leaves the tenant marked as being deleted, and the deletion can be
/// repeated.
pub async fn delete(
    directory: &Directory,
    storage: &Storage,
    tenant: TenantId,
    even_if_open: bool,
) -> Result<(), TenantDeletionError> {
    if is_deleted(directory, tenant).await? {
        return Ok(());
    }
    let database = directory
        .database(tenant)
        .await?
        .ok_or(TenantDeletionError::UnknownTenant(tenant))?;
    mark(directory, &database, tenant, even_if_open).await?;
    log::info("a tenant is being deleted", [("tenant", json!(tenant))]);
    let (attempts, deliveries) = delete_rows(&database, tenant).await?;
    let objects = storage.delete_tenant(tenant).await?;
    let mut transaction = directory_transaction(directory.databases().directory()).await?;
    for statement in [
        "INSERT INTO deleted_tenants (tenant_id) VALUES ($1) ON CONFLICT DO NOTHING",
        "DELETE FROM tenant_directory WHERE tenant_id = $1",
    ] {
        sqlx::query(statement)
            .bind(tenant.uuid())
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    log::info(
        "a tenant was deleted",
        [
            ("tenant", json!(tenant)),
            ("deliveries", json!(deliveries)),
            ("attempts", json!(attempts)),
            ("objects", json!(objects)),
        ],
    );
    Ok(())
}

/// Whether `tenant` was deleted.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn is_deleted(
    directory: &Directory,
    tenant: TenantId,
) -> Result<bool, sqlx::Error> {
    let mut transaction = directory_transaction(directory.databases().directory()).await?;
    let deleted =
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM deleted_tenants WHERE tenant_id = $1)")
            .bind(tenant.uuid())
            .fetch_one(&mut *transaction)
            .await?;
    transaction.commit().await?;
    Ok(deleted)
}

/// A tenant that was not deleted, or not wholly.
#[derive(Debug, Error)]
pub enum TenantDeletionError {
    /// Deliveries of the tenant are open, or attempts not completed, so
    /// nothing is deleted.
    #[error(
        "the tenant is in use, so it stays: open deliveries: {deliveries}; attempts not completed: {attempts}; --even-if-open deletes them too"
    )]
    InUse {
        /// The open deliveries.
        deliveries: i64,
        /// The attempts not completed.
        attempts: i64,
    },
    /// The tenant directory has no such tenant.
    #[error("the tenant directory has no tenant {0}")]
    UnknownTenant(TenantId),
    /// The tenant's database could not be found.
    #[error("the tenant's database cannot be found")]
    Lookup(#[from] TenantLookupError),
    /// A database failed.
    #[error("the database failed; give the command again to go on")]
    Database(#[from] sqlx::Error),
    /// The object store failed.
    #[error("the object store failed; give the command again to go on")]
    ObjectStore(#[from] object_store::Error),
}

impl TenantDeletionError {
    /// Whether the command was refused, having changed nothing, and so what
    /// it was given or found must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::InUse { .. } | Self::UnknownTenant(_))
    }
}

/// Marks `tenant` as being deleted, on `database`, its own, from when on its
/// requests are refused, and then in the tenant directory. Unless
/// `even_if_open`, one with an open delivery or an attempt not completed is
/// refused instead, but for one marked before, whose deletion goes on.
///
/// The lock on the tenant's row waits for the deliveries being created, whose
/// rows refer to it, and holds back the next until the mark. No attempt starts
/// unseen either: it needs an open delivery, which closes only after the
/// starts in it.
async fn mark(
    directory: &Directory,
    database: &Database,
    tenant: TenantId,
    even_if_open: bool,
) -> Result<(), TenantDeletionError> {
    let mut data = tenant_transaction(database, tenant).await?;
    if !even_if_open {
        // None once a deletion interrupted late has deleted the row.
        let state: Option<TenantState> = sqlx::query_scalar("SELECT state FROM tenants FOR UPDATE")
            .fetch_optional(&mut *data)
            .await?;
        if state.is_some_and(|state| state != TenantState::Deleting) {
            refuse_open(&mut data).await?;
        }
    }
    sqlx::query("UPDATE tenants SET state = 'deleting'")
        .execute(&mut *data)
        .await?;
    data.commit().await?;
    let mut entry = directory_transaction(directory.databases().directory()).await?;
    sqlx::query("UPDATE tenant_directory SET state = 'deleting' WHERE tenant_id = $1")
        .bind(tenant.uuid())
        .execute(&mut *entry)
        .await?;
    entry.commit().await?;
    Ok(())
}

/// Refuses the tenant of `transaction` while it has an open delivery or an
/// attempt not completed.
async fn refuse_open(transaction: &mut Transaction) -> Result<(), TenantDeletionError> {
    let (deliveries, attempts): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM deliveries WHERE state = 'open' AND removal IS NULL),
                (SELECT count(*) FROM attempts WHERE state <> 'completed' AND removal IS NULL)",
    )
    .fetch_one(&mut **transaction)
    .await?;
    if deliveries == 0 && attempts == 0 {
        Ok(())
    } else {
        Err(TenantDeletionError::InUse {
            deliveries,
            attempts,
        })
    }
}

/// Deletes every row of `tenant` from `database`, and returns how many
/// attempts and deliveries it deleted.
async fn delete_rows(database: &Database, tenant: TenantId) -> Result<(usize, usize), sqlx::Error> {
    let mut deleted = (0, 0);
    let mut pass = 1;
    loop {
        match delete_in_one_pass(database, tenant, &mut deleted).await {
            Ok(()) => return Ok(deleted),
            Err(error) if pass < MAX_PASSES && references_remain(&error) => pass += 1,
            Err(error) => return Err(error),
        }
    }
}

/// Whether `error` refuses to delete a row because another still references
/// it.
fn references_remain(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(sqlx::error::DatabaseError::is_foreign_key_violation)
}

/// Goes once through every table that holds rows of `tenant`, deleting them,
/// the tenant's own last, which fails while any that references it is left.
/// The attempts and deliveries deleted are added to `deleted`.
async fn delete_in_one_pass(
    database: &Database,
    tenant: TenantId,
    deleted: &mut (usize, usize),
) -> Result<(), sqlx::Error> {
    for table in &QUEUES {
        delete_table(database, tenant, table).await?;
    }
    let mut after: Option<AttemptId> = None;
    loop {
        let mut transaction = tenant_transaction(database, tenant).await?;
        let slice: Vec<AttemptId> = removal::list_by_tenant(&mut transaction, after, SLICE)
            .await?
            .iter()
            .map(|attempt| attempt.id)
            .collect();
        removal::delete(&mut transaction, &slice).await?;
        transaction.commit().await?;
        deleted.0 += slice.len();
        after = slice.last().copied();
        if slice.len() < SLICE {
            break;
        }
    }
    let mut after = Uuid::nil();
    loop {
        let mut transaction = tenant_transaction(database, tenant).await?;
        let slice = deliveries::list_by_tenant(&mut transaction, after, SLICE).await?;
        for delivery in &slice {
            deliveries::deletion::delete_rows(&mut transaction, *delivery).await?;
        }
        transaction.commit().await?;
        deleted.1 += slice.len();
        after = slice.last().copied().map_or(after, DeliveryId::uuid);
        if slice.len() < SLICE {
            break;
        }
    }
    for table in &TABLES {
        delete_table(database, tenant, table).await?;
    }
    let mut transaction = tenant_transaction(database, tenant).await?;
    // No foreign key holds these to their attempt or delivery, so one a
    // request added while they were deleted stays until here.
    for statement in [
        "DELETE FROM attempt_deadlines",
        "DELETE FROM cat_engine_calls",
        "DELETE FROM tenants",
    ] {
        sqlx::query(statement).execute(&mut *transaction).await?;
    }
    transaction.commit().await
}

/// Deletes the rows of `tenant` from `table`, [`ROWS_AT_ONCE`] a transaction,
/// each from the key the one before ended at, so that none reads past what
/// the others deleted.
async fn delete_table(
    database: &Database,
    tenant: TenantId,
    table: &Table,
) -> Result<(), sqlx::Error> {
    let Table {
        name,
        key,
        from: (kind, least),
    } = table;
    let statement = format!(
        "WITH batch AS MATERIALIZED (
             SELECT ctid AS place, {key} AS key FROM {name}
             WHERE {key} >= $1::text::{kind} ORDER BY {key} LIMIT $2
         ), deleted AS (
             DELETE FROM {name} WHERE ctid = ANY (ARRAY(SELECT place FROM batch))
         )
         SELECT (SELECT count(*) FROM batch), (SELECT key::text FROM batch ORDER BY key DESC LIMIT 1)"
    );
    let mut from = (*least).to_owned();
    loop {
        let mut transaction = tenant_transaction(database, tenant).await?;
        // The statement is built from the names of tables and columns above.
        let (rows, ended_at): (i64, Option<String>) =
            sqlx::query_as(AssertSqlSafe(statement.as_str()))
                .bind(&from)
                .bind(ROWS_AT_ONCE)
                .fetch_one(&mut *transaction)
                .await?;
        transaction.commit().await?;
        match ended_at {
            Some(key) if rows == ROWS_AT_ONCE => from = key,
            _ => return Ok(()),
        }
    }
}
