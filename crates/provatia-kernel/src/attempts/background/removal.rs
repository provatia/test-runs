//! Removing attempts whose removal a client asked for: the objects under
//! each in the object store, and then every row they have, in one
//! transaction of their tenant. No request retrieves an attempt from the
//! moment its removal is asked for, so its rows are removed at the pace of
//! the bulk job that removes it.

use serde_json::json;
use uuid::Uuid;

use crate::api::idempotency;
use crate::attempts::{candidate_session_tokens, deadlines, result};
use crate::cat_engines::calls;
use crate::database::Transaction;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ErasureId, TenantId};

/// An attempt a bulk job removes.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct RemovedAttempt {
    /// The attempt.
    #[sqlx(rename = "attempt_id")]
    pub(crate) id: AttemptId,
    /// Whether an upload to it was begun, so that the object store may hold
    /// objects under it.
    pub(crate) uploaded: bool,
}

/// Deletes every row of `attempts`, of one tenant, whose removal was asked
/// for and under which the object store holds nothing any more, or whose
/// tenant is being deleted: their records, which it locks first, in order of
/// identifier, and what refers to them, with the idempotency keys of the
/// requests that started them or acted on them, whose fingerprints may be
/// derived from their PNP documents. Attempts already deleted are passed
/// over.
pub(crate) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let ids: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("SELECT FROM attempts WHERE attempt_id = ANY ($1) ORDER BY attempt_id FOR UPDATE")
        .bind(&ids)
        .execute(&mut **transaction)
        .await?;
    deadlines::delete(transaction, attempts).await?;
    calls::delete_stage_calls(transaction, attempts, None).await?;
    result::delete(transaction, attempts).await?;
    candidate_session_tokens::delete(transaction, attempts).await?;
    idempotency::delete(transaction, &ids).await?;
    for statement in [
        "DELETE FROM candidate_files WHERE attempt_id = ANY ($1)",
        "DELETE FROM break_requests WHERE attempt_id = ANY ($1)",
        "DELETE FROM heard_attempts WHERE attempt_id = ANY ($1)",
        "DELETE FROM item_sessions WHERE attempt_id = ANY ($1)",
        "DELETE FROM attempt_plans WHERE attempt_id = ANY ($1)",
        "DELETE FROM attempt_trail WHERE attempt_id = ANY ($1)",
        "DELETE FROM attempt_engine_sessions WHERE attempt_id = ANY ($1)",
        "DELETE FROM attempts WHERE attempt_id = ANY ($1)",
    ] {
        sqlx::query(statement)
            .bind(attempts)
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}

/// The first attempts, at most `most`, whose removal is the bulk job `job`,
/// in order of identifier, after `after`.
pub(crate) async fn list_by_removal(
    transaction: &mut Transaction,
    job: Uuid,
    after: Option<AttemptId>,
    most: usize,
) -> Result<Vec<RemovedAttempt>, sqlx::Error> {
    sqlx::query_as(
        "SELECT attempt_id, uploaded FROM attempts WHERE removal_job = $1 AND attempt_id > $2
         ORDER BY attempt_id LIMIT $3",
    )
    .bind(job)
    .bind(first_after(after))
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .fetch_all(&mut **transaction)
    .await
}

/// The first attempts, at most `most`, of `delivery`, in order of
/// identifier, after `after`.
pub(crate) async fn list_by_delivery(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    after: Option<AttemptId>,
    most: usize,
) -> Result<Vec<RemovedAttempt>, sqlx::Error> {
    sqlx::query_as(
        "SELECT attempt_id, uploaded FROM attempts WHERE delivery_id = $1 AND attempt_id > $2
         ORDER BY attempt_id LIMIT $3",
    )
    .bind(delivery)
    .bind(first_after(after))
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .fetch_all(&mut **transaction)
    .await
}

/// The first attempts, at most `most`, of the transaction's tenant, in order
/// of identifier, after `after`.
pub(crate) async fn list_by_tenant(
    transaction: &mut Transaction,
    after: Option<AttemptId>,
    most: usize,
) -> Result<Vec<RemovedAttempt>, sqlx::Error> {
    sqlx::query_as(
        "SELECT attempt_id, uploaded FROM attempts WHERE attempt_id > $1
         ORDER BY attempt_id LIMIT $2",
    )
    .bind(first_after(after))
    .bind(i64::try_from(most).unwrap_or(i64::MAX))
    .fetch_all(&mut **transaction)
    .await
}

/// Ends the erasure whose bulk job is `job`, of `tenant`, once the data of
/// `attempts`, of which `preview` says whether all are previews, is
/// removed: forgets the idempotency key of the request that asked for it,
/// whose fingerprint is derived from the candidate's identifier, and
/// records `candidate.removed`.
pub(super) async fn end_erasure(
    transaction: &mut Transaction,
    tenant: TenantId,
    job: Uuid,
    attempts: &[AttemptId],
    preview: bool,
) -> Result<(), sqlx::Error> {
    idempotency::delete(transaction, &[job]).await?;
    let erasure = ErasureId::from(job);
    events::insert(
        transaction,
        tenant,
        NewEvent {
            kind: EventType::CandidateRemoved,
            actor: EventActor::Kernel,
            resource: Resource::Candidate,
            state: json!({ "erasure": erasure, "attempts": attempts }),
            preview,
        },
    )
    .await
}

/// The identifier after which the attempts after `after` follow; no attempt
/// identifier sorts before the nil UUID.
fn first_after(after: Option<AttemptId>) -> Uuid {
    after.map_or(Uuid::nil(), AttemptId::uuid)
}
