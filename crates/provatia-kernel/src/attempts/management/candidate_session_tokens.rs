//! Issuing a candidate session token of an attempt, and revoking them all.

use axum::Json;
use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use axum::http::StatusCode;
use provatia_api::{fingerprint, member};
use serde_json::json;
use utoipa::ToSchema;

use crate::api::body::Members;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::attempts::candidate_session_tokens::{self, CandidateSessionToken};
use crate::database::tenant_transaction;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A request to issue a candidate session token; a request without a body
/// issues one and revokes none.
#[derive(Debug, ToSchema)]
struct IssueCandidateSessionToken {
    /// Whether the candidate session tokens issued earlier for the attempt
    /// are revoked, in the transaction that issues the new one, so that the
    /// new one is the only one the kernel accepts; `false` when omitted.
    #[schema(required = false, default = false)]
    revoke_earlier: bool,
}

impl IssueCandidateSessionToken {
    fn read(body: Result<Option<Members>, ApiError>) -> Result<Self, ApiError> {
        let Some(mut members) = body? else {
            return Ok(Self {
                revoke_earlier: false,
            });
        };
        let revoke_earlier = members.optional("revoke_earlier", member::boolean);
        members.finish(Some(Self {
            revoke_earlier: revoke_earlier.unwrap_or(false),
        }))
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/candidate-session-tokens",
    operation_id = "issue_candidate_session_token",
    tag = "attempts",
    summary = "Issue a candidate session token",
    description = "Issues a new candidate session token for an attempt, open or completed. Tokens issued earlier stay \
                   valid until they expire, unless the request asks to revoke them, which the transaction that \
                   issues the new token does. A request may send no body.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Accepted as on every action; a repeat issues a new token"),
    ),
    request_body(content = Option<IssueCandidateSessionToken>, content_type = "application/json"),
    responses(
        (status = 201, description = "A new candidate session token for the attempt", body = CandidateSessionToken),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body or the idempotency key is invalid, or the key was used for a different request: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn issue(
    credential: Credential,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Option<Members>, ApiError>,
) -> Result<(StatusCode, Json<CandidateSessionToken>), ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let IssueCandidateSessionToken { revoke_earlier } = IssueCandidateSessionToken::read(body)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    crate::attempts::lock(&mut transaction, id).await?;
    // A repeated key issues a new token, as the API description states, so
    // the claim's outcome is ignored; the claim still refuses a key reused
    // for another request.
    idempotency_key
        .claim(
            &mut transaction,
            credential.tenant,
            &fingerprint(
                "issue candidate session token",
                &[
                    id.to_string().as_bytes(),
                    json!(revoke_earlier).to_string().as_bytes(),
                ],
            ),
            id.uuid(),
        )
        .await?;
    if revoke_earlier {
        candidate_session_tokens::delete(&mut transaction, &[id]).await?;
    }
    let token = candidate_session_tokens::insert(&mut transaction, credential.tenant, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(token)))
}

#[utoipa::path(
    delete,
    path = "/attempts/{attempt}/candidate-session-tokens",
    operation_id = "revoke_candidate_session_tokens",
    tag = "attempts",
    summary = "Revoke the candidate session tokens of an attempt",
    description = "Revokes every candidate session token of an attempt, open or completed, and changes nothing \
                   else of it: a request made with one of them after the answer is refused as unauthenticated. A \
                   request of the candidate already waiting returns when its wait ends. Revoking the tokens of an \
                   attempt that has none succeeds.",
    params(("attempt" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 204, description = "The attempt's candidate session tokens are revoked"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn revoke(
    credential: Credential,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    crate::attempts::lock(&mut transaction, id).await?;
    candidate_session_tokens::delete(&mut transaction, &[id]).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
