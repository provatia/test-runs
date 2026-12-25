//! Authentication of requests: management requests by API credential, with
//! scope checks, a candidate's requests by candidate session token, checked
//! for Safe Exam Browser where the delivery asks for it, and the operator's
//! by the operator credential.

use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Uri};
use provatia_service::telemetry::RequestContext;
use time::OffsetDateTime;
use uuid::Uuid;

use provatia_api::{BearerError, safe_exam_browser};

use super::problem::{ApiError, Code};
use crate::attempts::interventions;
use crate::attempts::trail::SuspensionReason;
use crate::database::{Database, Opening, Transaction, tenant_snapshot, tenant_transaction};
use crate::deliveries::SafeExamBrowser;
use crate::events::EventActor;
use crate::id::{AttemptId, CredentialId, TenantId};
use crate::instance::Instance;
use crate::secret;
use crate::tenancy::credentials::Scopes;
use crate::tenancy::scope::Scope;

/// The name of the security scheme of API credentials.
pub(crate) const API_CREDENTIAL_SCHEME: &str = "api_credential";
/// The name of the security scheme of candidate session tokens.
pub(crate) const CANDIDATE_SESSION_TOKEN_SCHEME: &str = "candidate_session_token";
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
    /// The credential as the actor of an event.
    #[must_use]
    pub(crate) fn actor(&self) -> EventActor {
        EventActor::Credential {
            credential: self.id,
        }
    }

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
    Instance: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let (tenant, database, VerifiedCredential { id, scopes, expires_at }) = Box::pin(authenticate(
            parts,
            &Instance::from_ref(state),
            Secret {
                realm: API_CREDENTIAL_SCHEME,
                refusal: "the request needs an Authorization header of the form Bearer <API credential>, with a credential that is valid",
                tenant_of: secret::credential_tenant,
            },
            verify_credential,
        ))
        .await?;
        if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
            context.set_actor(id);
        }
        Ok(Self {
            id,
            tenant,
            database,
            scopes,
            expires_at,
        })
    }
}

/// A request that carries a candidate session token, not yet verified: its
/// tenant and the database that holds the tenant's data. The token is
/// verified by [`Candidate::verify`], in the transaction of the request's
/// work, which is opened once the request has been read, so that no
/// transaction waits for a client's body.
#[derive(Debug)]
pub(crate) struct Candidate {
    /// The tenant the token begins with.
    pub(crate) tenant: TenantId,
    /// The database that holds the tenant's data.
    pub(crate) database: Database,
    /// The digest of the token, as it is stored.
    digest: Vec<u8>,
    /// The headers and the address of a request that carries those of Safe
    /// Exam Browser, against which they are checked once the delivery's
    /// keys are read; a request that carries none passes no check.
    safe_exam_browser: Option<(HeaderMap, Uri)>,
    /// The request's observation, which the verified token's tenant and
    /// attempt are recorded in.
    context: Option<Arc<RequestContext>>,
}

/// A candidate session token verified in the transaction that opened for
/// the request's work.
pub(crate) struct Verified<'a> {
    /// The transaction the token was verified in, in which the request's
    /// work goes on.
    pub(crate) opening: Opening<'a>,
    /// The attempt the token is for.
    pub(crate) attempt: AttemptId,
}

impl Verified<'_> {
    /// The attempt whose identifier the path spells as `written`, if it is
    /// the one the candidate session token is for; any other attempt is
    /// answered as not found.
    ///
    /// # Errors
    ///
    /// Returns the 404 problem.
    pub(crate) fn attempt(&self, written: &str) -> Result<AttemptId, ApiError> {
        let attempt: AttemptId = provatia_api::from_path(written)?;
        if attempt == self.attempt {
            Ok(attempt)
        } else {
            Err(ApiError::not_found(format!(
                "no attempt {attempt} is open to this candidate session token"
            )))
        }
    }
}

impl Candidate {
    /// Opens the transaction of the request's work and verifies the
    /// candidate session token in it: the token exists and has not expired,
    /// its tenant is active, and, while its attempt is open in a delivery
    /// taken in Safe Exam Browser, the request carries the hashes of the
    /// delivery's keys.
    ///
    /// # Errors
    ///
    /// Refuses a token that is not found as unauthenticated, and one of a
    /// suspended tenant as forbidden. A request without the hashes of Safe
    /// Exam Browser suspends the attempt, in a transaction of its own, and
    /// is refused.
    pub(crate) async fn verify(&self, instance: &Instance) -> Result<Verified<'_>, ApiError> {
        let transaction = tenant_transaction(&self.database, self.tenant).await?;
        self.verify_in(transaction, instance).await
    }

    /// As [`Candidate::verify`], in a transaction that [`tenant_snapshot`]
    /// opens, for a request that reads in several statements what must agree.
    ///
    /// # Errors
    ///
    /// As [`Candidate::verify`].
    pub(crate) async fn verify_in_snapshot(
        &self,
        instance: &Instance,
    ) -> Result<Verified<'_>, ApiError> {
        let transaction = tenant_snapshot(&self.database, self.tenant).await?;
        self.verify_in(transaction, instance).await
    }

    async fn verify_in(
        &self,
        mut transaction: Transaction,
        instance: &Instance,
    ) -> Result<Verified<'_>, ApiError> {
        let issued = verify_candidate_session_token(&mut transaction, &self.digest).await?;
        let Some((attempt, keys)) = issued else {
            return Err(
                ApiError::new(Code::Unauthenticated, CANDIDATE_REFUSAL).with_challenge(
                    CANDIDATE_SESSION_TOKEN_SCHEME,
                    Some(BearerError::InvalidToken),
                ),
            );
        };
        if let Some(context) = &self.context {
            context.set_tenant(self.tenant);
            context.set_attempt(attempt);
        }
        instance.require_active(self.tenant, Some(CANDIDATE_SESSION_TOKEN_SCHEME))?;
        if let Some(keys) = keys {
            let verified = self
                .safe_exam_browser
                .as_ref()
                .is_some_and(|(headers, uri)| {
                    safe_exam_browser::verified(
                        headers,
                        uri,
                        &keys.config_key,
                        &keys.browser_exam_keys,
                    )
                });
            if !verified {
                drop(transaction);
                Box::pin(interventions::suspend_for(
                    (&self.database, instance),
                    (self.tenant, attempt),
                    SuspensionReason::SafeExamBrowserRequired,
                ))
                .await?;
                return Err(ApiError::new(
                    Code::SafeExamBrowserRequired,
                    "the attempt is taken in Safe Exam Browser, and the request carries not the hashes of the delivery's keys, so the attempt is suspended until a client resumes it",
                ));
            }
        }
        Ok(Verified {
            opening: Opening::Opened(transaction, &self.database),
            attempt,
        })
    }
}

/// Why a candidate's request without a valid candidate session token is
/// refused.
const CANDIDATE_REFUSAL: &str = "the request needs an Authorization header of the form Bearer <candidate session token>, with a token that has not expired";

impl<S> FromRequestParts<S> for Candidate
where
    Instance: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let instance = Instance::from_ref(state);
        let unauthenticated = || refuse(parts, CANDIDATE_SESSION_TOKEN_SCHEME, CANDIDATE_REFUSAL);
        let (token, tenant) = provatia_api::bearer_token(&parts.headers)
            .and_then(|token| Some((token, secret::candidate_session_token_tenant(token)?)))
            .ok_or_else(unauthenticated)?;
        let database = instance
            .tenant_database(tenant)
            .await?
            .ok_or_else(unauthenticated)?;
        let carries_safe_exam_browser =
            [safe_exam_browser::CONFIG_KEY_HASH, safe_exam_browser::PAGE]
                .iter()
                .any(|header| parts.headers.contains_key(*header));
        // The router of `/v1` sees the path without its prefix.
        let uri = parts
            .extensions
            .get::<OriginalUri>()
            .map_or(&parts.uri, |original| &original.0);
        Ok(Self {
            tenant,
            database,
            digest: provatia_api::secret_digest(token),
            safe_exam_browser: carries_safe_exam_browser
                .then(|| (parts.headers.clone(), uri.clone())),
            context: parts.extensions.get::<Arc<RequestContext>>().cloned(),
        })
    }
}

/// A request authenticated by the operator credential the kernel is
/// configured with.
#[derive(Debug)]
pub(crate) struct Operator;

impl<S> FromRequestParts<S> for Operator
where
    Instance: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        let instance = Instance::from_ref(state);
        let authenticated = instance
            .operator_credential
            .as_deref()
            .zip(provatia_api::bearer_token(&parts.headers))
            .is_some_and(|(credential, secret)| credential.authenticates(secret));
        std::future::ready(if authenticated {
            Ok(Self)
        } else {
            Err(refuse(
                parts,
                OPERATOR_CREDENTIAL_SCHEME,
                "the request needs an Authorization header of the form Bearer <operator credential>, with the credential the kernel is configured with",
            ))
        })
    }
}

/// The tenant, its database, and what `verify` finds for the request's
/// bearer token, a secret of the kind `secret` describes, checked on the
/// database of the tenant the secret begins with. The tenant of a verified
/// secret is recorded in the request's observation. Its future is large, and
/// is boxed so that a request that then waits does not keep its room.
///
/// # Errors
///
/// Refuses a request without such a secret, and one whose secret `verify`
/// does not find. Once its secret is verified, refuses a request of a
/// suspended tenant, and every request while the instance cannot tell
/// whether the tenant is suspended.
async fn authenticate<T>(
    parts: &Parts,
    instance: &Instance,
    secret: Secret,
    verify: impl AsyncFnOnce(&mut Transaction, &str) -> Result<Option<T>, sqlx::Error>,
) -> Result<(TenantId, Database, T), ApiError> {
    let unauthenticated = || refuse(parts, secret.realm, secret.refusal);
    let (token, tenant) = provatia_api::bearer_token(&parts.headers)
        .and_then(|token| Some((token, (secret.tenant_of)(token)?)))
        .ok_or_else(unauthenticated)?;
    let database = instance
        .tenant_database(tenant)
        .await?
        .ok_or_else(unauthenticated)?;
    let mut transaction = tenant_transaction(&database, tenant).await?;
    let verified = verify(&mut transaction, token).await?;
    transaction.commit().await?;
    let verified = verified.ok_or_else(unauthenticated)?;
    record_tenant(parts, tenant);
    instance.require_active(tenant, Some(secret.realm))?;
    Ok((tenant, database, verified))
}

/// A kind of secret that begins with its tenant's identifier.
struct Secret {
    /// The security scheme of the secret, the realm of its challenge.
    realm: &'static str,
    /// Why a request without a valid secret of the kind is refused.
    refusal: &'static str,
    /// The tenant a secret of the kind begins with, if the text is one.
    tenant_of: fn(&str) -> Option<TenantId>,
}

/// An API credential that authenticates a request.
struct VerifiedCredential {
    id: CredentialId,
    scopes: Vec<Scope>,
    expires_at: Option<OffsetDateTime>,
}

/// The API credential with the secret `secret`, if it exists, is not
/// revoked, and has not expired.
async fn verify_credential(
    transaction: &mut Transaction,
    secret: &str,
) -> Result<Option<VerifiedCredential>, sqlx::Error> {
    let credential: Option<(Uuid, Vec<String>, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT credential_id, scopes, expires_at FROM api_credentials
         WHERE secret_digest = $1 AND revoked_at IS NULL
           AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(provatia_api::secret_digest(secret))
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(
        credential.map(|(id, scopes, expires_at)| VerifiedCredential {
            id: CredentialId::from(id),
            scopes: Scopes::from(scopes).0,
            expires_at,
        }),
    )
}

/// The attempt of the candidate session token whose digest is `digest`, if it
/// exists and has not expired, with the keys of Safe Exam
/// Browser its requests are checked against while the attempt is open.
async fn verify_candidate_session_token(
    transaction: &mut Transaction,
    digest: &[u8],
) -> Result<Option<(AttemptId, Option<SafeExamBrowser>)>, sqlx::Error> {
    // The limit, of one row of a key, keeps PostgreSQL from joining the
    // attempts in the order of their key, which read pages in proportion to
    // the attempts the tenant holds: the attempt is found by its key.
    let issued: Option<IssuedToken> = sqlx::query_as(
        "SELECT t.attempt_id, keys.config_key, keys.browser_exam_keys
         FROM candidate_session_tokens t
         CROSS JOIN LATERAL (
             SELECT d.safe_exam_browser_config_key AS config_key,
                    d.safe_exam_browser_browser_exam_keys AS browser_exam_keys
             FROM attempts a
             LEFT JOIN deliveries d ON d.tenant_id = a.tenant_id AND d.delivery_id = a.delivery_id
                                    AND a.state <> 'completed'
             WHERE a.tenant_id = t.tenant_id AND a.attempt_id = t.attempt_id
             LIMIT 1
         ) keys
         WHERE t.token_digest = $1 AND t.expires_at > now()",
    )
    .bind(digest)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(issued.map(|(attempt, config_key, browser_exam_keys)| {
        let keys = config_key
            .zip(browser_exam_keys)
            .map(|(config_key, browser_exam_keys)| SafeExamBrowser {
                config_key,
                browser_exam_keys,
            });
        (AttemptId::from(attempt), keys)
    }))
}

/// A candidate session token as [`verify_candidate_session_token`] reads it:
/// its attempt, and the Config Key and Browser Exam Keys of Safe
/// Exam Browser of the attempt's delivery while the attempt is open.
type IssuedToken = (Uuid, Option<String>, Option<Vec<String>>);

/// The refusal of a request that carries no valid secret of the kind the
/// security scheme `realm` names, challenging it for one.
fn refuse(parts: &Parts, realm: &'static str, detail: &str) -> ApiError {
    ApiError::new(Code::Unauthenticated, detail).with_challenge(
        realm,
        provatia_api::bearer_token(&parts.headers).map(|_| BearerError::InvalidToken),
    )
}

/// Names `tenant` in the request's observation.
fn record_tenant(parts: &Parts, tenant: TenantId) {
    if let Some(context) = parts.extensions.get::<Arc<RequestContext>>() {
        context.set_tenant(tenant);
    }
}
