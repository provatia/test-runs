//! Authentication of a candidate's requests by candidate session token,
//! checked for Safe Exam Browser where the delivery asks for it.

use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, OriginalUri, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::Response;
use provatia_api::{BearerError, safe_exam_browser};
use provatia_service::telemetry::RequestContext;

use crate::api::problem::{ApiError, Code};
use crate::attempts::effects;
use crate::attempts::silences::{Heard, Sender};
use crate::attempts::trail::SuspensionReason;
use crate::content::cache::ContentCache;
use crate::database::{Database, Opening, Transaction, tenant_snapshot, tenant_transaction};
use crate::deliveries::SafeExamBrowser;
use crate::id::{AttemptId, TenantId};
use crate::secret;
use crate::tenancy::tenants::TenantState;

/// The name of the security scheme of candidate session tokens.
pub(crate) const CANDIDATE_SESSION_TOKEN_SCHEME: &str = "candidate_session_token";

/// A request that carries a candidate session token, not yet verified: the
/// token is verified by [`Candidate::verify`], in the transaction of the
/// request's work, which is opened once the request has been read, so that no
/// transaction waits for a client's body.
#[derive(Debug)]
pub(crate) struct Candidate {
    /// The tenant the token begins with.
    pub(crate) tenant: TenantId,
    /// The database, whose transactions the request begins as the tenant.
    pub(crate) database: Database,
    /// The digest of the token, as it is stored.
    digest: Vec<u8>,
    /// The headers and the address of a request that carries those of Safe
    /// Exam Browser, against which they are checked once the delivery's
    /// keys are read; a request that carries none passes no check.
    safe_exam_browser: Option<(HeaderMap, Uri)>,
    /// Where the request is noted once its token is verified.
    heard: Heard,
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
    /// The request of `parts`, refused where it carries no candidate session
    /// token.
    fn of(parts: &Parts, database: Database, heard: Heard) -> Result<Self, ApiError> {
        let unauthenticated = || {
            ApiError::unauthenticated(
                &parts.headers,
                CANDIDATE_SESSION_TOKEN_SCHEME,
                CANDIDATE_REFUSAL,
            )
        };
        let (token, tenant) = provatia_api::bearer_token(&parts.headers)
            .and_then(|token| Some((token, secret::candidate_session_token_tenant(token)?)))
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
            heard,
            context: parts.extensions.get::<Arc<RequestContext>>().cloned(),
        })
    }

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
    pub(crate) async fn verify(&self, cache: &Arc<ContentCache>) -> Result<Verified<'_>, ApiError> {
        let transaction = tenant_transaction(&self.database, self.tenant).await?;
        self.verify_in(transaction, cache).await
    }

    /// As [`Candidate::verify`], in a transaction that [`tenant_snapshot`]
    /// opens, for a request that reads in several statements what must agree.
    ///
    /// # Errors
    ///
    /// As [`Candidate::verify`].
    pub(crate) async fn verify_in_snapshot(
        &self,
        cache: &Arc<ContentCache>,
    ) -> Result<Verified<'_>, ApiError> {
        let transaction = tenant_snapshot(&self.database, self.tenant).await?;
        self.verify_in(transaction, cache).await
    }

    async fn verify_in(
        &self,
        mut transaction: Transaction,
        cache: &Arc<ContentCache>,
    ) -> Result<Verified<'_>, ApiError> {
        let issued = verify_candidate_session_token(&mut transaction, &self.digest).await?;
        let Some((attempt, state, keys)) = issued else {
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
        state.require_active(Some(CANDIDATE_SESSION_TOKEN_SCHEME))?;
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
                Box::pin(effects::suspend_for(
                    (&self.database, cache),
                    (self.tenant, attempt),
                    SuspensionReason::SafeExamBrowserRequired,
                ))
                .await?;
                return Err(ApiError::new(
                    Code::SafeExamBrowserRequired,
                    "the attempt is taken in Safe Exam Browser, and the request does not carry the hashes of the delivery's keys, so the attempt is suspended until a client resumes it",
                ));
            }
        }
        self.heard.note(self.tenant, Sender::Candidate(attempt));
        Ok(Verified {
            opening: Opening::Opened(transaction, &self.database),
            attempt,
        })
    }
}

/// The middleware that notes a candidate whom `next` refuses with 503, however
/// far their request came: they were heard, and may be asked to come again
/// long after.
pub(crate) async fn note_refused(
    State(heard): State<Heard>,
    request: Request,
    next: Next,
) -> Response {
    let holder = provatia_api::bearer_token(request.headers()).and_then(|token| {
        Some((
            secret::candidate_session_token_tenant(token)?,
            token.to_owned(),
        ))
    });
    let response = next.run(request).await;
    if response.status() == StatusCode::SERVICE_UNAVAILABLE
        && let Some((tenant, token)) = holder
    {
        heard.note(tenant, Sender::Holder(provatia_api::secret_digest(&token)));
    }
    response
}

/// Why a candidate's request without a valid candidate session token is
/// refused.
const CANDIDATE_REFUSAL: &str = "the request needs an Authorization header of the form Bearer <candidate session token>, with a token that has not expired";

impl<S> FromRequestParts<S> for Candidate
where
    Database: FromRef<S>,
    Heard: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> impl Future<Output = Result<Self, ApiError>> + Send {
        let (database, heard) = (Database::from_ref(state), Heard::from_ref(state));
        std::future::ready(Self::of(parts, database, heard))
    }
}

/// The attempt of the candidate session token whose digest is `digest`, if it
/// exists and has not expired, with its tenant's state and the keys of Safe
/// Exam Browser its requests are checked against while the attempt is open.
async fn verify_candidate_session_token(
    transaction: &mut Transaction,
    digest: &[u8],
) -> Result<Option<(AttemptId, TenantState, Option<SafeExamBrowser>)>, sqlx::Error> {
    // The limit, of one row of a key, keeps PostgreSQL from joining the
    // attempts in the order of their key, which read pages in proportion to
    // the attempts the tenant holds: the attempt is found by its key.
    let issued: Option<IssuedToken> = sqlx::query_as(
        "SELECT t.attempt_id, (SELECT state FROM tenants), keys.config_key, keys.browser_exam_keys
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
    Ok(
        issued.map(|(attempt, state, config_key, browser_exam_keys)| {
            let keys = config_key
                .zip(browser_exam_keys)
                .map(|(config_key, browser_exam_keys)| SafeExamBrowser {
                    config_key,
                    browser_exam_keys,
                });
            (attempt, state, keys)
        }),
    )
}

/// A candidate session token as [`verify_candidate_session_token`] reads it:
/// its attempt, its tenant's state, and the Config Key and Browser Exam Keys
/// of Safe Exam Browser of the attempt's delivery while the attempt is open.
type IssuedToken = (AttemptId, TenantState, Option<String>, Option<Vec<String>>);
