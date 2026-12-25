//! The rescorings a delivery records, and how far the running one has gone.

use super::{Delivery, delivery_columns};
use crate::database::Transaction;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId};
use serde_json::json;
use uuid::Uuid;

/// A rescoring of a delivery: the item version that replaces, from it on,
/// the versions of its item the delivery's test version pins and earlier
/// rescorings recorded.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub(crate) struct Replacement {
    /// The number of the rescoring, counted from 1.
    pub(crate) rescoring: i32,
    #[sqlx(try_from = "Uuid")]
    pub(crate) item: ItemId,
    /// The number of the item version.
    pub(crate) version: i32,
}

/// The rescoring a bulk job runs, as a step of the job reads it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RunningRescoring {
    pub(crate) delivery: DeliveryId,
    /// The number of the delivery's latest rescoring, which the job
    /// re-evaluates the completed attempts against.
    pub(crate) latest: i32,
    /// The last completed attempt the job visited since the latest
    /// rescoring was recorded, in the order of identifiers it visits them
    /// in, or `None` before the first.
    pub(crate) visited: Option<AttemptId>,
}

/// The delivery `id`, its row locked until the transaction ends, as a
/// rescoring is recorded on it, with the job of a rescoring that runs; or
/// `None` when the tenant has no such delivery.
pub(crate) async fn lock_for_rescoring(
    transaction: &mut Transaction,
    id: DeliveryId,
) -> Result<Option<(Delivery, Option<Uuid>)>, sqlx::Error> {
    let locked: Option<LockedDelivery> = sqlx::query_as(concat!(
        "SELECT ",
        delivery_columns!(),
        ", rescoring_job FROM deliveries WHERE delivery_id = $1 AND removal IS NULL FOR UPDATE"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(locked.map(|locked| (locked.delivery, locked.rescoring_job)))
}

/// Records `replacement`, the delivery's next rescoring, on `delivery`, of
/// `tenant`, whose row is locked: the rescoring job `job` re-evaluates the
/// `attempts` completed so far whose outcomes reflect an earlier rescoring,
/// from the first.
pub(crate) async fn record_rescoring(
    transaction: &mut Transaction,
    (tenant, delivery): (TenantId, DeliveryId),
    replacement: Replacement,
    job: Uuid,
    attempts: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO delivery_replacements (tenant_id, delivery_id, rescoring, item_id, item_version)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(tenant.uuid())
    .bind(delivery.uuid())
    .bind(replacement.rescoring)
    .bind(replacement.item.uuid())
    .bind(replacement.version)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "UPDATE deliveries
         SET latest_rescoring = $2, rescoring_job = $3, attempts_rescored = 0, attempts_skipped = 0,
             attempts_remaining = $4, rescoring_visited = NULL
         WHERE delivery_id = $1",
    )
    .bind(delivery.uuid())
    .bind(replacement.rescoring)
    .bind(job)
    .bind(attempts)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The rescorings of `delivery` up to the one numbered `through`, in order.
pub(crate) async fn list_replacements(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    through: i32,
) -> Result<Vec<Replacement>, sqlx::Error> {
    sqlx::query_as(
        "SELECT rescoring, item_id AS item, item_version AS version FROM delivery_replacements
         WHERE delivery_id = $1 AND rescoring <= $2 ORDER BY rescoring",
    )
    .bind(delivery.uuid())
    .bind(through)
    .fetch_all(&mut **transaction)
    .await
}

/// The number of the latest rescoring of `delivery`, its row locked FOR
/// SHARE until the transaction ends, which blocks the update that records
/// a rescoring (PostgreSQL, "Row-Level Locks"): an attempt's change sees a
/// rescoring that committed first, and a later one waits until the change
/// ends.
pub(crate) async fn load_latest_rescoring(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT latest_rescoring FROM deliveries WHERE delivery_id = $1 FOR SHARE")
        .bind(delivery.uuid())
        .fetch_one(&mut **transaction)
        .await
}

/// Counts one more attempt of `delivery` re-evaluated against its latest
/// rescoring, and records `visited`, the attempt, as the last its job
/// visited, unless the job had visited a later one or `visited` is `None`.
/// None is left to count down for an attempt completed while the rescoring
/// was being recorded, which was not counted.
pub(crate) async fn count_rescored(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    visited: Option<AttemptId>,
) -> Result<(), sqlx::Error> {
    // greatest() ignores NULL (PostgreSQL, "Conditional Expressions").
    sqlx::query(
        "UPDATE deliveries
         SET attempts_rescored = attempts_rescored + 1, attempts_remaining = greatest(attempts_remaining - 1, 0),
             rescoring_visited = greatest(rescoring_visited, $2)
         WHERE delivery_id = $1",
    )
    .bind(delivery.uuid())
    .bind(visited.map(AttemptId::uuid))
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Counts the completed attempt `skipped` of the rescoring `rescoring` as
/// one its job skipped, and records it as the last the job visited, unless
/// a later rescoring was recorded since the job found it or the job has
/// already visited it, as a step repeated after its worker stopped finds.
pub(crate) async fn count_skipped(
    transaction: &mut Transaction,
    rescoring: RunningRescoring,
    skipped: AttemptId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE deliveries
         SET attempts_skipped = attempts_skipped + 1, attempts_remaining = greatest(attempts_remaining - 1, 0),
             rescoring_visited = $3
         WHERE delivery_id = $1 AND latest_rescoring = $2
           AND (rescoring_visited IS NULL OR rescoring_visited < $3)",
    )
    .bind(rescoring.delivery.uuid())
    .bind(rescoring.latest)
    .bind(skipped.uuid())
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// The rescoring the bulk job `job` runs, its delivery's row locked FOR
/// SHARE as [`load_latest_rescoring`] states, or `None` once the job has
/// ended or a client has asked for the deletion of the delivery, whose
/// attempts no request retrieves since.
pub(crate) async fn load_by_rescoring(
    transaction: &mut Transaction,
    job: Uuid,
) -> Result<Option<RunningRescoring>, sqlx::Error> {
    let running: Option<(Uuid, i32, Option<Uuid>)> = sqlx::query_as(
        "SELECT delivery_id, latest_rescoring, rescoring_visited FROM deliveries
         WHERE rescoring_job = $1 AND removal IS NULL FOR SHARE",
    )
    .bind(job)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(running.map(|(delivery, latest, visited)| RunningRescoring {
        delivery: DeliveryId::from(delivery),
        latest,
        visited: visited.map(AttemptId::from),
    }))
}

/// Ends the rescoring job `job` of `tenant`, which no attempt of its
/// delivery remains for: the delivery reports no progress, and
/// `delivery.rescored` records the end with the number of attempts skipped.
/// The job of a delivery whose deletion was asked for ends with no event.
pub(crate) async fn end_rescoring(
    transaction: &mut Transaction,
    tenant: TenantId,
    job: Uuid,
) -> Result<(), sqlx::Error> {
    let ended: Option<(Uuid, i32)> = sqlx::query_as(
        "WITH running AS (
             SELECT delivery_id, attempts_skipped FROM deliveries
             WHERE rescoring_job = $1 AND removal IS NULL FOR UPDATE
         )
         UPDATE deliveries delivery
         SET rescoring_job = NULL, attempts_rescored = NULL, attempts_skipped = NULL,
             attempts_remaining = NULL, rescoring_visited = NULL
         FROM running WHERE delivery.delivery_id = running.delivery_id
         RETURNING delivery.delivery_id, running.attempts_skipped",
    )
    .bind(job)
    .fetch_optional(&mut **transaction)
    .await?;
    if let Some((delivery, skipped)) = ended {
        events::insert(
            transaction,
            tenant,
            NewEvent {
                kind: EventType::DeliveryRescored,
                actor: EventActor::Kernel,
                resource: Resource::Delivery(DeliveryId::from(delivery)),
                state: json!({ "attempts_skipped": skipped }),
                preview: false,
            },
        )
        .await?;
    }
    Ok(())
}

/// A delivery locked for a rescoring, with the job of a rescoring that
/// runs.
#[derive(sqlx::FromRow)]
struct LockedDelivery {
    #[sqlx(flatten)]
    delivery: Delivery,
    rescoring_job: Option<Uuid>,
}
