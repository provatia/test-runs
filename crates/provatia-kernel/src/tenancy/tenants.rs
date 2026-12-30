//! Tenants, which the operator's commands create, list, suspend, and
//! reinstate.

use std::str::FromStr;

use provatia_api::member;
use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::api::problem::{ApiError, Code};
use crate::database::{Database, Transaction, directory_transaction, tenant_transaction};
use crate::id::TenantId;
use crate::secret;

/// The columns of a tenant that [`Tenant`] reads.
macro_rules! tenant_columns {
    () => {
        "tenant_id AS id, name, state, created_at"
    };
}

/// A tenant, as the operator is shown it.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Tenant {
    /// The tenant's identifier, which begins its API credentials and
    /// candidate session tokens.
    #[sqlx(try_from = "Uuid")]
    pub id: TenantId,
    /// Its name, as the operator gave it.
    name: TenantName,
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

/// Creates a tenant named `name`, with its keys, and returns its identifier.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes for the
/// tenant's keys.
pub async fn create(database: &Database, name: &TenantName) -> Result<TenantId, sqlx::Error> {
    let id = TenantId::generate();
    let asset_key: [u8; 32] = secret::random_bytes();
    let event_key: [u8; 32] = secret::random_bytes();
    let mut transaction = tenant_transaction(database, id).await?;
    sqlx::query(
        "INSERT INTO tenants (tenant_id, name, asset_key, event_key) VALUES ($1, $2, $3, $4)",
    )
    .bind(id.uuid())
    .bind(name)
    .bind(asset_key.as_slice())
    .bind(event_key.as_slice())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(id)
}

/// Up to `count` tenants, in order of identifier, after the tenant `after`
/// when it is given.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    database: &Database,
    after: Option<Uuid>,
    count: i64,
) -> Result<Vec<Tenant>, sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let tenants = sqlx::query_as(concat!(
        "SELECT ",
        tenant_columns!(),
        " FROM tenants WHERE $1::uuid IS NULL OR tenant_id > $1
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
pub(crate) async fn list_identifiers(database: &Database) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut transaction = directory_transaction(database).await?;
    let tenants = sqlx::query_scalar("SELECT tenant_id FROM tenants")
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(tenants)
}

/// The tenant `id`.
///
/// # Errors
///
/// Fails when there is no such tenant, or the database fails.
pub async fn get(database: &Database, id: TenantId) -> Result<Tenant, TenantError> {
    let mut transaction = directory_transaction(database).await?;
    let tenant = sqlx::query_as(concat!(
        "SELECT ",
        tenant_columns!(),
        " FROM tenants WHERE tenant_id = $1"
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
/// # Errors
///
/// Fails when there is no such tenant, the tenant is being deleted, or the
/// database fails.
pub async fn set_state(
    database: &Database,
    id: TenantId,
    state: TenantState,
) -> Result<Tenant, TenantError> {
    let mut transaction = tenant_transaction(database, id).await?;
    let updated = sqlx::query_as(concat!(
        "UPDATE tenants SET state = $1 WHERE state <> 'deleting' RETURNING ",
        tenant_columns!()
    ))
    .bind(state)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    match updated {
        Some(tenant) => Ok(tenant),
        None => Err(TenantError::Deleting(get(database, id).await?.id)),
    }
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

/// A tenant that cannot be read, suspended, or reinstated. The command can
/// be repeated.
#[derive(Debug, Error)]
pub enum TenantError {
    /// There is no such tenant.
    #[error("there is no tenant {0}")]
    UnknownTenant(TenantId),
    /// The tenant is being deleted, so it is neither suspended nor
    /// reinstated.
    #[error("the tenant {0} is being deleted")]
    Deleting(TenantId),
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
