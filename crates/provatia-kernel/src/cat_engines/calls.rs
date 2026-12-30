//! The queue of calls to CAT engines: the call each attempt awaits a stage
//! from, Create Session when it enters an adaptive section and Submit
//! Results when a stage is exhausted, and the calls that end what receives
//! no further results, End Session and End Section; and when a call that
//! failed is due again. The worker of `crate::attempts::background::engine_calls` sends
//! them.

use provatia_qti::Identifier;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::sections::EngineAccess;
use crate::database::Transaction;
use crate::id::{AttemptId, DeliveryId, TenantId};
use crate::queue::{LEASE, Lease, QueueTable};

/// The wait after the first failure of a call in a row, which each further
/// failure doubles.
const FIRST_WAIT: time::Duration = time::Duration::seconds(1);

/// Maximum wait between the failures of a call.
const MAX_WAIT: time::Duration = time::Duration::seconds(30);

/// How long a call keeps being sent after its first failure in a row: it is
/// sent a last time at the end of the period, and a call still failing then
/// is not sent again, the adaptive section whose stage it was ends, and an
/// ending call is given up (`specs/kernel/adaptive-delivery` "Engine that
/// does not recover" and "Failed ending calls").
const RETRY_PERIOD: time::Duration = time::Duration::minutes(10);

/// The queue of the calls.
pub(crate) const QUEUE: QueueTable = QueueTable {
    name: "cat_engine_calls",
    id: "call_id",
    logged: |row| ("row", json!(row)),
};

/// A call to queue.
#[derive(Debug)]
pub(crate) struct NewCall<'a> {
    operation: Operation,
    delivery: DeliveryId,
    access: &'a EngineAccess,
    stage: Option<(AttemptId, &'a Identifier)>,
    engine_session: Option<&'a str>,
    submission: Option<(Option<&'a str>, &'a Value)>,
}

impl<'a> NewCall<'a> {
    /// Create Session, for the attempt `attempt` of `delivery`, which
    /// awaits the first stage of the adaptive section `section`, on the
    /// engine `access` reaches.
    pub(crate) fn create_session(
        (attempt, delivery): (AttemptId, DeliveryId),
        section: &'a Identifier,
        access: &'a EngineAccess,
    ) -> Self {
        Self {
            operation: Operation::CreateSession,
            delivery,
            access,
            stage: Some((attempt, section)),
            engine_session: None,
            submission: None,
        }
    }

    /// Submit Results, for the attempt `attempt` of `delivery`, which
    /// awaits the next stage of the adaptive section `section`, of the item
    /// results `item_results` to its engine session `engine_session`, with
    /// the session state `session_state` the engine last returned.
    pub(crate) fn submit_results(
        (attempt, delivery): (AttemptId, DeliveryId),
        (section, access): (&'a Identifier, &'a EngineAccess),
        (engine_session, session_state): (&'a str, Option<&'a str>),
        item_results: &'a Value,
    ) -> Self {
        Self {
            operation: Operation::SubmitResults,
            delivery,
            access,
            stage: Some((attempt, section)),
            engine_session: Some(engine_session),
            submission: Some((session_state, item_results)),
        }
    }

    /// End Session, of the engine session `engine_session`, on the engine
    /// `access` reaches with the credentials of `delivery`.
    pub(crate) fn end_session(
        delivery: DeliveryId,
        access: &'a EngineAccess,
        engine_session: &'a str,
    ) -> Self {
        Self {
            operation: Operation::EndSession,
            delivery,
            access,
            stage: None,
            engine_session: Some(engine_session),
            submission: None,
        }
    }

    /// End Section, of the section `access` names, with the credentials of
    /// `delivery`.
    pub(crate) fn end_section(delivery: DeliveryId, access: &'a EngineAccess) -> Self {
        Self {
            operation: Operation::EndSection,
            delivery,
            access,
            stage: None,
            engine_session: None,
            submission: None,
        }
    }
}

/// Queues `call`, of `tenant`, due at once, in the transaction of the
/// change that calls for it.
pub(crate) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    call: NewCall<'_>,
) -> Result<(), sqlx::Error> {
    insert_with_claim(transaction, tenant, call, None).await?;
    transaction.wake_worker_after_commit();
    Ok(())
}

/// Queues `call`, of `tenant`, due at once and claimed by the change that
/// queues it, as a request that may still use what the call ends does; the
/// call is sent once the claim ends unless the change deletes it first.
pub(crate) async fn insert_claimed(
    transaction: &mut Transaction,
    tenant: TenantId,
    call: NewCall<'_>,
) -> Result<Lease, sqlx::Error> {
    let row = Uuid::now_v7();
    let held = insert_with_claim(transaction, tenant, call, Some(row))
        .await?
        .expect("a call queued with a claim returns its claim");
    Ok(Lease::of(QUEUE, (tenant, row), held))
}

/// Makes the calls of `delivery` that wait after a failure due at once, since
/// its credentials were given anew. A call that a worker is ending is left to
/// it, and to what it decides of the next try.
pub(crate) async fn retry(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE cat_engine_calls SET due_at = now(), claimed_until = NULL
         WHERE call_id IN (SELECT call_id FROM cat_engine_calls
                           WHERE delivery_id = $1 AND (failures > 0 OR processing_failures > 0)
                           FOR UPDATE SKIP LOCKED)",
    )
    .bind(delivery.uuid())
    .execute(&mut **transaction)
    .await?;
    transaction.wake_worker_after_commit();
    Ok(())
}

/// Deletes the calls `attempts` await stages from.
pub(crate) async fn delete_stage_calls(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM cat_engine_calls WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Queues `call`, of `tenant`, due at once, under a new identifier, or as
/// the row `claimed`, claimed for [`LEASE`]; returns the end of the claim as
/// stored.
async fn insert_with_claim(
    transaction: &mut Transaction,
    tenant: TenantId,
    call: NewCall<'_>,
    claimed: Option<Uuid>,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let (attempt, section) = call.stage.map_or((None, None), |(attempt, section)| {
        (Some(attempt.uuid()), Some(section.as_str()))
    });
    let (session_state, item_results) = call
        .submission
        .map_or((None, None), |(state, results)| (state, Some(results)));
    sqlx::query_scalar(
        "INSERT INTO cat_engine_calls
             (tenant_id, call_id, operation, delivery_id, engine, credentials, engine_section,
              attempt_id, section, engine_session, session_state, item_results, due_at,
              claimed_until)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, now(),
                 now() + $13)
         RETURNING claimed_until",
    )
    .bind(tenant.uuid())
    .bind(claimed.unwrap_or_else(Uuid::now_v7))
    .bind(call.operation)
    .bind(call.delivery.uuid())
    .bind(&call.access.engine)
    .bind(&call.access.credentials)
    .bind(&call.access.engine_section)
    .bind(attempt)
    .bind(section)
    .bind(call.engine_session)
    .bind(session_state)
    .bind(item_results)
    .bind(claimed.map(|_| LEASE))
    .fetch_one(&mut **transaction)
    .await
}

/// Makes the call `lease` holds, which failed at `now`, due again at
/// `due`, counting the failure, if the lease still holds it; whether it
/// did.
pub(crate) async fn requeue(
    transaction: &mut Transaction,
    lease: &Lease,
    call: &Call,
    (now, due): (OffsetDateTime, OffsetDateTime),
) -> Result<bool, sqlx::Error> {
    let requeued = lease
        .update(
            "failures = $3, first_failed_at = coalesce(first_failed_at, $4), due_at = $5,
             claimed_until = NULL, processing_failures = 0",
        )
        .bind(call.failures.saturating_add(1))
        .bind(now)
        .bind(due)
        .fetch_optional(&mut **transaction)
        .await?;
    Ok(requeued.is_some())
}

/// What a call asks of its engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum Operation {
    CreateSession,
    SubmitResults,
    EndSession,
    EndSection,
}

impl Operation {
    /// The call's name in the binding's implementation guide, as a log
    /// names it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Operation::CreateSession => "Create Session",
            Operation::SubmitResults => "Submit Results",
            Operation::EndSession => "End Session",
            Operation::EndSection => "End Section",
        }
    }
}

/// When a call that has failed `failures` times in a row before, the first
/// at `first_failed_at`, and failed again at `now`, is sent again: after
/// the wait [`wait`] gives, but no later than the end of the retry period,
/// when it is sent a last time; `None` once that period has ended.
pub(crate) fn next_try(
    first_failed_at: Option<OffsetDateTime>,
    failures: i32,
    now: OffsetDateTime,
) -> Option<OffsetDateTime> {
    let retry_ends = first_failed_at.unwrap_or(now) + RETRY_PERIOD;
    (now < retry_ends).then(|| (now + wait(failures.saturating_add(1))).min(retry_ends))
}

/// The wait before a call that has failed `failures` times in a row is
/// sent again: 1 second after the first failure, then twice the previous
/// wait, up to 30 seconds (`specs/kernel/adaptive-delivery` "Engine
/// failures").
fn wait(failures: i32) -> time::Duration {
    let doublings = u32::try_from(failures.saturating_sub(1)).unwrap_or(0);
    2_i32
        .checked_pow(doublings)
        .map_or(MAX_WAIT, |factor| FIRST_WAIT * factor)
        .min(MAX_WAIT)
}

/// A call as its worker sends it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Call {
    pub(crate) operation: Operation,
    #[sqlx(rename = "delivery_id", try_from = "Uuid")]
    pub(crate) delivery: DeliveryId,
    #[sqlx(flatten)]
    pub(crate) access: EngineAccess,
    /// The attempt that awaits a stage from the call, and the QTI identifier
    /// of the adaptive section, as stored.
    pub(crate) attempt_id: Option<Uuid>,
    pub(crate) section: Option<String>,
    pub(crate) engine_session: Option<String>,
    pub(crate) session_state: Option<String>,
    pub(crate) item_results: Option<Value>,
    /// How many times in a row it has failed, and when it first failed, later
    /// by the outages since, which the retry period leaves out.
    pub(crate) failures: i32,
    pub(crate) first_failed_at: Option<OffsetDateTime>,
}

impl Call {
    /// The attempt that awaits a stage from the call.
    pub(crate) fn attempt(&self) -> Option<AttemptId> {
        self.attempt_id.map(AttemptId::from)
    }
}

/// The call `call`, if it is still queued, with the credentials that its
/// delivery holds for the engine now, or those it was queued with once the
/// delivery is gone or while it is being created.
pub(crate) async fn load(
    transaction: &mut Transaction,
    call: Uuid,
) -> Result<Option<Call>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.operation, c.delivery_id, c.engine, coalesce(e.credentials, c.credentials) AS credentials,
                c.engine_section, c.attempt_id, c.section, c.engine_session, c.session_state,
                c.item_results, c.failures,
                c.first_failed_at
                + (SELECT coalesce(sum(ended_at - greatest(began_at, c.first_failed_at)), '0')
                   FROM outages WHERE ended_at > c.first_failed_at) AS first_failed_at
         FROM cat_engine_calls c
             LEFT JOIN delivery_cat_engines e ON e.tenant_id = c.tenant_id
                                                 AND e.delivery_id = c.delivery_id AND e.engine = c.engine
         WHERE c.call_id = $1",
    )
    .bind(call)
    .fetch_optional(&mut **transaction)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kernel/adaptive-delivery#Engine down for the whole retry period
    #[test]
    fn a_failing_call_is_sent_a_last_time_at_the_end_of_the_retry_period() {
        let first = OffsetDateTime::UNIX_EPOCH;
        assert_eq!(
            next_try(None, 0, first),
            Some(first + FIRST_WAIT),
            "the first failure starts the period"
        );
        let late = first + RETRY_PERIOD - time::Duration::seconds(10);
        assert_eq!(
            next_try(Some(first), 20, late),
            Some(first + RETRY_PERIOD),
            "the last try falls at the end of the period"
        );
        assert_eq!(next_try(Some(first), 21, first + RETRY_PERIOD), None);
    }
}
