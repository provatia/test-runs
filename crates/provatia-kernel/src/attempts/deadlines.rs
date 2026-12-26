//! The deadline of each attempt that time alone changes next: a row of the
//! deadline queue, due when a maximum time elapses, a scheduled test part
//! opens or closes, a break reaches its limit, or the delivery has ended. The
//! row is the only record of the attempt's next deadline.

use time::OffsetDateTime;

use crate::database::Transaction;
use crate::id::{AttemptId, TenantId};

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
