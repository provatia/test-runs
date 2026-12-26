//! API credentials of a tenant: issuing one with its scopes and an optional
//! expiry time, listing them without their secrets, and revoking one, from
//! the command line or through the operator endpoints; and the API
//! credential of a request, which a client reads.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_service::transactions::uninterrupted;
use serde::Serialize;
use serde_json::json;
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::ToSchema;
use uuid::Uuid;

use super::scope::Scope;
use super::{Directory, TenantLookupError, tenants};
use provatia_api::member;

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{
    ApiCredentialProblems, ApiError, Code, Invalid, OperatorCredentialProblems, Problem,
};
use crate::database::locks::{LockKey, LockMode, lock};
use crate::database::{Database, directory_transaction, tenant_transaction};
use crate::id::{CredentialId, TenantId};
use crate::secret;
use crate::tenancy::authentication::{Credential, Operator};
use provatia_api::{Page, PageQuery, fingerprint};

/// The columns of an API credential, as [`ApiCredential`] reads them.
macro_rules! credential_columns {
    () => {
        "credential_id AS id, scopes, created_at, expires_at, revoked_at"
    };
}

/// An API credential of a tenant, without its secret, which is shown only
/// when it is issued.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct ApiCredential {
    /// The credential's identifier, which events name as their actor.
    #[sqlx(try_from = "Uuid")]
    pub id: CredentialId,
    /// What the credential allows.
    #[sqlx(try_from = "Vec<String>")]
    #[schema(value_type = Vec<Scope>)]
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

/// Issues `tenant`, whose data `database` holds, the API credential `id`
/// with `scopes`, which authenticates until it is revoked or, when
/// `expires_at` is given, until then, and returns it with its secret, which
/// cannot be retrieved again: only its digest is stored. Whether
/// `expires_at` has passed is told by the database's clock, which
/// verification reads too.
///
/// # Errors
///
/// Fails when `expires_at` has passed; when `scopes` start attempts, as a
/// credential of the tenant that still authenticates does, unless
/// `even_if_another_starts_attempts`; or when the database fails.
pub async fn issue(
    database: &Database,
    tenant: TenantId,
    id: CredentialId,
    scopes: &[Scope],
    expires_at: Option<OffsetDateTime>,
    even_if_another_starts_attempts: bool,
) -> Result<(ApiCredential, String), CredentialError> {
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
    let credential = sqlx::query_as(concat!(
        "INSERT INTO api_credentials (tenant_id, credential_id, secret_digest, scopes, expires_at)
         SELECT $1, $2, $3, $4, $5 WHERE $5::timestamptz IS NULL OR $5 > now() RETURNING ",
        credential_columns!()
    ))
    .bind(tenant.uuid())
    .bind(id.uuid())
    .bind(provatia_api::secret_digest(&secret))
    .bind(scopes.iter().map(|scope| scope.name()).collect::<Vec<_>>())
    .bind(expires_at)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(CredentialError::ExpiryPassed)?;
    transaction.commit().await?;
    Ok((credential, secret))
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

/// `tenant`'s API credential `id`, on `database`, the tenant's.
///
/// # Errors
///
/// Fails when the tenant has no such credential, or the database fails.
pub async fn load(
    database: &Database,
    tenant: TenantId,
    id: CredentialId,
) -> Result<ApiCredential, CredentialError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let credential = sqlx::query_as(concat!(
        "SELECT ",
        credential_columns!(),
        " FROM api_credentials WHERE credential_id = $1"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(CredentialError::UnknownCredential(id))?;
    transaction.commit().await?;
    Ok(credential)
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

#[utoipa::path(
    post,
    path = "/tenants/{tenant}/credentials",
    operation_id = "issue_credential",
    tag = "operator",
    summary = "Issue an API credential",
    description = "Issues the tenant an API credential with the scopes given, which authenticates until it is revoked \
                   or reaches its expiry time. A second one that starts attempts is refused unless the body says that \
                   two are wanted, since whoever holds it starts attempts in every delivery of the tenant, those of \
                   the other client included. Only this response holds its secret. The credential is committed before \
                   the idempotency key, so a request answered with `internal_error` or `temporarily_unavailable` may \
                   have issued a credential whose secret no response held, which the tenant's list of credentials shows.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request issue nothing; see the API conventions"),
    ),
    request_body(content = IssueCredential, content_type = "application/json"),
    responses(
        (
            status = 201,
            description = "The credential issued, with its secret; or the one the first request with the idempotency key issued, without it",
            body = IssuedCredential,
            headers(("Location" = String, description = "The path of the credential"))
        ),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another API credential of the tenant starts attempts already, which `detail` names: `another_starts_attempts`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Members of the body or the idempotency key are invalid, or the expiry time has passed: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn issue_credential(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    tenant: Result<Path<String>, PathRejection>,
    idempotency_key: IdempotencyKey,
    body: Result<Members, ApiError>,
) -> Result<Response, ApiError> {
    let tenant: TenantId = provatia_api::from_path(&tenant?.0)?;
    let request = IssueCredential::read(body)?;
    // The credential and the key are committed on two databases, so a client
    // that leaves between them does not keep its repeat from finding the
    // credential.
    let issued =
        uninterrupted(
            async move { issue_once(&directory, tenant, &idempotency_key, &request).await },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        [(
            header::LOCATION,
            format!("/v1/tenants/{tenant}/credentials/{}", issued.credential.id),
        )],
        Json(issued),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/tenants/{tenant}/credentials",
    operation_id = "list_credentials",
    tag = "operator",
    summary = "List a tenant's API credentials",
    description = "The tenant's API credentials, revoked and expired ones included, oldest first, a page at a time, \
                   without their secrets.",
    params(("tenant" = TenantId, Path, description = "The tenant"), PageQuery),
    responses(
        (status = 200, description = "A page of the tenant's API credentials", body = Page<ApiCredential>),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn list_credentials(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    tenant: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ApiCredential>>, ApiError> {
    let tenant: TenantId = provatia_api::from_path(&tenant?.0)?;
    let page = page?.0.validate()?;
    let database = tenant_database(&directory, tenant).await.map_err(problem)?;
    let credentials = list(&database, tenant, page.after(), page.rows_to_fetch())
        .await
        .map_err(problem)?;
    Ok(Json(page.page(credentials, |credential| {
        credential.id.uuid().as_u128()
    })))
}

#[utoipa::path(
    get,
    path = "/tenants/{tenant}/credentials/{credential}",
    operation_id = "get_credential",
    tag = "operator",
    summary = "Retrieve an API credential",
    description = "The API credential, with its scopes, expiry time, and revocation, without its secret.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        ("credential" = CredentialId, Path, description = "The API credential"),
    ),
    responses(
        (status = 200, description = "The API credential", body = ApiCredential),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant or credential, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn get_credential(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Json<ApiCredential>, ApiError> {
    let Path((tenant, credential)) = path?;
    let tenant: TenantId = provatia_api::from_path(&tenant)?;
    let credential: CredentialId = provatia_api::from_path(&credential)?;
    let database = tenant_database(&directory, tenant).await.map_err(problem)?;
    load(&database, tenant, credential)
        .await
        .map(Json)
        .map_err(problem)
}

#[utoipa::path(
    post,
    path = "/tenants/{tenant}/credentials/{credential}/revocation",
    operation_id = "revoke_credential",
    tag = "operator",
    summary = "Revoke an API credential",
    description = "Revokes the API credential, which authenticates no request from then on. A credential already \
                   revoked keeps the time of its first revocation.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        ("credential" = CredentialId, Path, description = "The API credential"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The API credential, revoked", body = ApiCredential),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant or credential, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The idempotency key is invalid: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn revoke_credential(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    path: Result<Path<(String, String)>, PathRejection>,
    idempotency_key: IdempotencyKey,
) -> Result<Json<ApiCredential>, ApiError> {
    let Path((tenant, credential)) = path?;
    let tenant: TenantId = provatia_api::from_path(&tenant)?;
    let credential: CredentialId = provatia_api::from_path(&credential)?;
    // Looked up before the key's transaction opens, so that the request
    // holds one connection of the directory's pool at a time.
    let database = tenant_database(&directory, tenant).await.map_err(problem)?;
    let mut keys = directory_transaction(directory.databases().directory()).await?;
    let fingerprint = fingerprint(
        "revoke credential",
        &[
            tenant.to_string().as_bytes(),
            credential.to_string().as_bytes(),
        ],
    );
    let revoked = match idempotency_key
        .claim_for_operator(&mut keys, &fingerprint, credential.uuid())
        .await?
    {
        Claim::New => revoke(&database, tenant, credential).await,
        Claim::Repeat(_) => load(&database, tenant, credential).await,
    }
    .map_err(problem)?;
    keys.commit().await?;
    Ok(Json(revoked))
}

/// An API credential that cannot be issued, listed, retrieved, or revoked.
/// Its transaction is rolled back, so the operator may try again.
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
    #[error("{}", another_starts_attempts(*.0, "--even-if-another-starts-attempts"))]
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

/// A request to issue an API credential.
#[derive(Debug, ToSchema)]
struct IssueCredential {
    /// What the credential allows: one or more scopes, each named once.
    #[schema(min_items = 1)]
    scopes: Vec<Scope>,
    /// When the credential stops authenticating, an RFC 3339 time that has
    /// not passed; it authenticates until revoked when omitted.
    #[schema(nullable = false)]
    expires_at: Option<OffsetDateTime>,
    /// Whether the credential is issued although another of the tenant starts
    /// attempts already, as to replace that one; `false` when omitted.
    #[schema(required = false, default = false)]
    even_if_another_starts_attempts: bool,
}

impl IssueCredential {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let scopes = members.required("scopes", member::enumerated_set);
        let expires_at = members.optional("expires_at", member::rfc3339_time);
        let even_if_another_starts_attempts =
            members.optional("even_if_another_starts_attempts", member::boolean);
        members.finish(scopes.map(|scopes| Self {
            scopes,
            expires_at,
            even_if_another_starts_attempts: even_if_another_starts_attempts.unwrap_or(false),
        }))
    }
}

/// An API credential as the request that issued it is answered.
#[derive(Serialize, ToSchema)]
struct IssuedCredential {
    #[serde(flatten)]
    credential: ApiCredential,
    /// The secret a client authenticates with, present only in the response
    /// of the request that issued the credential: a repeat of the request
    /// with its idempotency key is answered without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    secret: Option<String>,
}

/// Issues `tenant` the API credential `request` asks for, unless the request
/// repeats one with its idempotency key, whose credential is returned without
/// its secret.
async fn issue_once(
    directory: &Directory,
    tenant: TenantId,
    idempotency_key: &IdempotencyKey,
    request: &IssueCredential,
) -> Result<IssuedCredential, ApiError> {
    // Looked up before the key's transaction opens, so that the request
    // holds one connection of the directory's pool at a time.
    let database = tenant_database(directory, tenant).await.map_err(problem)?;
    let mut keys = directory_transaction(directory.databases().directory()).await?;
    let fingerprint = fingerprint(
        "issue credential",
        &[
            tenant.to_string().as_bytes(),
            json!(request.scopes).to_string().as_bytes(),
            request
                .expires_at
                .map_or_else(String::new, |time| time.unix_timestamp_nanos().to_string())
                .as_bytes(),
            json!(request.even_if_another_starts_attempts)
                .to_string()
                .as_bytes(),
        ],
    );
    let id = CredentialId::generate();
    let issued = match idempotency_key
        .claim_for_operator(&mut keys, &fingerprint, id.uuid())
        .await?
    {
        Claim::New => {
            let (credential, secret) = issue(
                &database,
                tenant,
                id,
                &request.scopes,
                request.expires_at,
                request.even_if_another_starts_attempts,
            )
            .await
            .map_err(problem)?;
            IssuedCredential {
                credential,
                secret: Some(secret),
            }
        }
        Claim::Repeat(earlier) => IssuedCredential {
            credential: load(&database, tenant, CredentialId::from(earlier))
                .await
                .map_err(problem)?,
            secret: None,
        },
    };
    keys.commit().await?;
    Ok(issued)
}

/// Why a second credential that starts attempts is refused beside
/// `credential`, where `both` says in a request that two are wanted.
fn another_starts_attempts(credential: CredentialId, both: &str) -> String {
    format!(
        "the credential {credential} of this tenant starts attempts already. Whoever holds a second \
         one starts attempts in every delivery of the tenant, those of the other client included. \
         Create a tenant for the new client. To replace the old credential, add {both}."
    )
}

/// The problem a failure of the operator endpoints is answered with.
fn problem(error: CredentialError) -> ApiError {
    match error {
        CredentialError::UnknownTenant(tenant) => tenants::not_found(tenant),
        CredentialError::UnknownCredential(credential) => {
            ApiError::not_found(format!("the tenant has no API credential {credential}"))
        }
        CredentialError::ExpiryPassed => {
            ApiError::invalid_request(vec![Invalid::field("/expires_at", "has passed")])
        }
        CredentialError::AnotherStartsAttempts(credential) => ApiError::new(
            Code::AnotherStartsAttempts,
            another_starts_attempts(credential, r#""even_if_another_starts_attempts": true"#),
        ),
        CredentialError::Lookup(error) => error.into(),
        CredentialError::Database(error) => error.into(),
    }
}
