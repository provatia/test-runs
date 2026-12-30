//! The worker of the deadline queue: a [`Worker`](crate::queue::Worker) of any
//! instance claims the row of an attempt once it is due and applies the change
//! in a transaction of the attempt's tenant, even when the candidate is idle.

use std::sync::Arc;

use provatia_service::log;
use serde_json::json;

use crate::attempts::deadlines;
use crate::attempts::session::{AttemptSession, Restore};
use crate::content::cache::ContentCache;
use crate::database::{Database, tenant_transaction};
use crate::id::AttemptId;
use crate::queue::{Lease, ProcessingFailure, Queue, QueueTable};

/// The deadline queue of a database, whose attempts are restored with the
/// content of a cache.
#[derive(Debug)]
pub(crate) struct Deadlines(pub(crate) Arc<ContentCache>);

impl Queue for Deadlines {
    const TABLE: QueueTable = QueueTable {
        name: "attempt_deadlines",
        id: "attempt_id",
        logged: |row| ("attempt", json!(AttemptId::from(row))),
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
                deadlines::delete(&mut transaction, &[attempt]).await?;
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
