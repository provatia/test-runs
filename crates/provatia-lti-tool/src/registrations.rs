//! The learning platforms the tool is registered with.

use provatia_kernel_client::ApiCredential;
use provatia_lti::Platform;
use provatia_service::lift_statement_timeout;
use provatia_service::sealing::SealingKeys;
use reqwest::Url;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;

use crate::database::{act_for, directory_transaction, next_id, registration_transaction};
use crate::id::RegistrationId;

/// A learning platform's registration: what the learning platform told the
/// operator, and the API credential of the tenant it is bound to.
#[derive(Debug)]
pub struct Registration {
    /// The learning platform as `provatia-lti` validates its messages and
    /// reaches its services.
    pub platform: Platform,
    /// The API credential the tool uses for the learning platform's tenant.
    pub api_credential: ApiCredential,
}

/// What an issuer and an optional client identifier select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuerRegistration {
    /// The one registration they select.
    Registered(RegistrationId),
    /// None: the issuer, or the issuer with the client identifier, is not
    /// registered.
    Unregistered,
    /// Several registrations of the issuer, since no client identifier was
    /// given.
    Ambiguous,
}

/// The context the API credential of the registration `id`, bound to
/// `tenant`, is sealed for, so that it opens for that registration alone.
pub(crate) fn api_credential_context(id: RegistrationId, tenant: &str) -> Vec<u8> {
    format!("api_credential {} {tenant}", id.0).into_bytes()
}

/// Stores `registration`, with its API credential sealed under `keys` and the
/// deployments that the tool accepts messages for, returning its identifier:
/// the directory adds its row, and the transaction, acting for it then, its
/// deployments.
///
/// # Errors
///
/// Refuses a second registration of an issuer and client identifier, and
/// returns a failure of the database.
pub async fn insert(
    pool: &PgPool,
    keys: &SealingKeys,
    registration: &Registration,
    deployment_ids: &[String],
) -> Result<RegistrationId, RegistrationError> {
    let platform = &registration.platform;
    let credential = &registration.api_credential;
    let mut transaction = directory_transaction(pool).await?;
    let id = next_id(&mut transaction, ("registrations", "registration_id")).await?;
    let context = api_credential_context(RegistrationId(id), credential.tenant());
    let stored = sqlx::query(
        "INSERT INTO registrations
             (registration_id, issuer, client_id, tenant_id, key_set_url, authorization_url,
              token_url, token_audience, api_credential)
         OVERRIDING SYSTEM VALUE
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (issuer, client_id) DO NOTHING",
    )
    .bind(id)
    .bind(&platform.issuer)
    .bind(&platform.client_id)
    .bind(credential.tenant())
    .bind(platform.key_set_url.as_str())
    .bind(platform.authorization_url.as_str())
    .bind(platform.token_url.as_str())
    .bind(platform.token_audience.as_deref())
    .bind(keys.seal(credential.secret().as_bytes(), &context))
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if stored == 0 {
        return Err(RegistrationError::AlreadyRegistered);
    }
    act_for(&mut transaction, RegistrationId(id)).await?;
    insert_deployments(&mut transaction, id, deployment_ids).await?;
    transaction.commit().await?;
    Ok(RegistrationId(id))
}

/// What [`update`] changes of a registration: each value given replaces the
/// stored one, and each `None`, or no deployment, keeps it.
#[derive(Debug, Default)]
pub struct RegistrationChange {
    /// The deployments the tool accepts messages for, in place of the
    /// stored ones.
    pub deployment_ids: Vec<String>,
    /// The URL of the learning platform's key set.
    pub key_set_url: Option<Url>,
    /// The learning platform's OpenID Connect authorisation endpoint.
    pub authorization_url: Option<Url>,
    /// The learning platform's OAuth 2.0 token endpoint.
    pub token_url: Option<Url>,
    /// The audience of the tool's client assertions; the empty text for the
    /// token endpoint's URL.
    pub token_audience: Option<String>,
    /// An API credential of the tenant the registration is bound to.
    pub api_credential: Option<ApiCredential>,
}

/// Applies `change` to the registration `id`, and returns each deployment it
/// leaves out, which is deleted, with the number of links bound in it, which
/// are deleted with it as its deep linking sessions are. An API credential is
/// sealed under `keys`.
///
/// # Errors
///
/// Refuses a registration that is not stored and an API credential of
/// another tenant, and returns a failure of the database.
pub async fn update(
    pool: &PgPool,
    keys: &SealingKeys,
    id: RegistrationId,
    change: &RegistrationChange,
) -> Result<Vec<(String, i64)>, RegistrationError> {
    let mut transaction = registration_transaction(pool, id).await?;
    let tenant: String = sqlx::query_scalar(
        "SELECT tenant_id FROM registrations WHERE registration_id = $1 FOR UPDATE",
    )
    .bind(id.0)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(RegistrationError::NotRegistered)?;
    let api_credential = match &change.api_credential {
        Some(credential) if credential.tenant() != tenant => {
            return Err(RegistrationError::OtherTenant);
        }
        given => given.as_ref().map(|credential| {
            keys.seal(
                credential.secret().as_bytes(),
                &api_credential_context(id, &tenant),
            )
        }),
    };
    sqlx::query(
        "UPDATE registrations SET key_set_url = coalesce($2, key_set_url),
             authorization_url = coalesce($3, authorization_url),
             token_url = coalesce($4, token_url),
             api_credential = coalesce($5, api_credential),
             token_audience = nullif(coalesce($6, token_audience), '')
         WHERE registration_id = $1",
    )
    .bind(id.0)
    .bind(change.key_set_url.as_ref().map(Url::as_str))
    .bind(change.authorization_url.as_ref().map(Url::as_str))
    .bind(change.token_url.as_ref().map(Url::as_str))
    .bind(api_credential)
    .bind(change.token_audience.as_deref())
    .execute(&mut *transaction)
    .await?;
    let mut deleted = Vec::new();
    if !change.deployment_ids.is_empty() {
        // The links are counted as they were before the statement.
        deleted = sqlx::query_as(
            "WITH deleted AS (
                 DELETE FROM deployments
                 WHERE registration_id = $1 AND deployment_id <> ALL($2)
                 RETURNING registration_id, deployment_id
             )
             SELECT deployment_id, count(resource_link_id)
             FROM deleted LEFT JOIN links USING (registration_id, deployment_id)
             GROUP BY deployment_id ORDER BY deployment_id",
        )
        .bind(id.0)
        .bind(&change.deployment_ids)
        .fetch_all(&mut *transaction)
        .await?;
        insert_deployments(&mut transaction, id.0, &change.deployment_ids).await?;
    }
    transaction.commit().await?;
    Ok(deleted)
}

/// Adds to the registration `id` those of `deployment_ids` it lacks, each
/// once.
async fn insert_deployments(
    connection: &mut PgConnection,
    id: i64,
    deployment_ids: &[String],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO deployments (registration_id, deployment_id)
         SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(deployment_ids)
    .execute(connection)
    .await
    .map(drop)
}

/// Deletes the registration `id`, and with it everything the tool stores
/// about its learning platform. An attempt whose scores go through another
/// registration of the tenant too stays, as that one's.
///
/// # Errors
///
/// Refuses a registration that is not stored, and returns a failure of the
/// database.
pub async fn delete(pool: &PgPool, id: RegistrationId) -> Result<(), RegistrationError> {
    let mut transaction = registration_transaction(pool, id).await?;
    lift_statement_timeout(&mut transaction).await?;
    sqlx::query(
        "UPDATE attempts SET registration_id = given.registration_id
         FROM attempt_line_items AS given
         WHERE attempts.registration_id = $1 AND given.attempt_id = attempts.attempt_id
             AND given.registration_id <> $1",
    )
    .bind(id.0)
    .execute(&mut *transaction)
    .await?;
    let deleted = sqlx::query("DELETE FROM registrations WHERE registration_id = $1")
        .bind(id.0)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    transaction.commit().await?;
    if deleted == 0 {
        return Err(RegistrationError::NotRegistered);
    }
    Ok(())
}

/// Which registration the learning platform `issuer` has with the client
/// identifier `client_id`, or with any client identifier when `client_id` is
/// `None`, which the login parameter `client_id` may be (LTI Core 1.3,
/// section 4.1.3).
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn find_by_issuer(
    pool: &PgPool,
    issuer: &str,
    client_id: Option<&str>,
) -> Result<IssuerRegistration, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT registration_id FROM registrations
         WHERE issuer = $1 AND ($2::text IS NULL OR client_id = $2) LIMIT 2",
    )
    .bind(issuer)
    .bind(client_id)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(match ids.as_slice() {
        [] => IssuerRegistration::Unregistered,
        [id] => IssuerRegistration::Registered(RegistrationId(*id)),
        _ => IssuerRegistration::Ambiguous,
    })
}

/// The registration `id`, if it is stored, with its API credential opened
/// with `keys`. Its deployments are not read, which may be thousands.
///
/// # Errors
///
/// Returns a failure of the database, an API credential that does not open,
/// or a stored URL that does not parse.
pub async fn load(
    pool: &PgPool,
    keys: &SealingKeys,
    id: RegistrationId,
) -> Result<Option<Registration>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, id).await?;
    let row: Option<RegistrationRow> = sqlx::query_as(
        "SELECT issuer, client_id, tenant_id, key_set_url, authorization_url, token_url,
             token_audience, api_credential
         FROM registrations WHERE registration_id = $1",
    )
    .bind(id.0)
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    row.map(|row| row.into_registration(keys, id)).transpose()
}

/// Whether the tool accepts messages for the deployment `deployment_id` of the
/// registration `id`.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn has_deployment(
    pool: &PgPool,
    id: RegistrationId,
    deployment_id: &str,
) -> Result<bool, sqlx::Error> {
    let mut transaction = registration_transaction(pool, id).await?;
    let has_deployment = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM deployments WHERE registration_id = $1 AND deployment_id = $2)",
    )
    .bind(id.0)
    .bind(deployment_id)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(has_deployment)
}

/// Each registration as an operator reads it: a JSON object with the number
/// by which the log names it, its issuer, client identifier, tenant,
/// endpoints, and audience of client assertions, and its deployments, each
/// with the number of links bound in it. It holds nothing of the API
/// credential.
///
/// # Errors
///
/// Returns a failure of the database.
pub async fn describe(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let mut descriptions = Vec::new();
    for id in list(pool).await? {
        let mut transaction = registration_transaction(pool, id).await?;
        let description: Option<String> = sqlx::query_scalar(
            "SELECT row_to_json(described)::text FROM (
                 SELECT registration_id AS registration, issuer, client_id, tenant_id AS tenant,
                     key_set_url, authorization_url, token_url, token_audience,
                     ARRAY(SELECT row_to_json(deployment) FROM (
                         SELECT deployment_id, count(resource_link_id) AS links
                         FROM deployments LEFT JOIN links USING (registration_id, deployment_id)
                         WHERE registration_id = $1
                         GROUP BY deployment_id ORDER BY deployment_id
                     ) AS deployment) AS deployments
                 FROM registrations WHERE registration_id = $1
             ) AS described",
        )
        .bind(id.0)
        .fetch_optional(&mut *transaction)
        .await?;
        transaction.commit().await?;
        descriptions.extend(description);
    }
    Ok(descriptions)
}

/// The identifiers of the registrations.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn list(pool: &PgPool) -> Result<Vec<RegistrationId>, sqlx::Error> {
    let mut transaction = directory_transaction(pool).await?;
    let ids: Vec<i64> =
        sqlx::query_scalar("SELECT registration_id FROM registrations ORDER BY registration_id")
            .fetch_all(&mut *transaction)
            .await?;
    transaction.commit().await?;
    Ok(ids.into_iter().map(RegistrationId).collect())
}

/// A registration that cannot be stored, changed, or removed. Nothing of
/// it is stored, changed, or removed.
#[derive(Debug, Error)]
pub enum RegistrationError {
    /// A learning platform is already registered with the issuer and client
    /// identifier.
    #[error("a learning platform with this issuer and client identifier is registered")]
    AlreadyRegistered,
    /// The registration to change or remove is not stored.
    #[error("the learning platform is not registered")]
    NotRegistered,
    /// The API credential of a change belongs to another tenant than the
    /// registration's.
    #[error(
        "the API credential belongs to another tenant than the registration's; remove the registration and register the learning platform again to bind it to another tenant"
    )]
    OtherTenant,
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl RegistrationError {
    /// Whether the change was refused, and so what it was given must change
    /// before it can succeed.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        !matches!(self, Self::Database(_))
    }
}

/// A registration as its row reads.
#[derive(sqlx::FromRow)]
struct RegistrationRow {
    issuer: String,
    client_id: String,
    tenant_id: String,
    key_set_url: String,
    authorization_url: String,
    token_url: String,
    token_audience: Option<String>,
    api_credential: Vec<u8>,
}

impl RegistrationRow {
    /// The registration `id` that the row holds, with its API credential
    /// opened with `keys`.
    fn into_registration(
        self,
        keys: &SealingKeys,
        id: RegistrationId,
    ) -> Result<Registration, sqlx::Error> {
        let url =
            |value: &str| Url::parse(value).map_err(|error| sqlx::Error::Decode(Box::new(error)));
        let context = api_credential_context(id, &self.tenant_id);
        let credential = keys
            .open(&self.api_credential, &context)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        let credential = String::from_utf8(credential)
            .map_err(|error| sqlx::Error::Decode(Box::new(error.utf8_error())))?;
        let registration = Registration {
            platform: Platform {
                issuer: self.issuer,
                client_id: self.client_id,
                key_set_url: url(&self.key_set_url)?,
                authorization_url: url(&self.authorization_url)?,
                token_url: url(&self.token_url)?,
                token_audience: self.token_audience,
            },
            api_credential: ApiCredential::new(credential)
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
        };
        Ok(registration)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use provatia_lti_tool_testing::secret_keys;

    /// Registers the issuer `https://platform.example` with the client
    /// identifier `client_id`.
    pub(crate) async fn register(pool: &PgPool, client_id: &str) -> RegistrationId {
        let url =
            |path: &str| Url::parse(&format!("https://platform.example/{path}")).expect("a URL");
        let registration = Registration {
            platform: Platform {
                issuer: "https://platform.example".to_owned(),
                client_id: client_id.to_owned(),
                key_set_url: url("jwks"),
                authorization_url: url("authorize"),
                token_url: url("token"),
                token_audience: None,
            },
            api_credential: ApiCredential::new(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000".to_owned(),
            )
            .expect("an API credential"),
        };
        let deployment_ids = ["deployment-1".to_owned()];
        insert(pool, &secret_keys(), &registration, &deployment_ids)
            .await
            .expect("a registration")
    }
}
