//! The end of a delivery: at its `ends_at`, by the kernel's clock, the
//! delivery closes and every attempt of it then open is completed.
//!
//! The queue `delivery_ends` holds a row for each end the kernel has not
//! applied. A worker of any instance applies it once it has passed, and so
//! does a request that reads or changes the delivery after it, so that no
//! request finds the delivery open after its end; a list, whose page may hold
//! none of those that end, tells a delivery closed by its `ends_at` and
//! applies nothing. Applying an end makes the deadline of each open attempt of
//! the delivery due at `ends_at`, and the deadline worker then completes each
//! attempt, as restoring an attempt after its delivery's end does whatever
//! restores it. An end near an outage of the kernel is moved ([`postpone`])
//! before anything is applied.

use serde_json::json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{Delivery, DeliveryState, changes, delivery_columns};
use crate::api::problem::{ApiError, Invalid};
use crate::cat_engines::{calls, sections};
use crate::database::{Database, Transaction, read_time, tenant_transaction};
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue, QueueTable};

/// The queue of the ends of a database's deliveries.
#[derive(Debug)]
pub(crate) struct DeliveryEnds;

impl Queue for DeliveryEnds {
    const TABLE: QueueTable = QueueTable {
        name: "delivery_ends",
        id: "delivery_id",
        logged: |row| ("delivery", json!(DeliveryId::from(row))),
    };

    /// Applies the end of the claimed delivery, in a transaction of its
    /// tenant, which deletes the row; an end a client moved later since the
    /// claim is not due, and its row, unclaimed by the move, stays.
    async fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<(), ProcessingFailure> {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        apply(&mut transaction, lease.tenant, DeliveryId::from(lease.row)).await?;
        transaction.commit().await?;
        Ok(())
    }
}

/// Refuses `ends_at`, the end a request gives a delivery, unless it is in the
/// future by the kernel's clock.
pub(super) async fn check(
    transaction: &mut Transaction,
    ends_at: OffsetDateTime,
) -> Result<(), ApiError> {
    if ends_at > read_time(transaction).await? {
        return Ok(());
    }
    Err(ApiError::invalid_request(vec![Invalid::field(
        provatia_api::json_pointer(&["ends_at"]),
        "must be a time in the future",
    )]))
}

/// Makes the queue hold `ends_at` as the end of the delivery `id` of
/// `tenant`, unclaimed, or no row when it is `None`.
pub(crate) async fn schedule(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: DeliveryId,
    ends_at: Option<OffsetDateTime>,
) -> Result<(), sqlx::Error> {
    match ends_at {
        Some(due_at) => {
            sqlx::query(
                "INSERT INTO delivery_ends (tenant_id, delivery_id, due_at) VALUES ($1, $2, $3)
                 ON CONFLICT (tenant_id, delivery_id)
                 DO UPDATE SET due_at = excluded.due_at, claimed_until = NULL",
            )
            .bind(tenant.uuid())
            .bind(id.uuid())
            .bind(due_at)
            .execute(&mut **transaction)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM delivery_ends WHERE delivery_id = $1")
                .bind(id.uuid())
                .execute(&mut **transaction)
                .await?;
        }
    }
    Ok(())
}

/// Moves the ends of the deliveries `ids` of `tenant` later by `by`, the time
/// that an outage of the kernel lasted, as the kernel. A delivery that was
/// closed stays so, and its open attempts are then completed at the new end.
pub(crate) async fn postpone(
    transaction: &mut Transaction,
    (tenant, ids): (TenantId, &[Uuid]),
    by: Duration,
) -> Result<(), sqlx::Error> {
    let postponed: Vec<Delivery> = sqlx::query_as(concat!(
        "UPDATE deliveries SET ends_at = ends_at + $2 WHERE delivery_id = ANY ($1) RETURNING ",
        delivery_columns!()
    ))
    .bind(ids)
    .bind(by)
    .fetch_all(&mut **transaction)
    .await?;
    for delivery in &postponed {
        schedule(transaction, tenant, delivery.id, delivery.ends_at).await?;
        changes::record(transaction, (tenant, EventActor::Kernel), delivery).await?;
    }
    Ok(())
}

/// Opens a transaction of `tenant` for a request to the delivery `id`, once
/// the delivery's end, if it has passed, is applied, and tells whether it
/// has passed. An end applied commits in a transaction of its own, so that it
/// stands whatever becomes of the request; with none to apply, the
/// transaction that found so is the request's, and holds no lock.
pub(crate) async fn begin_request(
    database: &Database,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<(Transaction, bool), ApiError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let (passed, due): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT FROM deliveries WHERE delivery_id = $1 AND ends_at <= moment),
                EXISTS (SELECT FROM delivery_ends WHERE delivery_id = $1 AND due_at <= moment)
         FROM provatia_time()",
    )
    .bind(id.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if due {
        apply(&mut transaction, tenant, id).await?;
        transaction.commit().await?;
        transaction = tenant_transaction(database, tenant).await?;
    }
    Ok((transaction, passed))
}

/// The deliveries of the transaction's tenant whose end has passed and is not
/// applied, or `None` where there are none, as at most times.
pub(super) async fn list_passed(
    transaction: &mut Transaction,
) -> Result<Option<Vec<Uuid>>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT array_agg(delivery_id) FROM delivery_ends
         WHERE due_at <= (SELECT moment FROM provatia_time())",
    )
    .fetch_one(&mut **transaction)
    .await
}

/// Ends the adaptive sections of the delivery `id` of `tenant` at their CAT
/// engines once the delivery is closed, no attempt of it is open, and none
/// owes an engine a last report, unless they were ended before. The delivery's
/// row is locked FOR SHARE until the transaction ends, which a closing's update
/// of the row waits for, and which waits for it (PostgreSQL, "Row-Level
/// Locks"): of a closing and the completion of the delivery's last open
/// attempt, the second to lock the row sees the first. Of two completions, or
/// answers to last reports, which share that lock, the second to lock the
/// sections still to end sees the first.
pub(crate) async fn end_sections_if_finished(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<(), sqlx::Error> {
    let closed: Option<bool> =
        sqlx::query_scalar("SELECT state = $2 FROM deliveries WHERE delivery_id = $1 FOR SHARE")
            .bind(id.uuid())
            .bind(DeliveryState::Closed)
            .fetch_optional(&mut **transaction)
            .await?;
    if closed != Some(true) || !sections::lock_unended(transaction, id).await? {
        return Ok(());
    }
    // A statement after the locks reads what committed while it waited
    // (PostgreSQL, "Read Committed Isolation Level").
    if !has_open_attempt(transaction, id).await? && !calls::has_last_report(transaction, id).await?
    {
        sections::end(transaction, tenant, id).await?;
    }
    Ok(())
}

/// Whether an attempt of the delivery `id` is open.
pub(super) async fn has_open_attempt(
    transaction: &mut Transaction,
    id: DeliveryId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM open_attempts WHERE delivery_id = $1)")
        .bind(id.uuid())
        .fetch_one(&mut **transaction)
        .await
}

/// Applies the end of the delivery `id` of `tenant` if it has passed and is
/// not applied: the delivery closes, unless a client closed it
/// earlier, which `delivery.closed` records with the kernel as its actor,
/// and the deadline of each attempt of it still open becomes due at the
/// end; its adaptive sections end when no attempt is open. Deleting the
/// queue's row is what marks the end applied, so two applications, by a
/// worker and a request, apply it once.
async fn apply(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<(), sqlx::Error> {
    // The delivery's row is locked before the queue's, in the order in which
    // a change of the end and a deletion lock them.
    let open: Option<bool> =
        sqlx::query_scalar("SELECT state = $2 FROM deliveries WHERE delivery_id = $1 FOR UPDATE")
            .bind(id.uuid())
            .bind(DeliveryState::Open)
            .fetch_optional(&mut **transaction)
            .await?;
    let ends_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "DELETE FROM delivery_ends
         WHERE delivery_id = $1 AND due_at <= (SELECT moment FROM provatia_time())
         RETURNING due_at",
    )
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(ends_at) = ends_at else {
        return Ok(());
    };
    if open == Some(true) {
        sqlx::query("UPDATE deliveries SET state = $2 WHERE delivery_id = $1")
            .bind(id.uuid())
            .bind(DeliveryState::Closed)
            .execute(&mut **transaction)
            .await?;
        events::insert(
            transaction,
            tenant,
            NewEvent {
                kind: EventType::DeliveryClosed,
                actor: EventActor::Kernel,
                resource: Resource::Delivery(id),
                state: serde_json::json!({ "state": DeliveryState::Closed }),
                preview: false,
            },
        )
        .await?;
        end_sections_if_finished(transaction, tenant, id).await?;
    }
    sqlx::query(
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
         SELECT tenant_id, attempt_id, $2 FROM open_attempts WHERE delivery_id = $1
         ON CONFLICT (tenant_id, attempt_id)
         DO UPDATE SET due_at = excluded.due_at, claimed_until = NULL",
    )
    .bind(id.uuid())
    .bind(ends_at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
