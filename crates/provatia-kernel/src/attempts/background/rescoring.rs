//! The bulk job of a rescoring: it re-evaluates every completed attempt of the
//! delivery, one attempt at a time in the order of their identifiers, writing
//! a result revision for each attempt whose result then says something else
//! ([`result::revise`]), and skipping one whose stored state cannot be
//! re-evaluated.

use std::sync::Arc;

use provatia_service::log;
use serde_json::json;
use uuid::Uuid;

use crate::api::problem::ApiError;
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::{reevaluation, result};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, tenant_transaction};
use crate::deliveries::ends;
use crate::deliveries::rescorings::{self, RunningRescoring};
use crate::events::EventActor;
use crate::id::{AttemptId, TenantId};
use crate::queue::ProcessingFailure;

/// The next completed attempt of the delivery of `rescoring` whose
/// outcomes reflect a rescoring before its latest, after the last one its
/// job visited, in order of identifier: each step reads only the attempts
/// after that one.
pub(crate) async fn load_next(
    transaction: &mut Transaction,
    rescoring: RunningRescoring,
) -> Result<Option<AttemptId>, sqlx::Error> {
    // No attempt identifier sorts before the nil UUID.
    let after = rescoring.visited.map_or(Uuid::nil(), AttemptId::uuid);
    let attempt: Option<Uuid> = sqlx::query_scalar(
        "SELECT attempt_id FROM retrievable_attempts
         WHERE delivery_id = $1 AND state = 'completed' AND attempt_id > $2 AND scored_rescoring < $3
         ORDER BY attempt_id LIMIT 1",
    )
    .bind(rescoring.delivery.uuid())
    .bind(after)
    .bind(rescoring.latest)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(attempt.map(AttemptId::from))
}

/// Re-evaluates the completed attempt `attempt` of `tenant`, which a step of
/// the job of `rescoring` found, against the replacements of its delivery's
/// rescorings, with the content of `cache`, in a transaction of its own. An
/// attempt whose stored state or content cannot be used is counted as skipped,
/// in a transaction of its own, unless the database failed, which leaves it to
/// be found again. An attempt removed since, or that reflects the latest
/// rescoring, is left as it is, so repeating the step changes nothing.
pub(crate) async fn rescore_attempt(
    database: &Database,
    cache: &Arc<ContentCache>,
    tenant: TenantId,
    rescoring: RunningRescoring,
    attempt: AttemptId,
) -> Result<(), ProcessingFailure> {
    let mut transaction = tenant_transaction(database, tenant).await?;
    let rescored = rescore_completed(&mut transaction, cache, tenant, rescoring, attempt).await;
    match rescored {
        Ok(()) => transaction.commit().await?,
        // A client asked for the attempt's removal since it was found.
        Err(problem) if problem.is_not_found() => {}
        // A failure of a service was logged, with its cause, when it was made.
        Err(problem) if problem.may_pass() => return Err(ProcessingFailure::Attempt),
        // The problem was logged, with its cause, when it was made.
        Err(_) => {
            // Dropped, the transaction rolls back what the step wrote.
            drop(transaction);
            log::warning(
                "a rescoring skips an attempt that cannot be re-evaluated",
                [
                    ("tenant", json!(tenant)),
                    ("delivery", json!(rescoring.delivery)),
                    ("attempt", json!(attempt)),
                ],
            );
            let mut transaction = tenant_transaction(database, tenant).await?;
            rescorings::count_skipped(&mut transaction, rescoring, attempt).await?;
            transaction.commit().await?;
        }
    }
    Ok(())
}

/// Locks and restores `attempt` of `tenant`, completed, with every item and
/// the content of `cache`, re-evaluates it, and writes what that changes:
/// the record, each item session that changed, a result revision where its
/// result says something else, and the progress of `rescoring`, which the job
/// that found the attempt runs.
async fn rescore_completed(
    transaction: &mut Transaction,
    cache: &Arc<ContentCache>,
    tenant: TenantId,
    rescoring: RunningRescoring,
    attempt: AttemptId,
) -> Result<(), ApiError> {
    let mut attempt =
        AttemptSession::lock(transaction, cache, tenant, attempt, Restore::All).await?;
    let before = attempt.before_change();
    let Some(change) = reevaluation::reevaluate(transaction, &mut attempt).await? else {
        return Ok(());
    };
    attempt.update_record(transaction).await?;
    attempt.update_changed_items(transaction, &before).await?;
    result::revise(
        transaction,
        &attempt,
        &before.presented,
        change,
        EventActor::Kernel,
    )
    .await?;
    // A rescoring recorded since the step found the attempt starts the job
    // again from the first attempt.
    let visited =
        (attempt.record.scored_rescoring == rescoring.latest).then_some(attempt.record.id);
    rescorings::count_rescored(transaction, attempt.record.delivery, visited).await?;
    // The re-evaluation may have withdrawn the last report that the sections of
    // a closed delivery waited for. Their lock is taken after the update of the
    // delivery's row, which waits for a completion that shares the row's lock
    // and may itself wait for that of the sections.
    if attempt.record.content.has_adaptive_sections() {
        ends::end_sections_if_finished(transaction, tenant, attempt.record.delivery).await?;
    }
    Ok(())
}
