//! Tenants: each placed on one configured database, and created, listed,
//! suspended, and reinstated by the operator's commands, whose entries the
//! tenant directory on `main` holds.

use std::str::FromStr;

use provatia_api::member;
use provatia_service::log;
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Directory, TenantLookupError};
use crate::api::problem::{ApiError, Code};
use crate::configuration::DatabaseName;
use crate::database::{Database, Transaction, directory_transaction, tenant_transaction};
use crate::id::TenantId;
use crate::secret;

/// The columns of a tenant's directory entry, as [`Tenant`] reads them.
macro_rules! tenant_columns {
    () => {
        "tenant_id AS id, name, database_name AS database, state, created_at"
    };
}

/// A tenant, as the tenant directory records it.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Tenant {
    /// The tenant's identifier, which begins its API credentials and
    /// candidate session tokens.
    #[sqlx(try_from = "Uuid")]
    pub id: TenantId,
    /// Its name, as the operator gave it.
    name: TenantName,
    /// The configured database that holds its data.
    database: DatabaseName,
    /// Whether requests with its API credentials and candidate session
    /// tokens are accepted.
    state: TenantState,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl Tenant {
    /// Whether its requests are accepted.
    pub(crate) fn state(&self) -> TenantState {
        self.state
    }
}

/// A tenant's name, of 1 to 255 characters, as the operator gives it.
#[derive(Debug, Clone, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct TenantName(String);

impl FromStr for TenantName {
    type Err = TenantNameError;

    fn from_str(text: &str) -> Result<Self, TenantNameError> {
        member::short_string(&Value::from(text))
            .map(Self)
            .map_err(|reason| TenantNameError { reason })
    }
}

/// Whether a tenant's requests are accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[non_exhaustive]
pub enum TenantState {
    /// Its requests are accepted.
    Active,
    /// Every request with its API credentials or candidate session tokens
    /// is refused, and its data is kept.
    Suspended,
    /// Every such request is refused as of a suspended tenant, and its data
    /// is being deleted, as the operator commanded; it can be neither
    /// suspended nor reinstated.
    Deleting,
}

impl TenantState {
    /// Refuses a request whose secret or grant is verified unless its tenant
    /// is active, with the challenge of `realm` when the request
    /// authenticates in one.
    ///
    /// # Errors
    ///
    /// Returns the 403 problem.
    pub(crate) fn require_active(self, realm: Option<&'static str>) -> Result<(), ApiError> {
        if self == Self::Active {
            return Ok(());
        }
        let refusal = ApiError::new(Code::TenantSuspended, "the tenant is suspended");
        Err(match realm {
            Some(realm) => refusal.with_challenge(realm, None),
            None => refusal,
        })
    }
}

/// Creates a tenant named `name` whose data is held by the database
/// configured as `database_name`, and returns its identifier.
///
/// Its row on that database, with its keys, is committed before its entry in
/// the tenant directory, so that a tenant is never placed without its row. A
/// placement that fails deletes the row ([`delete_unplaced`]), but for one
/// whose commit fails: only the answer to it may be lost, and the tenant
/// placed. That, and a process that stops between the two commits, may leave
/// a row no request reaches, holding only the tenant's keys.
///
/// # Errors
///
/// Fails when no configured database has that name, or a database fails.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes for the
/// tenant's keys.
pub async fn create(
    directory: &Directory,
    name: &TenantName,
    database_name: &DatabaseName,
) -> Result<TenantId, TenantProvisionError> {
    let database = directory
        .databases()
        .named(database_name)
        .ok_or_else(|| TenantProvisionError::UnknownDatabase(database_name.clone()))?;
    let id = TenantId::generate();
    let asset_key: [u8; 32] = secret::random_bytes();
    let event_key: [u8; 32] = secret::random_bytes();
    let mut entry = directory_transaction(directory.databases().directory()).await?;
    let mut data = tenant_transaction(database, id).await?;
    sqlx::query("INSERT INTO tenants (tenant_id, asset_key, event_key) VALUES ($1, $2, $3)")
        .bind(id.uuid())
        .bind(asset_key.as_slice())
        .bind(event_key.as_slice())
        .execute(&mut *data)
        .await?;
    data.commit().await?;
    let placed = sqlx::query(
        "INSERT INTO tenant_directory (tenant_id, name, database_name) VALUES ($1, $2, $3)",
    )
    .bind(id.uuid())
    .bind(name)
    .bind(database_name)
    .execute(&mut *entry)
    .await;
    if let Err(error) = placed {
        delete_unplaced(database, id).await;
        return Err(error.into());
    }
    entry.commit().await?;
    Ok(id)
}

/// Up to `count` tenants, in order of identifier, after the tenant `after`
/// when it is given.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    directory: &Directory,
    after: Option<Uuid>,
    count: i64,
) -> Result<Vec<Tenant>, sqlx::Error> {
    let mut transaction = directory_transaction(directory.databases().directory()).await?;
    let tenants = sqlx::query_as(concat!(
        "SELECT ",
        tenant_columns!(),
        " FROM tenant_directory WHERE $1::uuid IS NULL OR tenant_id > $1
         ORDER BY tenant_id LIMIT $2"
    ))
    .bind(after)
    .bind(count)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(tenants)
}

/// The identifiers of every tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_identifiers(directory: &Directory) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut transaction = directory_transaction(directory.databases().directory()).await?;
    let tenants = sqlx::query_scalar("SELECT tenant_id FROM tenant_directory")
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(tenants)
}

/// The tenant `id`.
///
/// # Errors
///
/// Fails when the directory has no such tenant, or the database fails.
pub async fn get(directory: &Directory, id: TenantId) -> Result<Tenant, TenantError> {
    let mut transaction = directory_transaction(directory.databases().directory()).await?;
    let tenant = sqlx::query_as(concat!(
        "SELECT ",
        tenant_columns!(),
        " FROM tenant_directory WHERE tenant_id = $1"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(TenantError::UnknownTenant(id))?;
    transaction.commit().await?;
    Ok(tenant)
}

/// Sets the tenant `id`'s state to `state`, which every instance's next
/// request of the tenant finds, and returns the tenant. Setting the state the
/// tenant has changes nothing.
///
/// The directory entry and the row on the tenant's own database commit one
/// after the other: the entry first when the tenant is reinstated and last
/// otherwise, so that no failure between them shows a tenant as suspended
/// whose requests are accepted. The entry's row stays locked meanwhile, so
/// that of two changes at once the second finds what the first left on both.
///
/// # Errors
///
/// Fails when the directory has no such tenant, the tenant is being deleted,
/// or a database fails, and may then have changed one database alone, which
/// the same change repeated completes.
pub async fn set_state(
    directory: &Directory,
    id: TenantId,
    state: TenantState,
) -> Result<Tenant, TenantError> {
    let mut entry = directory_transaction(directory.databases().directory()).await?;
    let tenant: Tenant = sqlx::query_as(concat!(
        "UPDATE tenant_directory SET state = $2 WHERE tenant_id = $1 RETURNING ",
        tenant_columns!()
    ))
    .bind(id.uuid())
    .bind(state)
    .fetch_optional(&mut *entry)
    .await?
    .ok_or(TenantError::UnknownTenant(id))?;
    let mut data = tenant_transaction(directory.configured(&tenant.database)?, id).await?;
    let updated = sqlx::query("UPDATE tenants SET state = $1 WHERE state <> 'deleting'")
        .bind(state)
        .execute(&mut *data)
        .await?;
    // The row of a tenant being deleted goes before its directory entry.
    if updated.rows_affected() == 0 {
        return Err(TenantError::Deleting(id));
    }
    let commits = if state == TenantState::Active {
        [entry, data]
    } else {
        [data, entry]
    };
    for transaction in commits {
        transaction.commit().await?;
    }
    Ok(tenant)
}

/// The key that signs the asset URL grants of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_asset_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT asset_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// The key that encrypts the event positions of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_event_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT event_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// Text that is not a tenant's name.
#[derive(Debug, Error)]
#[error("a tenant's name {reason}")]
pub struct TenantNameError {
    /// Why it is not one.
    pub reason: String,
}

/// A tenant that cannot be created. No request can reach what a failure
/// leaves, so the command can be repeated.
#[derive(Debug, Error)]
pub enum TenantProvisionError {
    /// No configured database has the name given.
    #[error("no configured database is named {0}")]
    UnknownDatabase(DatabaseName),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl TenantProvisionError {
    /// Whether the command was refused, having changed nothing, and so what
    /// it was given or found must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::UnknownDatabase(_))
    }
}

/// A tenant that cannot be read, suspended, or reinstated. The command can
/// be repeated.
#[derive(Debug, Error)]
pub enum TenantError {
    /// The tenant directory has no such tenant.
    #[error("the tenant directory has no tenant {0}")]
    UnknownTenant(TenantId),
    /// The tenant is being deleted, so it is neither suspended nor
    /// reinstated.
    #[error("the tenant {0} is being deleted")]
    Deleting(TenantId),
    /// The tenant's database cannot be found.
    #[error("the tenant's database cannot be found")]
    Lookup(#[from] TenantLookupError),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl TenantError {
    /// Whether the command was refused, having changed nothing, and so what
    /// it was given or found must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::UnknownTenant(_) | Self::Deleting(_))
    }
}

/// Deletes the row of `tenant`, whose placement failed, from `database`. A
/// failure is logged, since the placement's failure is the one returned.
async fn delete_unplaced(database: &Database, tenant: TenantId) {
    let deleted = async {
        let mut data = tenant_transaction(database, tenant).await?;
        sqlx::query("DELETE FROM tenants WHERE tenant_id = $1")
            .bind(tenant.uuid())
            .execute(&mut *data)
            .await?;
        data.commit().await
    }
    .await;
    if let Err(error) = deleted {
        log::error(
            "the row of a tenant whose placement failed cannot be deleted",
            [
                ("tenant", json!(tenant)),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
}
