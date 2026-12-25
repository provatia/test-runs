//! Erasing a candidate: every attempt of a candidate identifier within the
//! tenant stops being retrievable when the request is accepted, and a bulk
//! job removes its data in the background, after which nothing derived
//! from the candidate's identifier or from the attempts' PNP documents
//! stays.

use std::collections::BTreeSet;

use axum::Json;
use axum::http::StatusCode;
use provatia_api::{fingerprint, member};
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{deadlines, stages};

use crate::api::body::Members;
use crate::api::idempotency::{self, Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Problem};
use crate::cat_engines::{calls, sections};
use crate::database::notifications::Subject;
use crate::database::{Transaction, tenant_transaction};
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ErasureId, TenantId};
use crate::jobs::{self, Job};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A request to erase a candidate.
#[derive(Debug, ToSchema)]
struct EraseCandidate {
    /// The candidate's identifier, as the client gave it when it started
    /// the candidate's attempts.
    #[schema(min_length = 1, max_length = 255)]
    candidate: String,
}

impl EraseCandidate {
    fn read(body: Result<Members, ApiError>) -> Result<Self, ApiError> {
        let mut members = body?;
        let candidate = members.required("candidate", member::short_string);
        members.finish(candidate.map(|candidate| Self { candidate }))
    }
}

/// An accepted erasure.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Erasure {
    /// The identifier the events `candidate.erased` and `candidate.removed`
    /// name the erasure by.
    id: ErasureId,
}

#[utoipa::path(
    post,
    path = "/erasures",
    operation_id = "erase_candidate",
    tag = "attempts",
    summary = "Erase a candidate",
    description = "Erases every attempt of the candidate within the tenant, open or completed, with its responses, \
                   candidate files, activity trail, and result. The attempts are no longer retrievable once the \
                   request is accepted, and their candidate session tokens no longer valid, which the event \
                   `candidate.erased` records; their data is removed in the background, in a time that grows with \
                   their number and their files, and the event `candidate.removed` records when it is, after which \
                   the kernel holds nothing derived from the candidate's identifier or from the attempts' PNP \
                   documents, the idempotency keys of their starts included. Both events name the erasure by the \
                   identifier the answer gives. Events about the attempts stay.",
    params(
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions. Once the erasure's data is removed, the key is forgotten"),
    ),
    request_body(content = EraseCandidate, content_type = "application/json"),
    responses(
        (status = 202, description = "The erasure is accepted, or was by the first request with the idempotency key; the event `candidate.removed` naming it marks its end", body = Erasure),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body or the idempotency key is invalid: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:write"])),
)]
pub(crate) async fn erase(
    credential: Credential,
    idempotency_key: IdempotencyKey,
    body: Result<Members, ApiError>,
) -> Result<(StatusCode, Json<Erasure>), ApiError> {
    credential.require(Scope::AttemptsWrite)?;
    let request = EraseCandidate::read(body)?;
    let tenant = credential.tenant;
    let erasure = ErasureId::generate();
    let mut transaction = tenant_transaction(&credential.database, tenant).await?;
    // The key's fingerprint is derived from the candidate's identifier, and
    // is deleted with the key when the erasure's data is removed.
    let claim = idempotency_key
        .claim(
            &mut transaction,
            tenant,
            &fingerprint("erase candidate", &[request.candidate.as_bytes()]),
            erasure.uuid(),
        )
        .await?;
    if let Claim::Repeat(earlier) = claim {
        transaction.commit().await?;
        let id = ErasureId::from(earlier);
        return Ok((StatusCode::ACCEPTED, Json(Erasure { id })));
    }
    // Each record is locked, as every change to an attempt locks it first,
    // in order of identifier, so that two erasures wait for each other.
    let attempts: Vec<(Uuid, bool, Uuid)> = sqlx::query_as(
        "SELECT attempt_id, preview, delivery_id FROM attempts WHERE candidate = $1 AND removal IS NULL
         ORDER BY attempt_id FOR UPDATE",
    )
    .bind(&request.candidate)
    .fetch_all(&mut *transaction)
    .await?;
    let preview = !attempts.is_empty() && attempts.iter().all(|(_, preview, _)| *preview);
    let deliveries: BTreeSet<DeliveryId> = attempts
        .iter()
        .map(|(_, _, delivery)| DeliveryId::from(*delivery))
        .collect();
    let erased: Vec<AttemptId> = attempts
        .into_iter()
        .map(|(attempt, _, _)| AttemptId::from(attempt))
        .collect();
    let removes = Job::Erasure {
        attempts: erased.as_slice(),
        preview,
    };
    jobs::insert(&mut transaction, tenant, erasure.uuid(), removes).await?;
    let uuids: Vec<Uuid> = erased.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("UPDATE attempts SET removal = $2 WHERE attempt_id = ANY ($1)")
        .bind(&uuids)
        .bind(erasure.uuid())
        .execute(&mut *transaction)
        .await?;
    // The candidate's tokens go at once, so that no request of the candidate
    // acts on the attempts.
    super::candidate_session_tokens::delete(&mut transaction, &erased).await?;
    // An attempt erased inside an adaptive section receives no further
    // stage, and its delivery may have no open attempt left.
    calls::delete_stage_calls(&mut transaction, &erased).await?;
    stages::end_sessions(&mut transaction, tenant, &erased, None).await?;
    for delivery in deliveries {
        sections::end_if_finished(&mut transaction, tenant, delivery).await?;
    }
    // After the deliveries, in the order in which applying a delivery's end
    // locks it and the deadlines of its attempts.
    deadlines::delete(&mut transaction, &erased).await?;
    for attempt in &erased {
        // A candidate's waiting request reads its attempt again, which it
        // no longer finds.
        transaction.notify_after_commit(Subject::Attempt(*attempt));
    }
    events::insert(
        &mut transaction,
        tenant,
        NewEvent {
            kind: EventType::CandidateErased,
            actor: credential.actor(),
            resource: Resource::Candidate,
            state: json!({ "erasure": erasure, "attempts": erased }),
            preview,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(Erasure { id: erasure })))
}

/// Ends the erasure whose bulk job is `job`, of `tenant`, once the data of
/// `attempts`, of which `preview` says whether all are previews, is
/// removed: forgets the idempotency key of the request that asked for it,
/// whose fingerprint is derived from the candidate's identifier, and
/// records `candidate.removed`.
pub(crate) async fn end(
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
