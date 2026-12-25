//! The end of a delivery: at its `ends_at`, by the kernel's clock, the
//! delivery closes and every attempt of it then open is completed.
//!
//! The queue `delivery_ends` holds a row for each end the kernel has not
//! applied. A worker of any instance applies it once it has passed, and so
//! does a request that reads or changes the delivery after it, so that no
//! request finds the delivery open after its end. Applying an end makes
//! the deadline of each open attempt of the delivery due at `ends_at`, and
//! the deadline worker then completes each attempt, as restoring an
//! attempt after its delivery's end does whatever restores it.

use time::OffsetDateTime;
use uuid::Uuid;

use super::DeliveryState;
use crate::api::problem::ApiError;
use crate::cat_engines::sections;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{DeliveryId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue};

/// The queue of the ends of a database's deliveries.
#[derive(Debug)]
pub(crate) struct DeliveryEnds;

impl Queue for DeliveryEnds {
    const NAME: &'static str = "delivery_ends";

    const CLAIM: &'static str =
        "SELECT tenant_id, delivery_id, claimed_until FROM provatia_claim_delivery_end(now(), $1)";

    const RELEASE: &'static str = "UPDATE delivery_ends SET claimed_until = NULL
                                   WHERE delivery_id = $1 AND claimed_until = $2";

    const FAIL: &'static str = "UPDATE delivery_ends
                                SET processing_failures = processing_failures + 1,
                                    claimed_until = now()
                                        + least($3 * power(2, least(processing_failures, 30)), $4)
                                WHERE delivery_id = $1 AND claimed_until = $2
                                RETURNING processing_failures";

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

/// Makes the queue hold `ends_at` as the end of the delivery `id` of
/// `tenant`, unclaimed and with no failure counted, or no row when it is
/// `None`.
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
                 DO UPDATE SET due_at = excluded.due_at, claimed_until = NULL, processing_failures = 0",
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

/// Opens a transaction of `tenant` for a request to the delivery `id`, once
/// the delivery's end, if it has passed, is applied, and tells whether it
/// has passed. An end applied commits in a transaction
/// of its own, so that it stands whatever becomes of the request; with none
/// to apply, the transaction that found so is the request's.
pub(crate) async fn begin_request(
    database: &Database,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<(Transaction, bool), ApiError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let passed: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM deliveries
                        WHERE delivery_id = $1 AND ends_at <= now() AND removal IS NULL)",
    )
    .bind(id.uuid())
    .fetch_one(&mut *transaction)
    .await?;
    if passed && apply(&mut transaction, tenant, id).await? {
        transaction.commit().await?;
        transaction = tenant_transaction(database, tenant).await?;
    }
    Ok((transaction, passed))
}

/// Opens a transaction of `tenant` for a list of its deliveries, once the end
/// of each of them that has passed is applied. The ends applied commit in a
/// transaction of their own, as those of [`begin_request`] do, in order of
/// identifier, so that two lists each lock the same one first; with none to
/// apply, the transaction that found so is the list's.
pub(crate) async fn begin_list(
    database: &Database,
    tenant: TenantId,
) -> Result<Transaction, ApiError> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT delivery_id FROM delivery_ends WHERE due_at <= now() ORDER BY delivery_id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    if due.is_empty() {
        return Ok(transaction);
    }
    for delivery in due {
        apply(&mut transaction, tenant, DeliveryId::from(delivery)).await?;
    }
    transaction.commit().await?;
    Ok(tenant_transaction(database, tenant).await?)
}

/// Applies the end of the delivery `id` of `tenant` if it has passed and is
/// not applied: the delivery closes, unless a client closed it
/// earlier, which `delivery.closed` records with the kernel as its actor,
/// and the deadline of each attempt of it still open becomes due at the
/// end; its adaptive sections end when no attempt is open. Deleting the
/// queue's row is what marks the end applied, so two applications, by a
/// worker and a request, apply it once. Returns whether this one applied
/// it.
async fn apply(
    transaction: &mut Transaction,
    tenant: TenantId,
    id: DeliveryId,
) -> Result<bool, sqlx::Error> {
    // The delivery's row is locked before the queue's, in the order in which
    // a change of the end and a deletion lock them.
    let open: Option<bool> = sqlx::query_scalar(
        "SELECT state = $2 AND removal IS NULL FROM deliveries WHERE delivery_id = $1 FOR UPDATE",
    )
    .bind(id.uuid())
    .bind(DeliveryState::Open)
    .fetch_optional(&mut **transaction)
    .await?;
    let ends_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "DELETE FROM delivery_ends WHERE delivery_id = $1 AND due_at <= now() RETURNING due_at",
    )
    .bind(id.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(ends_at) = ends_at else {
        return Ok(false);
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
        sections::end_if_finished(transaction, tenant, id).await?;
    }
    sqlx::query(
        "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at)
         SELECT tenant_id, attempt_id, $2 FROM attempts
         WHERE delivery_id = $1 AND state <> 'completed' AND removal IS NULL
         ON CONFLICT (tenant_id, attempt_id)
         DO UPDATE SET due_at = least(attempt_deadlines.due_at, excluded.due_at), claimed_until = NULL",
    )
    .bind(id.uuid())
    .bind(ends_at)
    .execute(&mut **transaction)
    .await?;
    Ok(true)
}
