//! The rescorings a delivery records, and how far the running one has gone.

use super::{Delivery, delivery_columns};
use crate::database::Transaction;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId};
use serde_json::json;
use uuid::Uuid;

/// What a rescoring replaces, from it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Replaced {
    /// The versions of this item that the delivery's test version pins and
    /// earlier rescorings recorded.
    Item(ItemId),
    /// The scoring of the delivery's test.
    Scoring,
    /// The points of every answer to this item, which is annulled: they are
    /// those of the version, which scored it before.
    Annulled(ItemId),
}

impl Replaced {
    /// What a stored rescoring replaces: `item`, `annulled` or not, or the
    /// scoring of the test without one.
    pub(crate) fn read(item: Option<Uuid>, annulled: bool) -> Self {
        match item.map(ItemId::from) {
            Some(item) if annulled => Self::Annulled(item),
            Some(item) => Self::Item(item),
            None => Self::Scoring,
        }
    }

    /// The item, unless it is the test.
    pub(crate) fn item(self) -> Option<ItemId> {
        match self {
            Self::Item(item) | Self::Annulled(item) => Some(item),
            Self::Scoring => None,
        }
    }
}

/// A rescoring of a delivery.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Replacement {
    /// The number of the rescoring, counted from 1.
    pub(crate) rescoring: i32,
    pub(crate) replaced: Replaced,
    /// The number of the version of the item, or of the test.
    pub(crate) version: i32,
    /// Whether the version of the test that the same request asked for brings
    /// it, recorded after it.
    pub(crate) with_test: bool,
}

/// The requests that `recorded`, the rescorings of a delivery from the first,
/// were recorded for, each with its place among those that the delivery
/// accepted, counted from 1.
pub(crate) fn by_request(recorded: &[Replacement]) -> impl Iterator<Item = (i32, &[Replacement])> {
    (1..).zip(recorded.chunk_by(|made, _| made.with_test))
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
        ", rescoring_job FROM deliveries WHERE delivery_id = $1 AND removal_job IS NULL FOR UPDATE"
    ))
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(locked.map(|locked| (locked.delivery, locked.rescoring_job)))
}

/// Records `asked`, the next rescoring asked for, on `delivery`, whose row is
/// locked, after those of the `items` it brings with it, which the numbers
/// before its own count: the rescoring job `job` re-evaluates the `attempts`
/// completed so far whose outcomes reflect an earlier rescoring, from the
/// first. `request` is the idempotency key of the request that asked, if it
/// had one.
pub(crate) async fn record_rescoring(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    (items, asked): (&[Replacement], Replacement),
    request: Option<&str>,
    job: Uuid,
    attempts: i32,
) -> Result<(), sqlx::Error> {
    let made = || items.iter().chain([&asked]);
    let replaced = made().map(|made| made.replaced.item().map(ItemId::uuid));
    let annulled = made().map(|made| matches!(made.replaced, Replaced::Annulled(_)));
    let with_test = made().map(|made| made.with_test);
    sqlx::query(
        "INSERT INTO delivery_replacements
           (tenant_id, delivery_id, rescoring, content_id, version, annulled, with_test, request)
         SELECT tenant_id, delivery_id, made.rescoring, coalesce(made.item_id, test_id),
                made.version, made.annulled, made.with_test, $7
         FROM deliveries, unnest($2::int[], $3::uuid[], $4::int[], $5::bool[], $6::bool[])
                AS made (rescoring, item_id, version, annulled, with_test)
         WHERE delivery_id = $1",
    )
    .bind(delivery.uuid())
    .bind(made().map(|made| made.rescoring).collect::<Vec<_>>())
    .bind(replaced.collect::<Vec<_>>())
    .bind(made().map(|made| made.version).collect::<Vec<_>>())
    .bind(annulled.collect::<Vec<_>>())
    .bind(with_test.collect::<Vec<_>>())
    .bind(request)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "UPDATE deliveries
         SET latest_rescoring = $2, rescoring_job = $3, attempts_rescored = 0, attempts_skipped = 0,
             attempts_remaining = $4, rescoring_visited = NULL
         WHERE delivery_id = $1",
    )
    .bind(delivery.uuid())
    .bind(asked.rescoring)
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
    let recorded: Vec<(i32, Option<Uuid>, i32, bool, bool)> = sqlx::query_as(
        "SELECT recorded.rescoring, nullif(recorded.content_id, delivery.test_id), recorded.version,
                recorded.annulled, recorded.with_test
         FROM delivery_replacements recorded JOIN deliveries delivery USING (tenant_id, delivery_id)
         WHERE recorded.delivery_id = $1 AND recorded.rescoring <= $2 ORDER BY recorded.rescoring",
    )
    .bind(delivery.uuid())
    .bind(through)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(recorded
        .into_iter()
        .map(
            |(rescoring, item, version, annulled, with_test)| Replacement {
                rescoring,
                replaced: Replaced::read(item, annulled),
                version,
                with_test,
            },
        )
        .collect())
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
         WHERE rescoring_job = $1 AND removal_job IS NULL FOR SHARE",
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

/// How many of the attempts that a rescoring skipped the event of its end
/// names at most.
const SKIPPED_NAMED: i64 = 1_000;

/// Ends the rescoring job `job` of `tenant`, which no attempt of its
/// delivery remains for: the delivery reports no progress, and
/// `delivery.rescored` records the end with the attempts skipped. The job of
/// a delivery whose deletion was asked for ends with no event.
pub(crate) async fn end_rescoring(
    transaction: &mut Transaction,
    tenant: TenantId,
    job: Uuid,
) -> Result<(), sqlx::Error> {
    let ended: Option<(Uuid, i32, i32)> = sqlx::query_as(
        "WITH running AS (
             SELECT delivery_id, attempts_skipped FROM deliveries
             WHERE rescoring_job = $1 AND removal_job IS NULL FOR UPDATE
         )
         UPDATE deliveries delivery
         SET rescoring_job = NULL, attempts_rescored = NULL, attempts_skipped = NULL,
             attempts_remaining = NULL, rescoring_visited = NULL
         FROM running WHERE delivery.delivery_id = running.delivery_id
         RETURNING delivery.delivery_id, delivery.latest_rescoring, running.attempts_skipped",
    )
    .bind(job)
    .fetch_optional(&mut **transaction)
    .await?;
    if let Some((delivery, latest, count)) = ended {
        let skipped = if count == 0 {
            Vec::new()
        } else {
            list_skipped(transaction, delivery, latest).await?
        };
        events::insert(
            transaction,
            tenant,
            NewEvent {
                kind: EventType::DeliveryRescored,
                actor: EventActor::Kernel,
                resource: Resource::Delivery(DeliveryId::from(delivery)),
                state: json!({ "attempts_skipped": count, "skipped": skipped }),
                preview: false,
            },
        )
        .await?;
    }
    Ok(())
}

/// The first [`SKIPPED_NAMED`] completed attempts of `delivery` that the
/// rescoring `latest`, whose job has visited each, left as they were.
async fn list_skipped(
    transaction: &mut Transaction,
    delivery: Uuid,
    latest: i32,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let skipped: Vec<Uuid> = sqlx::query_scalar(
        "SELECT attempt_id FROM retrievable_attempts
         WHERE delivery_id = $1 AND state = 'completed' AND scored_rescoring < $2
         ORDER BY attempt_id LIMIT $3",
    )
    .bind(delivery)
    .bind(latest)
    .bind(SKIPPED_NAMED)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(skipped.into_iter().map(AttemptId::from).collect())
}

/// A delivery locked for a rescoring, with the job of a rescoring that
/// runs.
#[derive(sqlx::FromRow)]
struct LockedDelivery {
    #[sqlx(flatten)]
    delivery: Delivery,
    rescoring_job: Option<Uuid>,
}
