//! The candidate session tokens of an attempt, with which its candidate takes
//! part in it.

use serde::Serialize;
use time::Duration;
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::id::{AttemptId, TenantId};
use crate::secret;

/// How long a candidate session token is valid after it is issued.
const CANDIDATE_SESSION_TOKEN_LIFETIME: Duration = Duration::hours(12);

/// A candidate session token: the secret with which a candidate takes part
/// in one attempt, shown only once.
#[derive(Serialize, ToSchema)]
pub(crate) struct CandidateSessionToken {
    /// The token, which the candidate's requests carry as a bearer token.
    token: String,
}

/// Issues a candidate session token for the attempt `id`.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: AttemptId,
) -> Result<CandidateSessionToken, ApiError> {
    let token = secret::new_candidate_session_token(tenant);
    sqlx::query(
        "INSERT INTO candidate_session_tokens (tenant_id, token_digest, attempt_id, expires_at)
         VALUES ($1, $2, $3, now() + $4)",
    )
    .bind(tenant)
    .bind(provatia_api::secret_digest(&token))
    .bind(id)
    .bind(CANDIDATE_SESSION_TOKEN_LIFETIME)
    .execute(&mut **transaction)
    .await?;
    Ok(CandidateSessionToken { token })
}

/// Deletes the candidate session tokens of `attempts`, which then
/// authorise no request.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM candidate_session_tokens WHERE attempt_id = ANY ($1)")
        .bind(attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
