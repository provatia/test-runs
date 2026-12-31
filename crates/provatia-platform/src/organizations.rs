//! Organisations, each bound to the tenant of an API credential that the
//! kernel returns with every scope the assessment platform uses, and each
//! tenant to one organisation: creating one, with the API credential
//! sealed, renaming one, replacing its API credential, listing them, and
//! removing one with everything stored of it.

use std::str::FromStr;

use provatia_api::EVENT_LIFETIME;
use provatia_api::text::{TextError, bounded};
use provatia_kernel_client::{ApiCredential, Client, KernelUrl, RequestError, Scope, TenantId};
use provatia_service::lift_statement_timeout;
use provatia_service::sealing::{OpenError, SealingKeys};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::database::{
    act_for, act_for_directory, directory_transaction, organization_transaction,
};
use crate::examinations;
use crate::id::{ExaminationId, OrganizationId};
use crate::queue::{self, Kind};
use crate::records::{self, Actor, AuditRecord};

/// The bytes of the key that encrypts the positions of an organisation's
/// event log, those of AES-256's.
const EVENT_KEY_BYTES: usize = 32;

/// The scopes of the kernel an organisation's API credential carries: the
/// assessment platform reads and writes content, deliveries, and attempts,
/// reads and scores results, and reads the event log.
const REQUIRED_SCOPES: [Scope; 9] = [
    Scope::ContentRead,
    Scope::ContentWrite,
    Scope::DeliveriesRead,
    Scope::DeliveriesWrite,
    Scope::AttemptsRead,
    Scope::AttemptsWrite,
    Scope::ResultsRead,
    Scope::ResultsScore,
    Scope::EventsRead,
];

/// The characters an organisation's name holds at most.
const MAX_NAME_CHARACTERS: usize = 200;

/// An organisation's name: 1 to 200 characters, none a control character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationName(String);

impl OrganizationName {
    /// The name as given.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for OrganizationName {
    type Err = TextError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        bounded(name, MAX_NAME_CHARACTERS).map(Self)
    }
}

/// An organisation as the operator lists it.
#[derive(Debug, Serialize)]
pub struct ListedOrganization {
    /// Its identifier.
    pub id: OrganizationId,
    /// Its name.
    pub(crate) name: String,
    /// The tenant it is bound to.
    pub(crate) tenant: TenantId,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) created_at: OffsetDateTime,
}

/// The tenant of `credential`, read from the kernel at `kernel_url`, once
/// the kernel returns the credential with every scope an organisation's API
/// credential carries: `content:read`, `content:write`, `deliveries:read`,
/// `deliveries:write`, `attempts:read`, `attempts:write`, `results:read`,
/// `results:score`, and `events:read`.
///
/// # Errors
///
/// Returns why the kernel did not return the credential, such as its
/// refusal of a revoked one, or the scopes the credential lacks.
pub async fn bound_tenant(
    kernel_url: KernelUrl,
    credential: ApiCredential,
) -> Result<TenantId, BindingError> {
    let read = Client::new(kernel_url, credential)
        .get_credential()
        .await
        .map_err(BindingError::Unread)?;
    let lacking = read.lacking(&REQUIRED_SCOPES);
    if lacking.is_empty() {
        Ok(read.tenant)
    } else {
        Err(BindingError::Lacking(lacking))
    }
}

/// Creates an organisation named `name`, bound to `tenant`, whose requests
/// to the kernel carry `credential`, sealed under `key`, with the audit
/// record of the operator's command, and returns its identifier.
///
/// # Errors
///
/// Returns the organisation `tenant` is bound to already, or the database's
/// error.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
pub async fn create(
    pool: &PgPool,
    key: &SealingKeys,
    name: &OrganizationName,
    tenant: &TenantId,
    credential: &ApiCredential,
) -> Result<OrganizationId, CreationError> {
    let organization = OrganizationId::generate();
    let mut transaction = directory_transaction(pool).await?;
    let inserted = sqlx::query(
        "INSERT INTO organization_directory (organization_id, name, tenant_id) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id) DO NOTHING",
    )
    .bind(organization)
    .bind(name.as_str())
    .bind(tenant.as_str())
    .execute(&mut *transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        let bound: Uuid = sqlx::query_scalar(
            "SELECT organization_id FROM organization_directory WHERE tenant_id = $1",
        )
        .bind(tenant.as_str())
        .fetch_one(&mut *transaction)
        .await?;
        return Err(CreationError::TenantBound(OrganizationId::from(bound)));
    }
    act_for(&mut transaction, organization).await?;
    let mut event_key = [0; EVENT_KEY_BYTES];
    getrandom::fill(&mut event_key).expect("the operating system supplies random bytes");
    sqlx::query(
        "INSERT INTO organizations (organization_id, api_credential, event_key) VALUES ($1, $2, $3)",
    )
    .bind(organization)
    .bind(key.seal(
        credential.secret().as_bytes(),
        &api_credential_context(organization),
    ))
    .bind(event_key.as_slice())
    .execute(&mut *transaction)
    .await?;
    // From then on the row stays queued, due when the next record expires.
    queue::insert_after(&mut transaction, Kind::ExpiredRecords, EVENT_LIFETIME).await?;
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[AuditRecord::new("organization.create", &organization)],
        &[],
    )
    .await?;
    transaction.commit().await?;
    Ok(organization)
}

/// The tenant `organization` is bound to, or `None` when no organisation
/// has the identifier.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_tenant(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<Option<TenantId>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let tenant: Option<String> = sqlx::query_scalar(
        "SELECT tenant_id FROM organization_directory WHERE organization_id = $1",
    )
    .bind(organization)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(tenant.map(TenantId::from))
}

/// The name of the organisation `transaction` acts for.
pub(crate) async fn load_name(transaction: &mut PgConnection) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT name FROM organization_directory")
        .fetch_one(transaction)
        .await
}

/// The bytes of the key that encrypts the positions of the event log of
/// the organisation `transaction` acts for.
pub(crate) async fn load_event_key(transaction: &mut PgConnection) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT event_key FROM organizations")
        .fetch_one(transaction)
        .await
}

/// Replaces the API credential of `organization` with `credential`, sealed
/// under `key`, with the audit record of the operator's command; the
/// organisation's next request to the kernel carries it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_api_credential(
    pool: &PgPool,
    key: &SealingKeys,
    organization: OrganizationId,
    credential: &ApiCredential,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    sqlx::query("UPDATE organizations SET api_credential = $2 WHERE organization_id = $1")
        .bind(organization)
        .bind(key.seal(
            credential.secret().as_bytes(),
            &api_credential_context(organization),
        ))
        .execute(&mut *transaction)
        .await?;
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[AuditRecord::new(
            "organization.replace_credential",
            &organization,
        )],
        &[],
    )
    .await?;
    transaction.commit().await
}

/// Gives `organization` `name`, with the audit record of the operator's
/// command unless it has that name already.
///
/// # Errors
///
/// Returns that no organisation has the identifier, or the database's
/// error.
pub async fn rename(
    pool: &PgPool,
    organization: OrganizationId,
    name: &OrganizationName,
) -> Result<(), RenamingError> {
    let mut transaction = directory_transaction(pool).await?;
    let held: String = sqlx::query_scalar(
        "SELECT name FROM organization_directory WHERE organization_id = $1 FOR UPDATE",
    )
    .bind(organization)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(RenamingError::Unknown)?;
    if held == name.as_str() {
        return Ok(());
    }
    sqlx::query("UPDATE organization_directory SET name = $2 WHERE organization_id = $1")
        .bind(organization)
        .bind(name.as_str())
        .execute(&mut *transaction)
        .await?;
    act_for(&mut transaction, organization).await?;
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[AuditRecord::new("organization.rename", &organization)],
        &[],
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// Removes `organization` with everything the assessment platform stores
/// of it, and returns its tenant, of which the kernel keeps what it holds.
/// Refuses while one of its examinations is published, unless
/// `even_if_published`: their close would need the kernel, which refuses a
/// suspended tenant's.
///
/// # Errors
///
/// Returns the published examinations, that no organisation has the
/// identifier, or the database's error.
pub async fn delete(
    pool: &PgPool,
    organization: OrganizationId,
    even_if_published: bool,
) -> Result<TenantId, RemovalError> {
    let mut transaction = organization_transaction(pool, organization).await?;
    // The lock conflicts with the key share lock an insert of any row of the
    // organisation takes, so no examination is created, and so published,
    // until the removal ends; the examinations held are then locked too.
    sqlx::query("SELECT organization_id FROM organizations WHERE organization_id = $1 FOR UPDATE")
        .bind(organization)
        .execute(&mut *transaction)
        .await?;
    if !even_if_published {
        let published = examinations::list_published(&mut transaction).await?;
        if !published.is_empty() {
            return Err(RemovalError::Published(published));
        }
    }
    act_for_directory(&mut transaction).await?;
    lift_statement_timeout(&mut transaction).await?;
    let tenant: Option<String> = sqlx::query_scalar(
        "DELETE FROM organization_directory WHERE organization_id = $1 RETURNING tenant_id",
    )
    .bind(organization)
    .fetch_optional(&mut *transaction)
    .await?;
    let tenant = tenant.ok_or(RemovalError::Unknown)?;
    transaction.commit().await?;
    Ok(TenantId::from(tenant))
}

/// The API credential of `organization`, which `transaction` acts for,
/// opened with `key`.
///
/// # Errors
///
/// Returns the database's error, or that the credential stored does not
/// open with `key` or is not an API credential.
pub(crate) async fn api_credential(
    transaction: &mut PgConnection,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<ApiCredential, CredentialError> {
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT api_credential FROM organizations WHERE organization_id = $1")
            .bind(organization)
            .fetch_one(transaction)
            .await
            .map_err(CredentialError::Database)?;
    let opened = key
        .open(&sealed, &api_credential_context(organization))
        .map_err(CredentialError::Sealed)?;
    String::from_utf8(opened)
        .ok()
        .and_then(|secret| ApiCredential::new(secret).ok())
        .ok_or_else(|| CredentialError::Unreadable)
}

/// The identifier of every organisation, read by `transaction`, which acts for
/// the directory.
pub(crate) async fn list_ids(
    transaction: &mut PgConnection,
) -> Result<Vec<OrganizationId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT organization_id FROM organization_directory ORDER BY organization_id",
    )
    .fetch_all(transaction)
    .await
}

/// Every organisation, the earliest created first.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(pool: &PgPool) -> Result<Vec<ListedOrganization>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let rows: Vec<(OrganizationId, String, String, OffsetDateTime)> = sqlx::query_as(
        "SELECT organization_id, name, tenant_id, created_at FROM organization_directory
         ORDER BY created_at, organization_id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, tenant, created_at)| ListedOrganization {
            id,
            name,
            tenant: TenantId::from(tenant),
            created_at,
        })
        .collect())
}

/// An API credential an organisation cannot be bound to.
#[derive(Debug, Error)]
pub enum BindingError {
    /// The kernel did not return the credential.
    #[error("the kernel does not return the API credential")]
    Unread(#[source] RequestError),
    /// The credential lacks these of the scopes an organisation's API
    /// credential carries.
    #[error("the API credential lacks the scopes {}", .0.join(", "))]
    Lacking(Vec<&'static str>),
}

impl BindingError {
    /// Whether another credential is needed, unlike a kernel that fails or
    /// does not answer.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        match self {
            Self::Unread(error) => error.is_refusal(),
            Self::Lacking(_) => true,
        }
    }
}

/// An organisation that cannot be created.
#[derive(Debug, Error)]
pub enum CreationError {
    /// The tenant is bound to this organisation already.
    #[error("the tenant is bound to the organisation {0} already")]
    TenantBound(OrganizationId),
    /// The database failed.
    #[error("the organisation cannot be stored")]
    Database(#[from] sqlx::Error),
}

/// An organisation that cannot be renamed.
#[derive(Debug, Error)]
pub enum RenamingError {
    /// No organisation has the identifier.
    #[error("no organisation has the identifier")]
    Unknown,
    /// The database failed.
    #[error("the organisation cannot be renamed")]
    Database(#[from] sqlx::Error),
}

/// An organisation that cannot be removed.
#[derive(Debug, Error)]
pub enum RemovalError {
    /// These examinations of it are published.
    #[error("the organisation's examinations {} are published; close them first, or, once its tenant is suspended in the kernel, remove them with it by --even-if-published", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))]
    Published(Vec<ExaminationId>),
    /// No organisation has the identifier.
    #[error("no organisation has the identifier")]
    Unknown,
    /// The database failed.
    #[error("the organisation cannot be removed")]
    Database(#[from] sqlx::Error),
}

/// An organisation's API credential that cannot be read.
#[derive(Debug, Error)]
pub enum CredentialError {
    /// The database failed.
    #[error("the organisation's API credential cannot be read")]
    Database(#[from] sqlx::Error),
    /// The credential stored does not open with the key.
    #[error("the organisation's API credential does not open")]
    Sealed(#[source] OpenError),
    /// The credential stored opens, but is not an API credential.
    #[error("the organisation's API credential stored is not one")]
    Unreadable,
}

/// The context an organisation's API credential is sealed for, so that it
/// opens for that organisation alone.
pub(crate) fn api_credential_context(organization: OrganizationId) -> Vec<u8> {
    [b"api_credential".as_slice(), organization.uuid().as_bytes()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_api::text::TextError;

    #[test]
    fn a_name_has_1_to_200_characters() {
        let refused = Err(TextError::Length {
            max_characters: 200,
        });
        assert!("é".repeat(200).parse::<OrganizationName>().is_ok());
        assert_eq!("".parse::<OrganizationName>(), refused);
        assert_eq!("é".repeat(201).parse::<OrganizationName>(), refused);
    }
}
