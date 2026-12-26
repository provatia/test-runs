//! API credentials of a tenant: issuing one with its scopes and an optional
//! expiry time, listing them without their secrets, and revoking one, by the
//! operator's commands; and the API credential of a request, which a client
//! reads.

use axum::Json;
use serde::Serialize;
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;
use uuid::Uuid;

use super::authentication::Credential;
use super::scope::Scope;
use super::{Directory, TenantLookupError};
use crate::api::problem::{ApiCredentialProblems, Problem};
use crate::database::locks::{LockKey, LockMode, lock};
use crate::database::{Database, tenant_transaction};
use crate::id::{CredentialId, TenantId};
use crate::secret;

/// The columns of an API credential, as [`ApiCredential`] reads them.
macro_rules! credential_columns {
    () => {
        "credential_id AS id, scopes, created_at, expires_at, revoked_at"
    };
}

/// An API credential of a tenant, without its secret, which is shown only
/// when it is issued.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ApiCredential {
    /// The credential's identifier, which events name as their actor.
    #[sqlx(try_from = "Uuid")]
    pub id: CredentialId,
    /// What the credential allows.
    #[sqlx(try_from = "Vec<String>")]
    scopes: Scopes,
    /// When it was issued.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// When it stops authenticating, if it was issued with an expiry time.
    #[serde(with = "time::serde::rfc3339::option")]
    expires_at: Option<OffsetDateTime>,
    /// When it was revoked, if it was.
    #[serde(with = "time::serde::rfc3339::option")]
    revoked_at: Option<OffsetDateTime>,
}

/// The API credential of a request, as the client that holds it reads it:
/// without its secret, which the client has.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RequestCredential {
    /// The credential's identifier, which events name as their actor.
    id: CredentialId,
    /// The tenant the credential belongs to.
    tenant: TenantId,
    /// What the credential allows.
    scopes: Vec<Scope>,
    /// When it stops authenticating, if it was issued with an expiry time.
    #[serde(with = "time::serde::rfc3339::option")]
    expires_at: Option<OffsetDateTime>,
}

#[utoipa::path(
    get,
    path = "/credential",
    operation_id = "get_request_credential",
    tag = "credential",
    summary = "Read the API credential of the request",
    description = "The API credential the request carries, whatever its scopes: its identifier, tenant, scopes, \
                   and expiry time, without its secret, so that a client learns what it may do before it acts.",
    responses(
        (status = 200, description = "The API credential of the request", body = RequestCredential),
        ApiCredentialProblems,
        (
            status = 403,
            description = "The credential's tenant is suspended: `tenant_suspended`",
            body = Problem,
            content_type = "application/problem+json",
            headers(("WWW-Authenticate" = String, description = "The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`")),
        ),
    ),
    security(("api_credential" = [])),
)]
pub(crate) async fn get_request_credential(credential: Credential) -> Json<RequestCredential> {
    Json(RequestCredential {
        id: credential.id,
        tenant: credential.tenant,
        scopes: credential.scopes,
        expires_at: credential.expires_at,
    })
}

/// The scopes of a stored credential. A stored scope this build does not
/// know grants nothing, so it is left out.
#[derive(Debug, Serialize)]
pub(crate) struct Scopes(pub(crate) Vec<Scope>);

impl From<Vec<String>> for Scopes {
    fn from(names: Vec<String>) -> Self {
        Self(names.iter().filter_map(|name| name.parse().ok()).collect())
    }
}

/// The database that holds `tenant`'s data.
///
/// # Errors
///
/// Fails when the directory has no such tenant, or the lookup fails.
pub async fn tenant_database(
    directory: &Directory,
    tenant: TenantId,
) -> Result<Database, CredentialError> {
    directory
        .look_up(tenant)
        .await
        .map_err(CredentialError::Lookup)?
        .ok_or_else(|| CredentialError::UnknownTenant(tenant))
}

/// Reads `text` as an expiry time, which is written as an RFC 3339 time.
///
/// # Errors
///
/// Returns why the text is not an RFC 3339 time.
pub fn read_expiry_time(text: &str) -> Result<OffsetDateTime, time::error::Parse> {
    OffsetDateTime::parse(text, &Rfc3339)
}

/// Issues `tenant`, whose data `database` holds, an API credential with
/// `scopes`, which authenticates until it is revoked or, when `expires_at`
/// is given, until then, and returns its secret, which cannot be retrieved
/// again: only its digest is stored. Whether `expires_at` has passed is told
/// by the database's clock, which verification reads too.
///
/// # Errors
///
/// Fails when `expires_at` has passed; when `scopes` start attempts, as a
/// credential of the tenant that still authenticates does, unless
/// `even_if_another_starts_attempts`; or when the database fails.
pub async fn issue(
    database: &Database,
    tenant: TenantId,
    scopes: &[Scope],
    expires_at: Option<OffsetDateTime>,
    even_if_another_starts_attempts: bool,
) -> Result<String, CredentialError> {
    let secret = secret::new_credential(tenant);
    let mut transaction = tenant_transaction(database, tenant).await?;
    if scopes.contains(&Scope::AttemptsWrite) && !even_if_another_starts_attempts {
        lock(
            &mut transaction,
            LockKey::StartingCredentials(tenant),
            LockMode::Exclusive,
        )
        .await?;
        let another: Option<Uuid> = sqlx::query_scalar(
            "SELECT credential_id FROM api_credentials
             WHERE $1 = ANY(scopes) AND revoked_at IS NULL
               AND (expires_at IS NULL OR expires_at > now())
             ORDER BY credential_id LIMIT 1",
        )
        .bind(Scope::AttemptsWrite.name())
        .fetch_optional(&mut *transaction)
        .await?;
        if let Some(another) = another {
            return Err(CredentialError::AnotherStartsAttempts(another.into()));
        }
    }
    let issued = sqlx::query(
        "INSERT INTO api_credentials (tenant_id, credential_id, secret_digest, scopes, expires_at)
         SELECT $1, $2, $3, $4, $5 WHERE $5::timestamptz IS NULL OR $5 > now()",
    )
    .bind(tenant.uuid())
    .bind(CredentialId::generate().uuid())
    .bind(provatia_api::secret_digest(&secret))
    .bind(scopes.iter().map(|scope| scope.name()).collect::<Vec<_>>())
    .bind(expires_at)
    .execute(&mut *transaction)
    .await?;
    if issued.rows_affected() == 0 {
        return Err(CredentialError::ExpiryPassed);
    }
    transaction.commit().await?;
    Ok(secret)
}

/// Up to `count` of `tenant`'s API credentials, in order of identifier,
/// after the credential `after` when it is given.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn list(
    database: &Database,
    tenant: TenantId,
    after: Option<Uuid>,
    count: i64,
) -> Result<Vec<ApiCredential>, CredentialError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let credentials = sqlx::query_as(concat!(
        "SELECT ",
        credential_columns!(),
        " FROM api_credentials
         WHERE $1::uuid IS NULL OR credential_id > $1
         ORDER BY credential_id LIMIT $2"
    ))
    .bind(after)
    .bind(count)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(credentials)
}

/// Revokes `tenant`'s API credential `id`, which authenticates no request
/// from the commit on, and returns it. A credential already revoked keeps
/// the time it was first revoked.
///
/// # Errors
///
/// Fails when the tenant has no such credential, or the database fails.
pub async fn revoke(
    database: &Database,
    tenant: TenantId,
    id: CredentialId,
) -> Result<ApiCredential, CredentialError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let credential = sqlx::query_as(concat!(
        "UPDATE api_credentials SET revoked_at = coalesce(revoked_at, now())
         WHERE credential_id = $1 RETURNING ",
        credential_columns!()
    ))
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(CredentialError::UnknownCredential(id))?;
    transaction.commit().await?;
    Ok(credential)
}

/// An API credential that cannot be issued, listed, or revoked. Its
/// transaction is rolled back, so the operator may try again.
#[derive(Debug, Error)]
pub enum CredentialError {
    /// The tenant directory has no such tenant.
    #[error("the tenant directory has no tenant {0}")]
    UnknownTenant(TenantId),
    /// The tenant has no such credential.
    #[error("the tenant has no API credential {0}")]
    UnknownCredential(CredentialId),
    /// The expiry time given has passed.
    #[error("the expiry time has passed")]
    ExpiryPassed,
    /// This credential of the tenant starts attempts already.
    #[error(
        "the credential {0} of this tenant starts attempts already. Whoever holds a second \
         one starts attempts in every delivery of the tenant, those of the other client included. \
         Create a tenant for the new client. To replace the old credential, add \
         --even-if-another-starts-attempts."
    )]
    AnotherStartsAttempts(CredentialId),
    /// The tenant's database cannot be found.
    #[error("the tenant's database cannot be found")]
    Lookup(#[source] TenantLookupError),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl CredentialError {
    /// Whether the command was refused, having changed nothing, and so what
    /// it was given or found must change before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        !matches!(self, Self::Lookup(_) | Self::Database(_))
    }
}
