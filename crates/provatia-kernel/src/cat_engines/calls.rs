//! The queue of calls to CAT engines: the call each attempt awaits a stage
//! from, Create Session when it enters an adaptive section and Submit
//! Results when a stage is exhausted; the last report of a section it left in
//! the middle of a stage, Submit Results too; and the calls that end what
//! receives no further results, End Session and End Section; and when a call
//! that failed is due again. The worker of
//! `crate::attempts::background::engine_calls` sends them.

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

/// How long a call keeps being sent after its first failure in a row: it is
/// sent a last time at the end of the period, and not again when it fails
/// then.
#[derive(Debug, Clone, Copy)]
struct Patience {
    period: time::Duration,
    /// The longest wait between two failures.
    longest_wait: time::Duration,
}

impl Patience {
    /// With a call whose stage a candidate waits for, whose adaptive section
    /// then ends without it, with an ending call, and with a last report that
    /// the engine refuses (`specs/kernel/adaptive-delivery` "Engine that does
    /// not recover", "Failed ending calls", and "Failed last reports").
    const SHORT: Self = Self {
        period: time::Duration::minutes(10),
        longest_wait: time::Duration::seconds(30),
    };

    /// With any other last report, which a score awaits and no candidate.
    const LONG: Self = Self {
        period: time::Duration::days(7),
        longest_wait: time::Duration::minutes(15),
    };
}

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
    awaited: bool,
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
            awaited: true,
            engine_session: None,
            submission: None,
        }
    }

    /// Submit Results, for the attempt `attempt` of `delivery`, of the item
    /// results `item_results` of the adaptive section `section` to its engine
    /// session `engine_session`, with the session state `session_state` the
    /// engine last returned: for the next stage, where the attempt `awaited`
    /// one, or else as the last report of the section.
    pub(crate) fn submit_results(
        (attempt, delivery): (AttemptId, DeliveryId),
        (section, access): (&'a Identifier, &'a EngineAccess),
        (engine_session, session_state): (&'a str, Option<&'a str>),
        (item_results, awaited): (&'a Value, bool),
    ) -> Self {
        Self {
            operation: Operation::SubmitResults,
            delivery,
            access,
            stage: Some((attempt, section)),
            awaited,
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
            awaited: false,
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
            awaited: false,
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

/// Deletes the calls of `attempts` for stages, and the last reports, of the
/// adaptive sections `sections`, or of every one when `None`.
pub(crate) async fn delete_stage_calls(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
    sections: Option<&[Identifier]>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM cat_engine_calls
         WHERE attempt_id = ANY ($1) AND ($2::text[] IS NULL OR section = ANY ($2))",
    )
    .bind(attempts)
    .bind(names_of(sections))
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Makes the call for a stage of the adaptive section `section` that the
/// attempt `attempt` awaited, and has left, the last report of the section,
/// which has not failed yet; whether there is one, or a last report already.
pub(crate) async fn stop_awaiting(
    transaction: &mut Transaction,
    attempt: AttemptId,
    section: &Identifier,
) -> Result<bool, sqlx::Error> {
    let queued = sqlx::query(
        "UPDATE cat_engine_calls SET awaited = false, failures = 0, first_failed_at = NULL
         WHERE attempt_id = $1 AND section = $2",
    )
    .bind(attempt)
    .bind(section.as_str())
    .execute(&mut **transaction)
    .await?;
    Ok(queued.rows_affected() > 0)
}

/// Puts `item_results` in the place of those that the Submit Results queued for
/// the adaptive section `section` of `attempt` holds, where they differ, and
/// ends the claim of a worker that has sent the earlier ones.
pub(crate) async fn replace_results(
    transaction: &mut Transaction,
    attempt: AttemptId,
    section: &Identifier,
    item_results: &Value,
) -> Result<(), sqlx::Error> {
    let replaced = sqlx::query(
        "UPDATE cat_engine_calls SET item_results = $3, claimed_until = NULL
         WHERE attempt_id = $1 AND section = $2 AND operation = 'submit_results'
             AND item_results IS DISTINCT FROM $3",
    )
    .bind(attempt)
    .bind(section.as_str())
    .bind(item_results)
    .execute(&mut **transaction)
    .await?;
    if replaced.rows_affected() > 0 {
        transaction.wake_worker_after_commit();
    }
    Ok(())
}

/// Whether an engine is owed a last report of an attempt of `delivery`, which
/// has no open attempt.
pub(crate) async fn has_last_report(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM cat_engine_calls
                        WHERE delivery_id = $1 AND attempt_id IS NOT NULL)",
    )
    .bind(delivery)
    .fetch_one(&mut **transaction)
    .await
}

/// Deletes the last reports of the attempts of `delivery`.
pub(crate) async fn delete_last_reports(
    transaction: &mut Transaction,
    delivery: DeliveryId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM cat_engine_calls
         WHERE delivery_id = $1 AND attempt_id IS NOT NULL AND NOT awaited",
    )
    .bind(delivery)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// `sections` as a statement binds them.
pub(crate) fn names_of(sections: Option<&[Identifier]>) -> Option<Vec<&str>> {
    sections.map(|sections| sections.iter().map(Identifier::as_str).collect())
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
              attempt_id, section, awaited, engine_session, session_state, item_results, due_at,
              claimed_until)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, now(),
                 now() + $14)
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
    .bind(call.awaited)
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
/// at `first_failed_at`, and failed again at `now`, is sent again with
/// `patience`: 1 second after the first failure, then after twice the previous
/// wait, up to the longest (`specs/kernel/adaptive-delivery` "Engine
/// failures"), but no later than the end of the period, when it is sent a last
/// time; `None` once the period has ended.
fn next_try(
    first_failed_at: Option<OffsetDateTime>,
    failures: i32,
    now: OffsetDateTime,
    patience: Patience,
) -> Option<OffsetDateTime> {
    let retry_ends = first_failed_at.unwrap_or(now) + patience.period;
    let wait = 2_i32
        .checked_pow(failures.unsigned_abs())
        .map_or(patience.longest_wait, |factor| FIRST_WAIT * factor)
        .min(patience.longest_wait);
    (now < retry_ends).then(|| (now + wait).min(retry_ends))
}

/// A call as its worker sends it.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Call {
    pub(crate) operation: Operation,
    #[sqlx(rename = "delivery_id", try_from = "Uuid")]
    pub(crate) delivery: DeliveryId,
    #[sqlx(flatten)]
    pub(crate) access: EngineAccess,
    /// The attempt that awaits a stage from the call, or whose last report of
    /// a section it is, and the QTI identifier of the adaptive section, as
    /// stored.
    pub(crate) attempt_id: Option<Uuid>,
    pub(crate) section: Option<String>,
    /// Whether the attempt awaits a stage from it.
    pub(crate) awaited: bool,
    pub(crate) engine_session: Option<String>,
    pub(crate) session_state: Option<String>,
    pub(crate) item_results: Option<Value>,
    /// How many times in a row it has failed, and when it first failed, later
    /// by the outages since, which the retry period leaves out.
    pub(crate) failures: i32,
    pub(crate) first_failed_at: Option<OffsetDateTime>,
}

impl Call {
    /// The attempt that the call asks for a stage for, or reports of.
    pub(crate) fn attempt(&self) -> Option<AttemptId> {
        self.attempt_id.map(AttemptId::from)
    }

    /// When the call, which failed again at `now`, is sent again, if it is, as
    /// [`next_try`] says; `is_refused` is whether the engine refuses the call
    /// itself.
    pub(crate) fn next_try(&self, now: OffsetDateTime, is_refused: bool) -> Option<OffsetDateTime> {
        let is_last_report = self.attempt_id.is_some() && !self.awaited;
        let patience = if is_last_report && !is_refused {
            Patience::LONG
        } else {
            Patience::SHORT
        };
        next_try(self.first_failed_at, self.failures, now, patience)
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
                c.engine_section, c.attempt_id, c.section, c.awaited, c.engine_session,
                c.session_state, c.item_results, c.failures,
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
        for patience in [Patience::SHORT, Patience::LONG] {
            let Patience {
                period,
                longest_wait,
            } = patience;
            assert_eq!(
                next_try(None, 0, first, patience),
                Some(first + FIRST_WAIT),
                "the first failure starts the period"
            );
            let next = |failures, now| next_try(Some(first), failures, now, patience);
            assert_eq!(next(3, first), Some(first + time::Duration::seconds(8)));
            assert_eq!(next(20, first), Some(first + longest_wait));
            assert_eq!(next(40, first), Some(first + longest_wait));
            let late = first + period - time::Duration::seconds(10);
            assert_eq!(
                next(20, late),
                Some(first + period),
                "the last try falls at the end of the period"
            );
            assert_eq!(next(21, first + period), None);
        }
    }
}
