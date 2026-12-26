//! The deadline queue: each attempt that time alone changes next has a row,
//! due when it does: when a maximum time elapses, a scheduled test part
//! opens or closes, a break reaches its limit, or the delivery has ended. A
//! [`Worker`](crate::queue::Worker) of any instance claims the row once it
//! is due and applies the change in a transaction of the attempt's tenant,
//! even when the candidate is idle. The row is the only record of the
//! attempt's next deadline.

use std::sync::Arc;

use provatia_service::log;
use serde_json::json;
use time::OffsetDateTime;

use super::session::{AttemptSession, Restore};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{AttemptId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue, QueueTable};

/// The deadline queue of a database, whose attempts are restored with the
/// content of a cache.
#[derive(Debug)]
pub(crate) struct Deadlines(pub(crate) Arc<ContentCache>);

impl Queue for Deadlines {
    const TABLE: QueueTable = QueueTable {
        name: "attempt_deadlines",
        id: "attempt_id",
    };

    /// Applies the time limits of the claimed attempt that have elapsed, in
    /// a transaction of its tenant, which restoring the attempt does, and
    /// leaves the attempt's next deadline in the queue. Applying them again
    /// changes nothing, since the attempt's record is locked and the units
    /// they ended stay ended.
    async fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<(), ProcessingFailure> {
        let attempt = AttemptId::from(lease.row);
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        let restored = AttemptSession::lock(
            &mut transaction,
            &self.0,
            lease.tenant,
            attempt,
            Restore::Current,
        )
        .await;
        let (deadline, now) = match restored {
            Ok(restored) => (restored.deadline(), restored.record.now),
            // A client asked for the attempt's removal, so no time limit acts
            // on it.
            Err(problem) if problem.is_not_found() => {
                delete(&mut transaction, &[attempt]).await?;
                transaction.commit().await?;
                return Ok(());
            }
            // The problem was logged, with its cause, when it was made.
            Err(_) => return Err(ProcessingFailure::Attempt),
        };
        // Left due, it would be claimed again at once, for ever, before every
        // deadline that passed after it.
        if let Some(deadline) = deadline.filter(|deadline| *deadline <= now) {
            log::error(
                "a deadline is still due once its time limits are applied",
                [
                    ("attempt", json!(attempt)),
                    ("overdue_seconds", json!((now - deadline).as_seconds_f64())),
                ],
            );
            return Err(ProcessingFailure::Attempt);
        }
        // A deadline that was due though no time limit had elapsed, as the
        // one a delivery's end gives an attempt being completed, is still
        // claimed; one rewritten since the claim is not, and stays.
        match deadline {
            Some(deadline) => {
                lease
                    .update("due_at = $3, claimed_until = NULL, processing_failures = 0")
                    .bind(deadline)
                    .fetch_optional(&mut *transaction)
                    .await?;
            }
            None => {
                lease.delete(&mut transaction).await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }
}

/// Makes the queue hold `deadline` as the deadline of the attempt
/// `attempt` of `tenant`, changed as of `now`, unclaimed and with no failure
/// counted, or no row when it is `None`. A deadline that came due since `now`
/// stays, and the worker finds what is due then: applying the end of a
/// delivery sets one, and waits for no change under way.
pub(super) async fn update(
    transaction: &mut Transaction,
    (tenant, attempt): (TenantId, AttemptId),
    now: OffsetDateTime,
    deadline: Option<OffsetDateTime>,
) -> Result<(), sqlx::Error> {
    match deadline {
        Some(due_at) => {
            sqlx::query(
                "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at) VALUES ($1, $2, $3)
                 ON CONFLICT (tenant_id, attempt_id)
                 DO UPDATE SET due_at = excluded.due_at, claimed_until = NULL, processing_failures = 0
                 WHERE attempt_deadlines.due_at <= $4 OR attempt_deadlines.due_at > clock_timestamp()",
            )
            .bind(tenant)
            .bind(attempt)
            .bind(due_at)
            .bind(now)
            .execute(&mut **transaction)
            .await?;
        }
        None => {
            sqlx::query(
                "DELETE FROM attempt_deadlines
                 WHERE attempt_id = $1 AND (due_at <= $2 OR due_at > clock_timestamp())",
            )
            .bind(attempt)
            .bind(now)
            .execute(&mut **transaction)
            .await?;
        }
    }
    Ok(())
}

/// Deletes the deadlines of `attempts`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM attempt_deadlines WHERE attempt_id = ANY ($1)")
        .bind(attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
