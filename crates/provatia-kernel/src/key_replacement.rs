//! Sealing the stored CAT engine credentials again under the first of two
//! keys, while instances that read both serve.

use std::time::Duration;

use provatia_service::key_replacement::{self, BATCH, Pass, Replaced};
use sqlx::{AssertSqlSafe, PgPool};
use thiserror::Error;
use uuid::Uuid;

use crate::cat_engines::CredentialKeys;
use crate::configuration::KeyConfiguration;
use crate::database::{Database, tenant_transaction};
use crate::id::{DeliveryId, TenantId};
use crate::tenancy::{Directory, TenantLookupError, tenants};

/// The time between two looks at the transactions that are waited for.
const PAUSE: Duration = Duration::from_secs(1);

/// A table whose column `credentials` holds sealed credentials, with their
/// delivery and engine.
#[derive(Clone, Copy)]
struct Table {
    name: &'static str,
    /// The column of a UUID that, with the engine, names a row of a tenant.
    row: &'static str,
}

/// The credentials deliveries hold.
const DELIVERIES: Table = Table {
    name: "delivery_cat_engines",
    row: "delivery_id",
};
/// The copies that queued calls hold.
const CALLS: Table = Table {
    name: "cat_engine_calls",
    row: "call_id",
};

/// A replacement that stopped, which another run goes on with.
#[derive(Debug, Error)]
pub enum KeyReplacementError {
    /// A tenant's database could not be found.
    #[error("the database of a tenant cannot be found")]
    Lookup(#[from] TenantLookupError),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

/// Seals under the first key of `configuration` the credentials of every
/// tenant of `directory` that are sealed under the second, and ends once none
/// is left.
///
/// A queued call copies the credentials of its delivery. So the calls come
/// after the deliveries, and after the end of each transaction that may
/// have read a delivery's credentials before they were sealed again.
///
/// # Errors
///
/// Returns that a tenant's database cannot be found, or its error.
pub async fn replace(
    directory: &Directory,
    configuration: &KeyConfiguration,
) -> Result<Replaced, KeyReplacementError> {
    let keys = &CredentialKeys::new(configuration.cat_credential_keys.clone());
    let mut replaced = DELIVERIES.replace(directory, keys).await?;
    for database in directory.databases().all() {
        readers_ended(database.pool()).await?;
    }
    replaced += CALLS.replace(directory, keys).await?;
    Ok(replaced)
}

/// Waits until each transaction of `pool`'s database that has read the
/// credentials of a delivery has ended: it holds its lock on the table until
/// then.
async fn readers_ended(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut readers: Option<Vec<String>> = None;
    loop {
        let running: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT virtualtransaction FROM pg_locks
             WHERE relation = 'delivery_cat_engines'::regclass
                   AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
                   AND pid <> pg_backend_pid()
                   AND ($1::text[] IS NULL OR virtualtransaction = ANY ($1))",
        )
        .bind(&readers)
        .fetch_all(pool)
        .await?;
        if running.is_empty() {
            return Ok(());
        }
        readers = Some(running);
        tokio::time::sleep(PAUSE).await;
    }
}

impl Table {
    /// Seals again the credentials of the table, of every tenant of
    /// `directory`, until none is left under the second of `keys` but what
    /// does not open.
    async fn replace(
        self,
        directory: &Directory,
        keys: &CredentialKeys,
    ) -> Result<Replaced, KeyReplacementError> {
        key_replacement::repeat(async || {
            let mut pass = Pass::default();
            for tenant in tenants::list_identifiers(directory).await? {
                let tenant = TenantId::from(tenant);
                // One that is deleted meanwhile has no database any more.
                if let Some(database) = directory.database(tenant).await? {
                    pass += self.seal_again(&database, tenant, keys).await?;
                }
            }
            Ok(pass)
        })
        .await
    }

    /// Seals again those of `tenant` that no other transaction holds,
    /// [`BATCH`] at a time.
    async fn seal_again(
        self,
        database: &Database,
        tenant: TenantId,
        keys: &CredentialKeys,
    ) -> Result<Pass, sqlx::Error> {
        let Self { name, row } = self;
        let select = format!(
            "SELECT {row}, engine, delivery_id, credentials FROM {name}
             WHERE ({row}, engine) > ($1, $2) AND substring(credentials FROM 1 FOR 8) = $3
             ORDER BY {row}, engine LIMIT $4 FOR NO KEY UPDATE SKIP LOCKED"
        );
        let update = format!(
            "UPDATE {name} AS stored SET credentials = again.credentials
             FROM unnest($1::uuid[], $2::text[], $3::bytea[]) AS again (row, engine, credentials)
             WHERE stored.{row} = again.row AND stored.engine = again.engine"
        );
        let mut done = Pass::default();
        let Some(second) = keys.second() else {
            return Ok(done);
        };
        let mut after = (Uuid::nil(), String::new());
        loop {
            let mut transaction = tenant_transaction(database, tenant).await?;
            let found: Vec<(Uuid, String, Uuid, Vec<u8>)> =
                sqlx::query_as(AssertSqlSafe(select.clone()))
                    .bind(after.0)
                    .bind(&after.1)
                    .bind(second.id().as_slice())
                    .bind(BATCH)
                    .fetch_all(&mut *transaction)
                    .await?;
            let Some((last, engine, ..)) = found.last() else {
                let column = (name, "credentials");
                done.left = key_replacement::count_under(&mut transaction, column, second).await?;
                transaction.commit().await?;
                return Ok(done);
            };
            after = (*last, engine.clone());
            let (mut rows, mut engines, mut sealed) = (Vec::new(), Vec::new(), Vec::new());
            for (id, engine, delivery, stored) in &found {
                let context = (tenant, DeliveryId::from(*delivery), engine.as_str());
                let Ok(credentials) = keys.open(stored, context) else {
                    done.unopened += 1;
                    continue;
                };
                rows.push(*id);
                engines.push(engine.as_str());
                sealed.push(keys.seal(&credentials, context));
            }
            sqlx::query(AssertSqlSafe(update.clone()))
                .bind(&rows)
                .bind(&engines)
                .bind(&sealed)
                .execute(&mut *transaction)
                .await?;
            transaction.commit().await?;
            done.sealed += u64::try_from(rows.len()).expect("a batch is counted");
        }
    }
}
