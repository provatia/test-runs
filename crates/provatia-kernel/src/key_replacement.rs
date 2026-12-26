//! The key that the stored CAT engine credentials are sealed under: the check
//! of the keys a kernel is given, the replacement of one by another while
//! instances that read both serve, and the loss of one.

use std::time::Duration;

use provatia_service::key_replacement::{self, BATCH, Pass, Replaced};
use provatia_service::sealing::{SealingKey, SealingKeys};
use provatia_service::secret_key::{self, SecretKeyError};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgPool};
use thiserror::Error;
use uuid::Uuid;

use crate::cat_engines::CredentialKeys;
use crate::configuration::{CAT_CREDENTIAL_KEY, CAT_CREDENTIAL_KEYS};
use crate::database::{Database, tenant_transaction};
use crate::id::{DeliveryId, TenantId};
use crate::tenancy::{Directory, TenantLookupError, tenants};

/// The time between two looks at the transactions that are waited for.
const PAUSE: Duration = Duration::from_secs(1);

/// Keys that are refused, or a replacement that stopped, which another run
/// goes on with.
#[derive(Debug, Error)]
pub enum KeyReplacementError {
    /// The credentials are sealed under another key, or its record cannot be
    /// read or written.
    #[error(transparent)]
    Key(#[from] SecretKeyError),
    /// No key is given, and a CAT engine is still called with credentials.
    #[error(
        "the database holds credentials of CAT engines, and {} is not set; give the key they are sealed under there",
        CAT_CREDENTIAL_KEY
    )]
    NoKey,
    /// A tenant's database could not be found.
    #[error("the database of a tenant cannot be found")]
    Lookup(#[from] TenantLookupError),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl KeyReplacementError {
    /// Whether the keys are refused, and so must change before a command can
    /// succeed.
    #[must_use]
    pub const fn is_refusal(&self) -> bool {
        match self {
            Self::Key(error) => error.is_refusal(),
            Self::NoKey => true,
            Self::Lookup(_) | Self::Database(_) => false,
        }
    }
}

/// Checks that the credentials of the databases of `directory` are sealed
/// under one of `keys`, the first of which it records when none is recorded
/// yet; or, without `keys`, that every adaptive section created on a CAT
/// engine has ended there, so that none is called.
///
/// # Errors
///
/// Refuses other keys, and a lack of them, or returns that a tenant's
/// database cannot be found, or the error of one.
pub async fn check(
    directory: &Directory,
    keys: Option<&SealingKeys>,
) -> Result<(), KeyReplacementError> {
    let main = directory.databases().main().pool();
    if let Some(keys) = keys {
        CAT_CREDENTIAL_KEYS
            .check(&mut *main.acquire().await?, keys)
            .await?;
        return Ok(());
    }
    // Where no key was ever given, no tenant is asked.
    let recorded: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM sealing_key)")
        .fetch_one(main)
        .await?;
    if recorded && !called_engines(directory, None).await?.is_empty() {
        return Err(KeyReplacementError::NoKey);
    }
    Ok(())
}

/// Seals under the first of `keys` the credentials of every tenant of
/// `directory` that are sealed under `second`, the other, and records the
/// first in the place of `second` once none is left.
///
/// A queued call copies the credentials of its delivery. So the calls come
/// after the deliveries, and after the end of each transaction that may
/// have read a delivery's credentials before they were sealed again.
///
/// # Errors
///
/// Refuses `keys` as [`check`] does, or returns that a tenant's database
/// cannot be found, or the error of one.
pub async fn replace(
    directory: &Directory,
    keys: &SealingKeys,
    second: &SealingKey,
) -> Result<Replaced, KeyReplacementError> {
    check(directory, Some(keys)).await?;
    let sealing = &CredentialKeys::new(keys.clone());
    let mut replaced = DELIVERIES.replace(directory, sealing, second).await?;
    for database in directory.databases().all() {
        readers_ended(database.pool()).await?;
    }
    replaced += CALLS.replace(directory, sealing, second).await?;
    record(directory, keys).await?;
    Ok(replaced)
}

/// Records the first of `keys` in the place of a key that is lost, and
/// returns the CAT engines whose credentials none of `keys` opens. What an
/// engine is asked for waits until its credentials are given anew.
///
/// # Errors
///
/// Returns that a tenant's database cannot be found, or the error of one.
pub async fn replace_lost(
    directory: &Directory,
    keys: &SealingKeys,
) -> Result<Vec<UnopenedEngine>, KeyReplacementError> {
    let unopened = called_engines(directory, Some(keys)).await?;
    record(directory, keys).await?;
    Ok(unopened)
}

/// A CAT engine of a delivery whose credentials are sealed under no key that
/// the kernel was given.
#[derive(Debug, Serialize)]
pub struct UnopenedEngine {
    tenant: TenantId,
    delivery: DeliveryId,
    /// The engine reference.
    engine: String,
}

/// Records the first of `keys` as the key the credentials of the databases of
/// `directory` are sealed under.
async fn record(directory: &Directory, keys: &SealingKeys) -> Result<(), sqlx::Error> {
    let main = directory.databases().main().pool();
    secret_key::record(&mut *main.acquire().await?, keys.first()).await
}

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
    /// `directory`, until none is left under `second` but what does not open.
    async fn replace(
        self,
        directory: &Directory,
        keys: &CredentialKeys,
        second: &SealingKey,
    ) -> Result<Replaced, KeyReplacementError> {
        key_replacement::repeat(async || {
            let mut pass = Pass::default();
            for tenant in tenants::list_identifiers(directory).await? {
                let tenant = TenantId::from(tenant);
                // One that is deleted meanwhile has no database any more.
                if let Some(database) = directory.database(tenant).await? {
                    pass += self.seal_again(&database, tenant, keys, second).await?;
                }
            }
            Ok(pass)
        })
        .await
    }

    /// Seals again those of `tenant` under `second` that no other transaction
    /// holds, [`BATCH`] at a time.
    async fn seal_again(
        self,
        database: &Database,
        tenant: TenantId,
        keys: &CredentialKeys,
        second: &SealingKey,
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

/// The CAT engines that the kernel still calls for a delivery of the tenants
/// of `directory`, since a section has not ended or a call to them is queued;
/// given `keys`, only those whose credentials none of them opens and a client
/// can give anew, as it cannot once the delivery is deleted.
async fn called_engines(
    directory: &Directory,
    keys: Option<&SealingKeys>,
) -> Result<Vec<UnopenedEngine>, KeyReplacementError> {
    let readable: Option<Vec<_>> =
        keys.map(|keys| keys.each().map(|key| key.id().to_vec()).collect());
    let mut unopened = Vec::new();
    for tenant in tenants::list_identifiers(directory).await? {
        let tenant = TenantId::from(tenant);
        let Some(database) = directory.database(tenant).await? else {
            continue;
        };
        let mut transaction = tenant_transaction(&database, tenant).await?;
        let engines: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT delivery_id, engine
             FROM (SELECT tenant_id, delivery_id, engine FROM adaptive_sections WHERE NOT ended
                   UNION SELECT tenant_id, delivery_id, engine FROM cat_engine_calls) AS called
             WHERE $1::bytea[] IS NULL
                   OR EXISTS (SELECT FROM delivery_cat_engines AS given
                                  JOIN deliveries USING (tenant_id, delivery_id)
                              WHERE given.tenant_id = called.tenant_id
                                    AND given.delivery_id = called.delivery_id
                                    AND given.engine = called.engine AND removal_job IS NULL
                                    AND substring(credentials FROM 1 FOR 8) <> ALL ($1))
             ORDER BY delivery_id, engine",
        )
        .bind(&readable)
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        unopened.extend(
            engines
                .into_iter()
                .map(|(delivery, engine)| UnopenedEngine {
                    tenant,
                    delivery: DeliveryId::from(delivery),
                    engine,
                }),
        );
    }
    Ok(unopened)
}
