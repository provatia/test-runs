//! Authentication of management requests by API credential, each of whose
//! operations checks a scope, and of the operator's by the operator
//! credential.

use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, RawPathParams};
use axum::http::request::Parts;
use provatia_api::BearerError;
use provatia_service::telemetry::RequestContext;
use time::OffsetDateTime;
use uuid::Uuid;

use super::Directory;
use super::credentials::Scopes;
use super::scope::Scope;
use super::tenants::TenantState;
use crate::api::problem::{ApiError, Code};
use crate::configuration::OperatorCredential;
use crate::database::{Database, tenant_transaction};
use crate::id::{CredentialId, TenantId};
use crate::secret;

/// The name of the security scheme of API credentials.
pub(crate) const API_CREDENTIAL_SCHEME: &str = "api_credential";
/// The name of the security scheme of the operator credential.
pub(crate) const OPERATOR_CREDENTIAL_SCHEME: &str = "operator_credential";

/// A request authenticated by an API credential: its tenant, the database
/// that holds the tenant's data, and the credential's scopes and expiry.
#[derive(Debug)]
pub(crate) struct Credential {
    /// The credential's identifier.
    pub(crate) id: CredentialId,
    /// The tenant the credential belongs to.
    pub(crate) tenant: TenantId,
    /// The database that holds the tenant's data.
    pub(crate) database: Database,
    /// What the credential allows.
    pub(crate) scopes: Vec<Scope>,
    /// When the credential stops authenticating, if it was issued with an
    /// expiry time.
    pub(crate) expires_at: Option<OffsetDateTime>,
}

impl Credential {
    /// Refuses the request unless the credential has `scope`.
    ///
    /// # Errors
    ///
    /// Returns a 403 problem naming the scope, in its detail and in its
    /// challenge.
    pub(crate) fn require(&self, scope: Scope) -> Result<(), ApiError> {
        if self.scopes.contains(&scope) {
            Ok(())
        } else {
            Err(ApiError::new(
                Code::MissingScope,
                format!(
                    "this operation needs the scope {scope}, which the credential does not have"
                ),
            )
            .with_challenge(
                API_CREDENTIAL_SCHEME,
                Some(BearerError::InsufficientScope(scope.name())),
            ))
        }
    }
}

impl<S> FromRequestParts<S> for Credential
where
    Arc<Directory>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        // Boxed, so that a request that then waits does not keep the room of
        // a large future.
        let credential = Box::pin(authenticate(parts, &Arc::from_ref(state))).await?;
        if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
            context.set_actor(credential.id);
        }
        Ok(credential)
    }
}

/// A request authenticated by the operator credential the kernel is
/// configured with. Its observation names the tenant its path does.
#[derive(Debug)]
pub(crate) struct Operator;

impl<S> FromRequestParts<S> for Operator
where
    Option<Arc<OperatorCredential>>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let configured = Option::<Arc<OperatorCredential>>::from_ref(state);
        if !configured
            .as_deref()
            .zip(provatia_api::bearer_token(&parts.headers))
            .is_some_and(|(credential, secret)| credential.authenticates(secret))
        {
            return Err(ApiError::unauthenticated(
                &parts.headers,
                OPERATOR_CREDENTIAL_SCHEME,
                "the request needs an Authorization header of the form Bearer <operator credential>, with the credential the kernel is configured with",
            ));
        }
        let path = RawPathParams::from_request_parts(parts, state).await;
        if let Some(context) = parts.extensions.get::<Arc<RequestContext>>()
            && let Ok(path) = path
            && let Some((_, tenant)) = path.iter().find(|(name, _)| *name == "tenant")
            && let Ok(tenant) = tenant.parse::<TenantId>()
        {
            context.set_tenant(tenant);
        }
        Ok(Self)
    }
}

/// The API credential whose secret the request carries, looked for in the
/// database of the tenant that the secret begins with, if it exists, is not
/// revoked, and has not expired. The request's observation then names the
/// tenant.
///
/// # Errors
///
/// Refuses a request without such a secret as unauthenticated, and one with
/// it while the tenant is suspended.
async fn authenticate(parts: &Parts, directory: &Directory) -> Result<Credential, ApiError> {
    let unauthenticated = || {
        ApiError::unauthenticated(
            &parts.headers,
            API_CREDENTIAL_SCHEME,
            "the request needs an Authorization header of the form Bearer <API credential>, with a credential that is valid",
        )
    };
    let (secret, tenant) = provatia_api::bearer_token(&parts.headers)
        .and_then(|secret| Some((secret, secret::credential_tenant(secret)?)))
        .ok_or_else(unauthenticated)?;
    let database = directory
        .database(tenant)
        .await?
        .ok_or_else(unauthenticated)?;
    let mut transaction = tenant_transaction(&database, tenant).await?;
    let credential: Option<(Uuid, Vec<String>, Option<OffsetDateTime>, TenantState)> = sqlx::query_as(
        "SELECT credential_id, scopes, expires_at, (SELECT state FROM tenants) FROM api_credentials
         WHERE secret_digest = $1 AND revoked_at IS NULL
           AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(provatia_api::secret_digest(secret))
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let (id, scopes, expires_at, state) = credential.ok_or_else(unauthenticated)?;
    if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
        context.set_tenant(tenant);
    }
    state.require_active(Some(API_CREDENTIAL_SCHEME))?;
    Ok(Credential {
        id: CredentialId::from(id),
        tenant,
        database,
        scopes: Scopes::from(scopes).0,
        expires_at,
    })
}
