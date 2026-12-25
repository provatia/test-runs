//! The deletion of a delivery: accepted for a client, and ended by the bulk
//! job that removes its attempts.

use axum::extract::Path;
use axum::extract::rejection::PathRejection;
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::{ends, exposures, not_found};
use crate::api::problem::{ApiCredentialProblems, ApiError, Code, Problem};
use crate::cat_engines;
use crate::database::Transaction;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId};
use crate::jobs::{self, Job};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

#[utoipa::path(
    delete,
    path = "/deliveries/{delivery}",
    operation_id = "delete_delivery",
    tag = "deliveries",
    summary = "Delete a delivery",
    description = "Deletes the delivery, whose attempts must all be completed, with every attempt, response, \
                   candidate file, activity trail, and result of it. The delivery and its attempts are no longer \
                   retrievable once the request is accepted, which the event `delivery.deleted` records; their data \
                   is removed in the background, in a time that grows with the number of attempts and files, and \
                   the event `delivery.removed` about the delivery records when it is.",
    params(("delivery" = DeliveryId, Path, description = "The delivery")),
    responses(
        (status = 202, description = "The deletion is accepted; the event `delivery.removed` marks its end"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such delivery, or an identifier of another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "An attempt of the delivery is open: `delivery_in_use`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:write"])),
)]
pub(crate) async fn delete(
    credential: Credential,
    delivery: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    credential.require(Scope::DeliveriesWrite)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let (mut transaction, _) =
        ends::begin_request(&credential.database, credential.tenant, id).await?;
    // The row's lock waits for the starts that hold it FOR SHARE, as
    // `load_open` states, so an attempt they start is seen open below.
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT delivery_id FROM deliveries WHERE delivery_id = $1 AND removal IS NULL FOR UPDATE",
    )
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?;
    found.ok_or_else(|| not_found(id))?;
    let open: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM attempts
                        WHERE delivery_id = $1 AND state <> 'completed' AND removal IS NULL)",
    )
    .bind(id.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if open {
        return Err(ApiError::new(
            Code::DeliveryInUse,
            format!("an attempt of the delivery {id} is open, so the delivery stays"),
        ));
    }
    let job = Uuid::now_v7();
    jobs::insert(
        &mut transaction,
        credential.tenant,
        job,
        Job::DeliveryDeletion,
    )
    .await?;
    sqlx::query("UPDATE deliveries SET removal = $2 WHERE delivery_id = $1")
        .bind(id.uuid())
        .bind(job)
        .execute(&mut *transaction)
        .await?;
    ends::schedule(&mut transaction, credential.tenant, id, None).await?;
    cat_engines::sections::end(&mut transaction, credential.tenant, id).await?;
    events::insert(
        &mut transaction,
        credential.tenant,
        NewEvent {
            kind: EventType::DeliveryDeleted,
            actor: credential.actor(),
            resource: Resource::Delivery(id),
            state: json!({}),
            preview: false,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::ACCEPTED)
}

/// The delivery whose removal is the bulk job `job`, if it is still
/// stored.
pub(crate) async fn load_by_removal(
    transaction: &mut Transaction,
    job: Uuid,
) -> Result<Option<DeliveryId>, sqlx::Error> {
    let delivery: Option<Uuid> =
        sqlx::query_scalar("SELECT delivery_id FROM deliveries WHERE removal = $1")
            .bind(job)
            .fetch_optional(&mut **transaction)
            .await?;
    Ok(delivery.map(DeliveryId::from))
}

/// Ends the deletion of the delivery whose removal is the bulk job `job`,
/// of `tenant`, once its attempts are removed: deletes it, and records
/// `delivery.removed`.
pub(crate) async fn end_removal(
    transaction: &mut Transaction,
    tenant: TenantId,
    job: Uuid,
) -> Result<(), sqlx::Error> {
    let Some(delivery) = load_by_removal(transaction, job).await? else {
        return Ok(());
    };
    delete_rows(transaction, delivery).await?;
    events::insert(
        transaction,
        tenant,
        NewEvent {
            kind: EventType::DeliveryRemoved,
            actor: EventActor::Kernel,
            resource: Resource::Delivery(delivery),
            state: json!({}),
            preview: false,
        },
    )
    .await?;
    Ok(())
}

/// Deletes every row of `delivery`, which has no attempt left and no end
/// queued.
pub(crate) async fn delete_rows(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    cat_engines::sections::delete(transaction, delivery).await?;
    exposures::delete(transaction, delivery).await?;
    for statement in [
        "DELETE FROM delivery_replacements WHERE delivery_id = $1",
        "DELETE FROM deliveries WHERE delivery_id = $1",
    ] {
        sqlx::query(statement)
            .bind(delivery.uuid())
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}
