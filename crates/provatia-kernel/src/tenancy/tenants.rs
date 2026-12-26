//! Tenants: each placed on one configured database, and created, listed,
//! retrieved, suspended, and reinstated through the operator endpoints,
//! whose entries the tenant directory on `main` holds.

use std::str::FromStr;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use provatia_service::log;
use provatia_service::transactions::uninterrupted;
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{Directory, TenantLookupError};
use provatia_api::member;

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiError, Code, OperatorCredentialProblems, Problem};
use crate::configuration::DatabaseName;
use crate::database::{Database, Transaction, directory_transaction, tenant_transaction};
use crate::id::TenantId;
use crate::secret;
use crate::tenancy::authentication::Operator;
use provatia_api::{Page, PageQuery, fingerprint};

/// The columns of a tenant's directory entry, as [`Tenant`] reads them.
macro_rules! tenant_columns {
    () => {
        "tenant_id AS id, name, database_name AS database, state, created_at"
    };
}

/// A tenant, as the tenant directory records it.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Tenant {
    /// The tenant's identifier, which begins its API credentials and
    /// candidate session tokens.
    #[sqlx(try_from = "Uuid")]
    pub id: TenantId,
    /// Its name, as the operator gave it.
    #[schema(value_type = String)]
    name: TenantName,
    /// The configured database that holds its data.
    #[schema(value_type = String)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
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
/// # Errors
///
/// Fails when no configured database has that name, or a database fails.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes for the
/// tenant's asset key.
pub async fn create(
    directory: &Directory,
    name: &TenantName,
    database_name: &DatabaseName,
) -> Result<TenantId, TenantProvisionError> {
    let database = directory
        .databases()
        .named(database_name)
        .ok_or_else(|| TenantProvisionError::UnknownDatabase(database_name.clone()))?;
    let entry = directory_transaction(directory.databases().directory()).await?;
    let tenant = insert(entry, TenantId::generate(), name, (database_name, database)).await?;
    Ok(tenant.id)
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
    let tenant = load(&mut transaction, id)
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
/// Fails when the directory has no such tenant, the tenant is being deleted,
/// or a database fails, and may then have changed one database alone, which
/// the same change repeated completes.
pub async fn set_state(
    directory: &Directory,
    id: TenantId,
    state: TenantState,
) -> Result<Tenant, TenantError> {
    let entry = directory_transaction(directory.databases().directory()).await?;
    update_state(directory, entry, id, Some(state)).await
}

#[utoipa::path(
    post,
    path = "/tenants",
    operation_id = "create_tenant",
    tag = "operator",
    summary = "Create a tenant",
    description = "Creates a tenant whose data the database named in the request holds, and records it in the tenant directory.",
    params(
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request create nothing; see the API conventions"),
    ),
    request_body(content = CreateTenant, content_type = "application/json"),
    responses(
        (
            status = 201,
            description = "The tenant created, or created by the first request with the idempotency key",
            body = Tenant,
            headers(("Location" = String, description = "The path of the tenant"))
        ),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Members of the body or the idempotency key are invalid, or the database is not configured: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn create_tenant(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    idempotency_key: IdempotencyKey,
    body: Result<Members, ApiError>,
) -> Result<Response, ApiError> {
    let (request, database) = CreateTenant::read(body, &directory)?;
    // Two databases commit, so a client that leaves between them ends neither
    // the placement nor what a failed one is followed by.
    let tenant =
        uninterrupted(
            async move { provision(&directory, &idempotency_key, &request, &database).await },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/v1/tenants/{}", tenant.id))],
        Json(tenant),
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/tenants",
    operation_id = "list_tenants",
    tag = "operator",
    summary = "List tenants",
    description = "Every tenant of the installation, oldest first, a page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of the tenants", body = Page<Tenant>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The limit or cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn list_tenants(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Tenant>>, ApiError> {
    let page = page?.0.validate()?;
    let tenants = list(&directory, page.after(), page.rows_to_fetch()).await?;
    Ok(Json(
        page.page(tenants, |tenant| tenant.id.uuid().as_u128()),
    ))
}

#[utoipa::path(
    get,
    path = "/tenants/{tenant}",
    operation_id = "get_tenant",
    tag = "operator",
    summary = "Retrieve a tenant",
    description = "The tenant, with its name and the database that holds its data.",
    params(("tenant" = TenantId, Path, description = "The tenant")),
    responses(
        (status = 200, description = "The tenant", body = Tenant),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn get_tenant(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    tenant: Result<Path<String>, PathRejection>,
) -> Result<Json<Tenant>, ApiError> {
    let id: TenantId = provatia_api::from_path(&tenant?.0)?;
    get(&directory, id).await.map(Json).map_err(problem)
}

#[utoipa::path(
    post,
    path = "/tenants/{tenant}/suspension",
    operation_id = "suspend_tenant",
    tag = "operator",
    summary = "Suspend a tenant",
    description = "Suspends the tenant: from this answer on, every kernel instance refuses every request made with its \
                   API credentials, candidate session tokens, or asset URLs. Its data is kept.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The tenant, suspended", body = Tenant),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The tenant is being deleted: `tenant_deleting`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The idempotency key is invalid: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn suspend_tenant(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    tenant: Result<Path<String>, PathRejection>,
    idempotency_key: IdempotencyKey,
) -> Result<Json<Tenant>, ApiError> {
    let id: TenantId = provatia_api::from_path(&tenant?.0)?;
    change_state(directory, id, idempotency_key, TenantState::Suspended).await
}

#[utoipa::path(
    post,
    path = "/tenants/{tenant}/reinstatement",
    operation_id = "reinstate_tenant",
    tag = "operator",
    summary = "Reinstate a tenant",
    description = "Ends the tenant's suspension: its API credentials and candidate session tokens are accepted again.",
    params(
        ("tenant" = TenantId, Path, description = "The tenant"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    responses(
        (status = 200, description = "The tenant, active", body = Tenant),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such tenant, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The tenant is being deleted: `tenant_deleting`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The idempotency key is invalid: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        OperatorCredentialProblems,
    ),
    security(("operator_credential" = [])),
)]
pub(crate) async fn reinstate_tenant(
    _: Operator,
    State(directory): State<Arc<Directory>>,
    tenant: Result<Path<String>, PathRejection>,
    idempotency_key: IdempotencyKey,
) -> Result<Json<Tenant>, ApiError> {
    let id: TenantId = provatia_api::from_path(&tenant?.0)?;
    change_state(directory, id, idempotency_key, TenantState::Active).await
}

/// The tenant `id`'s directory entry, read in `transaction` on the tenant
/// directory.
pub(super) async fn load(
    transaction: &mut Transaction,
    id: TenantId,
) -> Result<Option<Tenant>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        tenant_columns!(),
        " FROM tenant_directory WHERE tenant_id = $1"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await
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

/// The problem of a tenant that the directory does not hold.
pub(super) fn not_found(id: TenantId) -> ApiError {
    ApiError::not_found(format!("no tenant {id}"))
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

/// A tenant that cannot be retrieved, suspended, or reinstated. The request
/// can be repeated.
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

/// The problem of `error`, of a request to the operator endpoints.
pub(super) fn problem(error: TenantError) -> ApiError {
    match error {
        TenantError::UnknownTenant(id) => not_found(id),
        TenantError::Deleting(id) => ApiError::new(
            Code::TenantDeleting,
            format!("the tenant {id} is being deleted"),
        ),
        TenantError::Lookup(error) => error.into(),
        TenantError::Database(error) => error.into(),
    }
}

/// A request to create a tenant.
#[derive(Debug, ToSchema)]
struct CreateTenant {
    /// The tenant's name, of 1 to 255 characters.
    #[schema(value_type = String, min_length = 1, max_length = 255)]
    name: TenantName,
    /// The configured database to hold the tenant's data, such as `main`.
    #[schema(value_type = String)]
    database: DatabaseName,
}

impl CreateTenant {
    /// The request, and the configured database it names.
    fn read(
        body: Result<Members, ApiError>,
        directory: &Directory,
    ) -> Result<(Self, Database), ApiError> {
        let mut members = body?;
        let name = members.required("name", |value| {
            value
                .as_str()
                .unwrap_or_default()
                .parse::<TenantName>()
                .map_err(|error| error.reason)
        });
        let database = members.required("database", |value| {
            value
                .as_str()
                .and_then(|name| name.parse::<DatabaseName>().ok())
                .and_then(|name| Some((directory.databases().named(&name)?.clone(), name)))
                .ok_or_else(|| {
                    format!(
                        "must be the name of a configured database: {}",
                        directory
                            .databases()
                            .names()
                            .map(DatabaseName::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
        });
        members.finish(name.zip(database).map(|(name, (database, database_name))| {
            (
                Self {
                    name,
                    database: database_name,
                },
                database,
            )
        }))
    }
}

/// Creates the tenant `request` asks for, whose data `database` holds, unless
/// the request repeats one with its idempotency key, and returns the tenant.
async fn provision(
    directory: &Directory,
    idempotency_key: &IdempotencyKey,
    request: &CreateTenant,
    database: &Database,
) -> Result<Tenant, ApiError> {
    let mut entry = directory_transaction(directory.databases().directory()).await?;
    let fingerprint = fingerprint(
        "create tenant",
        &[
            request.name.0.as_bytes(),
            request.database.as_str().as_bytes(),
        ],
    );
    let id = TenantId::generate();
    match idempotency_key
        .claim_for_operator(&mut entry, &fingerprint, id.uuid())
        .await?
    {
        Claim::New => Ok(insert(entry, id, &request.name, (&request.database, database)).await?),
        Claim::Repeat(earlier) => {
            let id = TenantId::from(earlier);
            let tenant = load(&mut entry, id).await?.ok_or_else(|| not_found(id))?;
            entry.commit().await?;
            Ok(tenant)
        }
    }
}

/// Sets the tenant `id`'s state to `state`, unless the request repeats one
/// with its idempotency key, and returns the tenant.
async fn change_state(
    directory: Arc<Directory>,
    id: TenantId,
    idempotency_key: IdempotencyKey,
    state: TenantState,
) -> Result<Json<Tenant>, ApiError> {
    let operation = match state {
        TenantState::Active => "reinstate tenant",
        TenantState::Suspended => "suspend tenant",
        TenantState::Deleting => unreachable!("no endpoint deletes a tenant"),
    };
    let fingerprint = fingerprint(operation, &[id.to_string().as_bytes()]);
    // Two databases commit, so a client that leaves between them does not
    // keep the second from its commit.
    uninterrupted(async move {
        let mut entry = directory_transaction(directory.databases().directory()).await?;
        let state = match idempotency_key
            .claim_for_operator(&mut entry, &fingerprint, id.uuid())
            .await?
        {
            Claim::New => Some(state),
            Claim::Repeat(_) => None,
        };
        update_state(&directory, entry, id, state)
            .await
            .map(Json)
            .map_err(problem)
    })
    .await
}

/// Sets the tenant `id`'s state to `state` in its directory entry, with
/// `entry`, a transaction on the tenant directory, and on the tenant's own
/// database, and returns the tenant. Without `state` the entry keeps the one
/// it has, and the tenant's database takes it, which a change that reached
/// the entry alone had left behind.
///
/// The two commit one after the other. The entry of a tenant is committed
/// first when it is reinstated and last otherwise, so that no failure between
/// them shows a tenant as suspended or deleting whose requests are accepted.
/// The entry's row stays locked meanwhile, so that of two changes at once the
/// second finds what the first left on both.
///
/// # Errors
///
/// Fails when the directory has no such tenant, `state` is another than that
/// of a tenant being deleted, or a database fails.
async fn update_state(
    directory: &Directory,
    mut entry: Transaction,
    id: TenantId,
    state: Option<TenantState>,
) -> Result<Tenant, TenantError> {
    let tenant: Tenant = sqlx::query_as(concat!(
        "UPDATE tenant_directory SET state = coalesce($2, state) WHERE tenant_id = $1 RETURNING ",
        tenant_columns!()
    ))
    .bind(id.uuid())
    .bind(state)
    .fetch_optional(&mut *entry)
    .await?
    .ok_or(TenantError::UnknownTenant(id))?;
    let mut data = tenant_transaction(directory.configured(&tenant.database)?, id).await?;
    let updated = sqlx::query("UPDATE tenants SET state = $1 WHERE state <> 'deleting'")
        .bind(tenant.state)
        .execute(&mut *data)
        .await?;
    // The row of a tenant being deleted goes before its directory entry.
    if updated.rows_affected() == 0 && tenant.state != TenantState::Deleting {
        return Err(TenantError::Deleting(id));
    }
    let commits = match tenant.state {
        TenantState::Active => [entry, data],
        TenantState::Suspended | TenantState::Deleting => [data, entry],
    };
    for transaction in commits {
        transaction.commit().await?;
    }
    Ok(tenant)
}

/// Creates the tenant `id`, named `name`, on `database`, configured as
/// `database_name`, and places it there with `entry`, a transaction on the
/// tenant directory. Its row on `database`, with its keys, is committed
/// first, so that a tenant is never placed without its row. A placement that
/// fails deletes the row ([`delete_unplaced`]), but for one whose commit
/// fails: only the answer to it may be lost, and the tenant placed. That, and
/// a process that stops between the two commits, may leave a row no request
/// reaches, holding only the tenant's keys.
async fn insert(
    mut entry: Transaction,
    id: TenantId,
    name: &TenantName,
    (database_name, database): (&DatabaseName, &Database),
) -> Result<Tenant, sqlx::Error> {
    let mut data = tenant_transaction(database, id).await?;
    let asset_key: [u8; 32] = secret::random_bytes();
    let event_key: [u8; 32] = secret::random_bytes();
    sqlx::query("INSERT INTO tenants (tenant_id, asset_key, event_key) VALUES ($1, $2, $3)")
        .bind(id.uuid())
        .bind(asset_key.as_slice())
        .bind(event_key.as_slice())
        .execute(&mut *data)
        .await?;
    data.commit().await?;
    let placed = sqlx::query_as(concat!(
        "INSERT INTO tenant_directory (tenant_id, name, database_name) VALUES ($1, $2, $3) RETURNING ",
        tenant_columns!()
    ))
    .bind(id.uuid())
    .bind(name)
    .bind(database_name)
    .fetch_one(&mut *entry)
    .await;
    match placed {
        Ok(tenant) => {
            entry.commit().await?;
            Ok(tenant)
        }
        Err(error) => {
            delete_unplaced(database, id).await;
            Err(error)
        }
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
