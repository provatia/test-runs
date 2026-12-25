//! Platform credentials: the secrets an administrator issues to a client of
//! the organisation, which it sends to the staff endpoints as bearer
//! tokens, each with a name, its scopes, and an optional expiry. A secret
//! is `ppk_`, the organisation's identifier, `_`, and 32 random bytes, so
//! that a leaked one names its kind and a request names its organisation
//! before any row is read; the database keeps only its digest. A revoked
//! credential keeps its row, so that every record naming it still does.
//! The module owns the table `platform_credentials`.

use std::str::FromStr;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{
    InvalidField, Members, Page, PageQuery, PageRequest, RequestError, fingerprint, member,
    new_secret, secret_digest, secret_owner,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized_administrator, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::PathId;
use crate::api::problem::{
    AdministratorChangeProblems, AdministratorProblems, ApiError, ConfirmedChangeProblems,
    JsonProblems, Problem, ServiceProblems,
};
use crate::api::{Created, created};
use crate::database::{Database, organization_transaction};
use crate::id::{OrganizationId, PlatformCredentialId, resource};
use crate::records::AuditRecord;
use crate::text::{TextError, bounded};

/// The prefix of a platform credential's secret.
const SECRET_PREFIX: &str = "ppk_";

/// The characters a platform credential's name has at most.
const MAX_NAME_CHARACTERS: usize = 200;

/// The name of a platform credential: 1 to 200 characters, none a control
/// character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialName(String);

impl CredentialName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for CredentialName {
    type Err = TextError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        bounded(name, MAX_NAME_CHARACTERS).map(Self)
    }
}

/// A platform credential, as an administrator reads it: never its secret.
#[derive(Debug, Serialize, ToSchema)]
pub struct PlatformCredential {
    /// Its identifier.
    pub id: PlatformCredentialId,
    /// Its name.
    pub name: String,
    /// Its scopes, one or more.
    pub scopes: Vec<Scope>,
    /// When it expires, or `null` when it does not.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub expires_at: Option<OffsetDateTime>,
    /// When an administrator revoked it, or `null` while it is not revoked.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub revoked_at: Option<OffsetDateTime>,
    /// When it was issued.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// The columns of a platform credential, as [`PlatformCredential::read`]
/// reads them.
type Row = (
    Uuid,
    String,
    Vec<String>,
    Option<OffsetDateTime>,
    Option<OffsetDateTime>,
    OffsetDateTime,
);

/// The columns [`Row`] holds, in its order.
macro_rules! credential_columns {
    () => {
        "platform_credential_id, name, scopes, expires_at, revoked_at, created_at"
    };
}

impl PlatformCredential {
    /// The platform credential `row` holds.
    fn read(
        (id, name, scopes, expires_at, revoked_at, created_at): Row,
    ) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: PlatformCredentialId::from(id),
            name,
            scopes: scopes
                .iter()
                .map(|scope| {
                    scope.parse().map_err(|_| {
                        sqlx::Error::Decode(
                            format!("the scope {scope} is none of this release's").into(),
                        )
                    })
                })
                .collect::<Result<_, _>>()?,
            expires_at,
            revoked_at,
            created_at,
        })
    }
}

/// A platform credential to issue.
#[derive(Debug)]
pub struct NewCredential<'a> {
    /// Its name.
    pub name: &'a CredentialName,
    /// Its scopes, one or more.
    pub scopes: &'a [Scope],
    /// When it expires, if it does: a time to come.
    pub expires_at: Option<OffsetDateTime>,
}

/// The platform credential of `secret` and its organisation, while it is
/// neither revoked nor expired, or `None`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn authenticate(
    pool: &PgPool,
    secret: &str,
) -> Result<Option<(OrganizationId, PlatformCredentialId)>, sqlx::Error> {
    let Some(organization) = secret
        .strip_prefix(SECRET_PREFIX)
        .and_then(secret_owner::<resource::Organization>)
    else {
        return Ok(None);
    };
    let mut transaction = organization_transaction(pool, organization).await?;
    let credential: Option<Uuid> = sqlx::query_scalar(
        "SELECT platform_credential_id FROM platform_credentials
         WHERE secret_digest = $1 AND revoked_at IS NULL
           AND coalesce(expires_at > now(), true)",
    )
    .bind(secret_digest(secret))
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(credential.map(|credential| (organization, PlatformCredentialId::from(credential))))
}

/// Issues `credential` in the organisation `organization`, which
/// `transaction` acts for, and returns it with its secret.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    credential: &NewCredential<'_>,
) -> Result<(PlatformCredential, String), sqlx::Error> {
    let secret = format!("{SECRET_PREFIX}{}", new_secret(organization));
    let scopes: Vec<&str> = credential.scopes.iter().map(|scope| scope.name()).collect();
    let row: Row = sqlx::query_as(concat!(
        "INSERT INTO platform_credentials
           (organization_id, platform_credential_id, name, scopes, secret_digest, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING ",
        credential_columns!()
    ))
    .bind(organization.uuid())
    .bind(PlatformCredentialId::generate().uuid())
    .bind(credential.name.as_str())
    .bind(&scopes)
    .bind(secret_digest(&secret))
    .bind(credential.expires_at)
    .fetch_one(transaction)
    .await?;
    Ok((PlatformCredential::read(row)?, secret))
}

/// The platform credential `credential` of the organisation `transaction`
/// acts for, if it has one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    credential: PlatformCredentialId,
) -> Result<Option<PlatformCredential>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        credential_columns!(),
        " FROM platform_credentials WHERE platform_credential_id = $1"
    ))
    .bind(credential.uuid())
    .fetch_optional(transaction)
    .await?;
    row.map(PlatformCredential::read).transpose()
}

/// A page of the platform credentials of the organisation `transaction`
/// acts for, by identifier, so oldest first, as `page` asks.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    page: PageRequest,
) -> Result<Vec<PlatformCredential>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        credential_columns!(),
        " FROM platform_credentials
         WHERE platform_credential_id > $1
         ORDER BY platform_credential_id LIMIT $2"
    ))
    .bind(page.after().unwrap_or_default())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(PlatformCredential::read).collect()
}

/// The scopes of `credential`, of the organisation `transaction` acts
/// for.
///
/// # Errors
///
/// Returns the database's error, or that a scope stored is none of this
/// release's.
pub async fn load_scopes(
    transaction: &mut PgConnection,
    credential: PlatformCredentialId,
) -> Result<Vec<Scope>, sqlx::Error> {
    Ok(load(transaction, credential)
        .await?
        .map_or_else(Vec::new, |credential| credential.scopes))
}

/// Revokes `credential`, of the organisation `transaction` acts for, and
/// returns it with whether this revoked it, which it does not when it was
/// revoked already; `None` when the organisation has no such credential.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_revoked_at(
    transaction: &mut PgConnection,
    credential: PlatformCredentialId,
) -> Result<Option<(PlatformCredential, bool)>, sqlx::Error> {
    let revoked: Option<Row> = sqlx::query_as(concat!(
        "UPDATE platform_credentials SET revoked_at = now()
         WHERE platform_credential_id = $1 AND revoked_at IS NULL
         RETURNING ",
        credential_columns!()
    ))
    .bind(credential.uuid())
    .fetch_optional(&mut *transaction)
    .await?;
    match revoked {
        Some(row) => Ok(Some((PlatformCredential::read(row)?, true))),
        None => Ok(load(transaction, credential)
            .await?
            .map(|unchanged| (unchanged, false))),
    }
}

/// A platform credential just issued, with its secret.
#[derive(Serialize, ToSchema)]
pub(crate) struct IssuedCredential {
    /// The platform credential.
    platform_credential: PlatformCredential,
    /// The secret a client sends as `Authorization: Bearer <secret>`,
    /// `ppk_`, the organisation's identifier, `_`, and 64 hexadecimal
    /// digits, disclosed in this response alone: a repeat of the issue
    /// omits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    secret: Option<String>,
}

/// A request to issue a platform credential.
#[derive(Debug, ToSchema)]
pub(crate) struct IssueCredential {
    /// Its name, of 1 to 200 characters.
    #[schema(value_type = String, min_length = 1, max_length = 200)]
    name: CredentialName,
    /// Its scopes, one or more, each once.
    #[schema(value_type = std::collections::BTreeSet<Scope>, min_items = 1)]
    scopes: Vec<Scope>,
    /// When it expires, a time to come; it does not when omitted.
    #[schema(value_type = Option<String>, format = DateTime, required = false)]
    expires_at: Option<OffsetDateTime>,
}

impl IssueCredential {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let name = members.required("name", member::parsed);
        let scopes = members.required("scopes", member::enumerated_set);
        let expires_at = members.optional("expires_at", member::rfc3339_time);
        members.finish(name.zip(scopes).map(|(name, scopes)| Self {
            name,
            scopes,
            expires_at,
        }))
    }
}

#[utoipa::path(
    post,
    path = "/platform-credentials",
    operation_id = "issue_platform_credential",
    tag = "platform-credentials",
    summary = "Issue a platform credential",
    description = "Issues a platform credential of the organisation with its name, scopes, and optional expiry, \
                   and discloses its secret in this response alone.",
    params(IdempotencyKey),
    request_body(content = IssueCredential, content_type = "application/json"),
    responses(
        (status = 201, description = "The platform credential, with its secret", body = IssuedCredential, headers(("Location" = String, description = "The path of the platform credential"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ConfirmedChangeProblems,
        JsonProblems,
        (status = 422, description = "A member is missing or invalid, or unknown, or `expires_at` is not to come: `invalid_request`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn issue(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<IssuedCredential>, ApiError> {
    let once = key.of(members.fingerprint("issue platform credential", &[]));
    let request = IssueCredential::read(members)?;
    let organization = authenticated.organization();
    change_once(
        &database,
        organization,
        authenticated.actor(),
        Access::Administration,
        &once,
        async |transaction| {
            authenticated.require_confirmation(transaction).await?;
            if request
                .expires_at
                .is_some_and(|expires_at| expires_at <= OffsetDateTime::now_utc())
            {
                return Err(RequestError::Invalid(vec![InvalidField::new(
                    "/expires_at",
                    "must be a time to come",
                )])
                .into());
            }
            let (credential, secret) = insert(
                transaction,
                organization,
                &NewCredential {
                    name: &request.name,
                    scopes: &request.scopes,
                    expires_at: request.expires_at,
                },
            )
            .await?;
            let id = credential.id;
            Ok((
                id.to_string(),
                Changed::recorded(
                    (
                        StatusCode::CREATED,
                        Json(IssuedCredential {
                            platform_credential: credential,
                            secret: Some(secret),
                        }),
                    ),
                    AuditRecord::new("platform_credential.issue", &id),
                ),
            ))
        },
        async |transaction, credential| {
            let credential: PlatformCredentialId = recorded(&credential)?;
            let issued = load(transaction, credential).await?.ok_or_else(|| {
                ApiError::not_found(format!("no platform credential is {credential}"))
            })?;
            Ok((
                StatusCode::CREATED,
                Json(IssuedCredential {
                    platform_credential: issued,
                    secret: None,
                }),
            ))
        },
    )
    .await
    .map(|(_, Json(value))| {
        created(
            format!("/v1/platform-credentials/{}", value.platform_credential.id),
            value,
        )
    })
}

#[utoipa::path(
    get,
    path = "/platform-credentials",
    operation_id = "list_platform_credentials",
    tag = "platform-credentials",
    summary = "List platform credentials",
    description = "The organisation's platform credentials, revoked ones included, oldest first, a page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of platform credentials", body = Page<PlatformCredential>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn list_platform_credentials(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<PlatformCredential>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let mut transaction =
        authorized_administrator(&pool, organization, authenticated.actor()).await?;
    let rows = list(&mut transaction, page).await?;
    transaction.commit().await?;
    let page = page.page(rows, |credential| credential.id.uuid().as_u128());
    Ok(Json(page))
}

#[utoipa::path(
    get,
    path = "/platform-credentials/{credential}",
    operation_id = "get_platform_credential",
    tag = "platform-credentials",
    summary = "Retrieve a platform credential",
    params(("credential" = PlatformCredentialId, Path, description = "The platform credential")),
    responses(
        (status = 200, description = "The platform credential", body = PlatformCredential),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorProblems,
        (status = 404, description = "No platform credential of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn get(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(credential): PathId<PlatformCredentialId>,
) -> Result<Json<PlatformCredential>, ApiError> {
    let organization = authenticated.organization();
    let mut transaction =
        authorized_administrator(&pool, organization, authenticated.actor()).await?;
    let found = load(&mut transaction, credential).await?;
    transaction.commit().await?;
    found
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("no platform credential is {credential}")))
}

#[utoipa::path(
    post,
    path = "/platform-credentials/{credential}/revocation",
    operation_id = "revoke_platform_credential",
    tag = "platform-credentials",
    summary = "Revoke a platform credential",
    description = "Revokes a platform credential of the organisation, whose requests are refused from then on as \
                   unauthenticated, and returns it; revoking one revoked already changes nothing.",
    params(("credential" = PlatformCredentialId, Path, description = "The platform credential"), IdempotencyKey),
    responses(
        (status = 200, description = "The platform credential, revoked", body = PlatformCredential),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        AdministratorChangeProblems,
        (status = 404, description = "No platform credential of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn revoke(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(credential): PathId<PlatformCredentialId>,
) -> Result<Json<PlatformCredential>, ApiError> {
    let once = key.of(fingerprint(
        "revoke platform credential",
        &[credential.uuid().as_bytes()],
    ));
    let unknown = || ApiError::not_found(format!("no platform credential is {credential}"));
    change_once(
        &database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Administration,
        &once,
        async |transaction| {
            let (revoked, changed) = update_revoked_at(transaction, credential)
                .await?
                .ok_or_else(unknown)?;
            let answer = Json(revoked);
            Ok((
                credential.to_string(),
                Changed::recorded_if(
                    changed,
                    answer,
                    AuditRecord::new("platform_credential.revoke", &credential),
                ),
            ))
        },
        async |transaction, _| {
            let revoked = load(transaction, credential).await?.ok_or_else(unknown)?;
            Ok(Json(revoked))
        },
    )
    .await
}
