//! The deadline queue: each attempt whose maximum time runs, or whose
//! candidate is on a break with a limit, has a row, due when either next
//! elapses, which a [`Worker`](crate::queue::Worker) of any instance claims
//! once it has passed and processes in a transaction of the attempt's
//! tenant, ending the elapsed timed unit or break or completing the attempt
//! even when the candidate is idle. The row is the only record of the
//! attempt's next deadline.

use std::sync::Arc;

use provatia_service::log;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::session::{AttemptSession, Restore};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::id::{AttemptId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue};

/// The deadline queue of a database, whose attempts are restored with the
/// content of a cache.
#[derive(Debug)]
pub(crate) struct Deadlines(pub(crate) Arc<ContentCache>);

impl Queue for Deadlines {
    const NAME: &'static str = "attempt_deadlines";

    const CLAIM: &'static str =
        "SELECT tenant_id, attempt_id, claimed_until FROM provatia_claim_deadline(now(), $1)";

    const RELEASE: &'static str = "UPDATE attempt_deadlines SET claimed_until = NULL
                                   WHERE attempt_id = $1 AND claimed_until = $2";

    const FAIL: &'static str = "UPDATE attempt_deadlines
                                SET processing_failures = processing_failures + 1,
                                    claimed_until = now()
                                        + least($3 * power(2, least(processing_failures, 30)), $4)
                                WHERE attempt_id = $1 AND claimed_until = $2
                                RETURNING processing_failures";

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
        // The earliest deadline is claimed first, so one left due would be
        // claimed again at once, for ever, before every other.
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
        let left = match deadline {
            Some(deadline) => sqlx::query(
                "UPDATE attempt_deadlines
                 SET due_at = $3, claimed_until = NULL, processing_failures = 0
                 WHERE attempt_id = $1 AND claimed_until = $2",
            )
            .bind(attempt.uuid())
            .bind(lease.held())
            .bind(deadline),
            None => sqlx::query(
                "DELETE FROM attempt_deadlines WHERE attempt_id = $1 AND claimed_until = $2",
            )
            .bind(attempt.uuid())
            .bind(lease.held()),
        };
        left.execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(())
    }
}

/// Makes the queue hold `deadline` as the deadline of the attempt
/// `attempt` of `tenant`, unclaimed and with no failure counted, or no row
/// when it is `None`.
pub(super) async fn update(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    deadline: Option<OffsetDateTime>,
) -> Result<(), sqlx::Error> {
    match deadline {
        Some(due_at) => {
            sqlx::query(
                "INSERT INTO attempt_deadlines (tenant_id, attempt_id, due_at) VALUES ($1, $2, $3)
                 ON CONFLICT (tenant_id, attempt_id)
                 DO UPDATE SET due_at = excluded.due_at, claimed_until = NULL, processing_failures = 0",
            )
            .bind(tenant.uuid())
            .bind(attempt.uuid())
            .bind(due_at)
            .execute(&mut **transaction)
            .await?;
        }
        None => delete(transaction, &[attempt]).await?,
    }
    Ok(())
}

/// Deletes the deadlines of `attempts`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM attempt_deadlines WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
