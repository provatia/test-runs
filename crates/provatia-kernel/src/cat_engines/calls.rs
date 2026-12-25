//! The queue of calls to CAT engines: the call each attempt awaits a stage
//! from, Create Session when it enters an adaptive section and Submit
//! Results when a stage is exhausted, and the calls that end what receives
//! no further results, End Session and End Section. A
//! [`Worker`](crate::queue::Worker) of any instance claims a call once it
//! is due, sends it, and then records the answer in a transaction of the
//! call's tenant, sending the calls of different engines at once. A worker
//! that stops between sending a call and recording its answer leaves the
//! call to be sent again, with what it sent the first time; a call that
//! fails is sent again after a wait, for the retry period.

use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_service::log;
use reqwest::Url;
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use super::credentials::CredentialsOpenError;
use super::sections::EngineAccess;
use super::{
    Authorized, CatEngines, CredentialKeys, Credentials, EngineCallError, EngineCallFailure,
};
use crate::attempts::stages::{self, Answer, Applied};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, read_time, tenant_transaction};
use crate::id::{AttemptId, DeliveryId, TenantId};
use crate::queue::{LEASE, Lease, PartitionedQueue, ProcessingFailure, Queue};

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

/// Extends a call's lease, as [`Lease::extend`] states.
const EXTEND: &str = "UPDATE cat_engine_calls SET claimed_until = now() + $3
                      WHERE call_id = $1 AND claimed_until = $2 RETURNING claimed_until";

/// The call queue of a database, whose calls are sent with a client of CAT
/// engines and credentials opened with a key, and whose answers are applied
/// to attempts restored with the content of a cache.
#[derive(Debug)]
pub(crate) struct CatEngineCalls {
    pub(crate) cache: Arc<ContentCache>,
    pub(crate) engines: Arc<CatEngines>,
    pub(crate) keys: Option<CredentialKeys>,
}

impl CatEngineCalls {
    /// The engine and the credentials `call`, of `tenant`, is sent with. It
    /// then holds them sealed under the first key, for the End Session that
    /// may be queued with them after the call's own row was sealed again.
    ///
    /// # Errors
    ///
    /// Returns that no credential key is configured, that the call's
    /// credentials do not open with it, or that its engine reference is not
    /// a URL.
    fn prepare(
        &self,
        tenant: TenantId,
        call: &mut Call,
    ) -> Result<(Url, Credentials), CallPreparationError> {
        let keys = self
            .keys
            .as_ref()
            .ok_or(CallPreparationError::NoCredentialKey)?;
        let context = (tenant, call.delivery, call.access.engine.as_str());
        let credentials = keys
            .open(&call.access.credentials, context)
            .map_err(CallPreparationError::Credentials)?;
        call.access.credentials = keys.seal(&credentials, context);
        let engine =
            Url::parse(&call.access.engine).map_err(|_| CallPreparationError::EngineReference)?;
        Ok((engine, credentials))
    }

    /// Sends `call`, a call that asks for a stage, as `authorized`
    /// authorizes it, and returns the answer.
    async fn ask(
        &self,
        authorized: &Authorized<'_>,
        call: &Call,
    ) -> Result<Answer, EngineCallError> {
        let section = &call.access.engine_section;
        let (Some(session), Some(item_results)) = (&call.engine_session, &call.item_results) else {
            let created = self
                .engines
                .create_session(authorized, section, call.pnp_document.as_deref())
                .await?;
            return Ok(Answer {
                engine_session: created.session.as_str().to_owned(),
                stage: created.stage,
                created: true,
            });
        };
        let stage = self
            .engines
            .submit_results(
                authorized,
                (section, session),
                item_results,
                call.session_state.as_deref(),
            )
            .await?;
        Ok(Answer {
            engine_session: session.clone(),
            stage,
            created: false,
        })
    }

    /// Sends `call`, an ending call, as `authorized` authorizes it.
    async fn end(&self, authorized: &Authorized<'_>, call: &Call) -> Result<(), EngineCallError> {
        let section = &call.access.engine_section;
        match &call.engine_session {
            Some(session) => {
                self.engines
                    .end_session(authorized, (section, session))
                    .await
            }
            None => self.engines.end_section(authorized, section).await,
        }
    }

    /// Sends `call`, which `lease` holds, a call that asks for a stage, as
    /// `authorized` authorizes it, and applies the stage the engine answers
    /// to the attempt. An engine session the call created that the attempt
    /// does not hold, and that the engine did not end with a stage of no
    /// items, is ended with End Session: one whose answer the attempt
    /// cannot take, one created for an attempt that no longer awaits the
    /// stage, and one whose call another claim took. A failure is recorded
    /// as [`Self::fail`] states.
    async fn process_stage(
        &self,
        database: &Database,
        lease: &Lease,
        (call, authorized): (&Call, &Authorized<'_>),
        (attempt, section): (AttemptId, &str),
    ) -> Result<(), ProcessingFailure> {
        let answer = match self.ask(authorized, call).await {
            Ok(answer) => answer,
            Err(error) => {
                let created = match &error.failure {
                    EngineCallFailure::Session { session, .. } => Some(session.as_str().to_owned()),
                    _ => None,
                };
                return self
                    .fail(database, lease, call, (&CallError::Call(error), created))
                    .await;
            }
        };
        let created = (answer.created && !answer.stage.items.is_empty())
            .then(|| answer.engine_session.clone());
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        let applied = stages::apply(
            &mut transaction,
            &self.cache,
            lease,
            (attempt, section),
            answer,
        )
        .await;
        let reason = match applied {
            Ok(Applied::Taken) => {
                transaction.commit().await?;
                return Ok(());
            }
            Ok(Applied::Unused) => {
                end_unused(&mut transaction, lease.tenant, call, created).await?;
                transaction.commit().await?;
                return Ok(());
            }
            Ok(Applied::Unacceptable(reason)) => reason,
            // A client asked for the attempt's removal since the call was
            // queued, which removes the call with it; or the attempt cannot
            // be restored, whose problem was logged, with its cause, when it
            // was made, and whose call is sent again once its claim ends.
            Err(problem) => {
                drop(transaction);
                let mut transaction = tenant_transaction(database, lease.tenant).await?;
                end_unused(&mut transaction, lease.tenant, call, created).await?;
                transaction.commit().await?;
                return if problem.is_not_found() {
                    Ok(())
                } else {
                    Err(ProcessingFailure::Attempt)
                };
            }
        };
        drop(transaction);
        let failure = CallError::Unacceptable(reason);
        self.fail(database, lease, call, (&failure, created)).await
    }

    /// Records that `call`, which `lease` holds, failed with `failure`,
    /// which is logged as a `warning`, and ends with End Session `created`,
    /// the engine session the call created, if it did, which no attempt
    /// holds. The call is due again after the wait its failures in a row
    /// give, and a last time at the end of the retry period; a call still
    /// failing then is not sent again: the adaptive section whose stage it
    /// was ends, and an ending call is given up and logged as an `error`.
    /// Only while the lease still holds the call does an attempt's trail
    /// record the failure of the call it awaits a stage from.
    async fn fail(
        &self,
        database: &Database,
        lease: &Lease,
        call: &Call,
        (failure, created): (&CallError, Option<String>),
    ) -> Result<(), ProcessingFailure> {
        log::warning(
            "a call to a CAT engine failed",
            [
                ("engine", json!(call.access.engine)),
                ("call", json!(call.operation.name())),
                ("attempt", json!(call.attempt())),
                ("error", json!(log::chain(failure))),
            ],
        );
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        end_unused(&mut transaction, lease.tenant, call, created).await?;
        let stage = call.attempt().zip(call.section.as_deref());
        // The attempt's record is locked before the call's row, as every
        // change to the attempt that deletes its call locks them.
        if let Some((attempt, _)) = stage {
            match stages::lock_record(&mut transaction, attempt).await {
                Ok(_) => {}
                // A client asked for the attempt's removal, which removed
                // the call with it.
                Err(problem) if problem.is_not_found() => {
                    transaction.commit().await?;
                    return Ok(());
                }
                Err(_) => return Err(ProcessingFailure::Attempt),
            }
        }
        let now = read_time(&mut transaction).await?;
        let next = next_try(call.first_failed_at, call.failures, now);
        let held = match next {
            Some(due) => requeue(&mut transaction, lease, call, (now, due)).await?,
            None => delete_claimed(&mut transaction, lease).await?,
        };
        if held {
            match stage {
                Some((attempt, section)) => {
                    let recorded =
                        stages::record_failure(&mut transaction, (attempt, section), now).await;
                    let cut = match recorded {
                        Ok(()) if next.is_none() => {
                            stages::cut_short(
                                &mut transaction,
                                (&self.cache, lease.tenant),
                                (attempt, section),
                            )
                            .await
                        }
                        other => other,
                    };
                    if cut.is_err() {
                        return Err(ProcessingFailure::Attempt);
                    }
                }
                None if next.is_none() => log::error(
                    "a CAT engine did not accept an ending call for its retry period, which is no longer sent",
                    [
                        ("engine", json!(call.access.engine)),
                        ("call", json!(call.operation.name())),
                    ],
                ),
                None => {}
            }
        }
        transaction.commit().await?;
        Ok(())
    }
}

impl Queue for CatEngineCalls {
    const NAME: &'static str = "cat_engine_calls";

    const CLAIM: &'static str = "SELECT tenant_id, call_id, claimed_until, engine
                                 FROM provatia_claim_cat_engine_call(now(), $1, $2)";

    const RELEASE: &'static str = "UPDATE cat_engine_calls SET claimed_until = NULL
                                   WHERE call_id = $1 AND claimed_until = $2";

    const FAIL: &'static str = "UPDATE cat_engine_calls
                                SET processing_failures = processing_failures + 1,
                                    claimed_until = now()
                                        + least($3 * power(2, least(processing_failures, 30)), $4)
                                WHERE call_id = $1 AND claimed_until = $2
                                RETURNING processing_failures";

    /// Sends the claimed call and records its answer, in a transaction that
    /// ends the call while the lease still holds it: a stage is applied to
    /// the attempt that awaits it, and an ending call accepted ends. The
    /// lease is extended before the access token is asked for, and again
    /// before the call is sent, since each takes up to 40 seconds. A call
    /// that cannot be prepared changes nothing: it is the kernel's failure,
    /// logged as the queue logs every failure of a row, and the call is
    /// sent once the claim ends.
    async fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<(), ProcessingFailure> {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        let Some(mut call) = load(&mut transaction, lease.row).await? else {
            // Another worker ended the call once this lease ended.
            return Ok(());
        };
        transaction.commit().await?;
        if !lease.extend(database, EXTEND).await? {
            return Ok(());
        }
        let (engine, credentials) = self
            .prepare(lease.tenant, &mut call)
            .map_err(|error| ProcessingFailure::Preparation(error.into()))?;
        let authorized = match self.engines.authorize(&engine, &credentials).await {
            Ok(authorized) => authorized,
            Err(error) => {
                let failure = CallError::Call(error);
                return self.fail(database, lease, &call, (&failure, None)).await;
            }
        };
        if !lease.extend(database, EXTEND).await? {
            return Ok(());
        }
        if let (Some(attempt), Some(section)) = (call.attempt(), call.section.as_deref()) {
            return self
                .process_stage(database, lease, (&call, &authorized), (attempt, section))
                .await;
        }
        match self.end(&authorized, &call).await {
            Ok(()) => {
                let mut transaction = tenant_transaction(database, lease.tenant).await?;
                if delete_claimed(&mut transaction, lease).await? {
                    transaction.commit().await?;
                }
                Ok(())
            }
            Err(error) => {
                let failure = CallError::Call(error);
                self.fail(database, lease, &call, (&failure, None)).await
            }
        }
    }
}

impl PartitionedQueue for CatEngineCalls {
    /// A chosen value: each call holds a connection to its engine, and a
    /// database connection only to load and record it.
    const AT_ONCE: usize = 64;

    /// A chosen value: an engine that never answers holds 8 calls of a
    /// worker for their 40 seconds, and the other 56 go to other engines.
    const PER_KEY: usize = 8;
}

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

/// A call to a CAT engine that the kernel cannot prepare, which its own
/// configuration or stored data causes.
#[derive(Debug, Error)]
pub(crate) enum CallPreparationError {
    /// No credential key is configured, which the call's credentials are
    /// sealed with.
    #[error("a call to a CAT engine cannot be sent, since no credential key is configured")]
    NoCredentialKey,
    /// The call's credentials do not open with the credential key.
    #[error("a call to a CAT engine cannot be sent, since its credentials do not open")]
    Credentials(#[source] CredentialsOpenError),
    /// The call's engine reference, a URL when it was stored, is not one.
    #[error(
        "a call to a CAT engine cannot be sent, since its stored engine reference is not a URL"
    )]
    EngineReference,
}

/// A call to a CAT engine that brought nothing the kernel can take.
#[derive(Debug, Error)]
pub(crate) enum CallError {
    /// The call failed, or its answer is not one the kernel reads.
    #[error("the call to the CAT engine failed")]
    Call(#[source] EngineCallError),
    /// The engine answered with a stage the attempt cannot take, for the
    /// reason given.
    #[error("the CAT engine answered with a stage the attempt cannot take: {0}")]
    Unacceptable(String),
}

/// Queues `call`, of `tenant`, due at once, in the transaction of the
/// change that calls for it.
pub(crate) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    call: NewCall<'_>,
) -> Result<(), sqlx::Error> {
    insert_with_claim(transaction, tenant, call, None).await?;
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
    Ok(Lease::of(tenant, row, held))
}

/// Extends `lease`, on a call [`insert_claimed`] queued, on `database`;
/// whether it still held the call.
pub(crate) async fn extend(database: &Database, lease: &mut Lease) -> Result<bool, sqlx::Error> {
    lease.extend(database, EXTEND).await
}

/// Lets go of the call `lease` holds, which a worker then sends, if the
/// lease still holds it; whether it did.
pub(crate) async fn release(
    transaction: &mut Transaction,
    lease: &Lease,
) -> Result<bool, sqlx::Error> {
    let released = sqlx::query(
        "UPDATE cat_engine_calls SET claimed_until = NULL WHERE call_id = $1 AND claimed_until = $2",
    )
    .bind(lease.row)
    .bind(lease.held())
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    Ok(released == 1)
}

/// Ends the call `lease` holds, whose answer its worker records in
/// `transaction`; whether the lease still held it.
pub(crate) async fn delete_claimed(
    transaction: &mut Transaction,
    lease: &Lease,
) -> Result<bool, sqlx::Error> {
    let deleted =
        sqlx::query("DELETE FROM cat_engine_calls WHERE call_id = $1 AND claimed_until = $2")
            .bind(lease.row)
            .bind(lease.held())
            .execute(&mut **transaction)
            .await?
            .rows_affected();
    Ok(deleted == 1)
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

/// Queues End Session, of `tenant`, for `created`, the engine session
/// `call` created, if it did, which its attempt does not hold.
async fn end_unused(
    transaction: &mut Transaction,
    tenant: TenantId,
    call: &Call,
    created: Option<String>,
) -> Result<(), sqlx::Error> {
    match created {
        Some(session) => {
            insert(
                transaction,
                tenant,
                NewCall::end_session(call.delivery, &call.access, &session),
            )
            .await
        }
        None => Ok(()),
    }
}

/// Makes the call `lease` holds, which failed at `now`, due again at
/// `due`, counting the failure, if the lease still holds it; whether it
/// did.
async fn requeue(
    transaction: &mut Transaction,
    lease: &Lease,
    call: &Call,
    (now, due): (OffsetDateTime, OffsetDateTime),
) -> Result<bool, sqlx::Error> {
    let requeued = sqlx::query(
        "UPDATE cat_engine_calls
         SET failures = $3, first_failed_at = coalesce(first_failed_at, $4), due_at = $5,
             claimed_until = NULL, processing_failures = 0
         WHERE call_id = $1 AND claimed_until = $2",
    )
    .bind(lease.row)
    .bind(lease.held())
    .bind(call.failures.saturating_add(1))
    .bind(now)
    .bind(due)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    Ok(requeued == 1)
}

/// What a call asks of its engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum Operation {
    CreateSession,
    SubmitResults,
    EndSession,
    EndSection,
}

impl Operation {
    /// The call's name in the binding's implementation guide, as a log
    /// names it.
    fn name(self) -> &'static str {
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
fn next_try(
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
struct Call {
    operation: Operation,
    #[sqlx(rename = "delivery_id", try_from = "Uuid")]
    delivery: DeliveryId,
    #[sqlx(flatten)]
    access: EngineAccess,
    /// The attempt that awaits a stage from the call, and the QTI identifier
    /// of the adaptive section, as stored.
    attempt_id: Option<Uuid>,
    section: Option<String>,
    engine_session: Option<String>,
    session_state: Option<String>,
    item_results: Option<Value>,
    /// The attempt's PNP document, which Create Session sends.
    pnp_document: Option<String>,
    /// How many times in a row it has failed, and when it first failed.
    failures: i32,
    first_failed_at: Option<OffsetDateTime>,
}

impl Call {
    /// The attempt that awaits a stage from the call.
    fn attempt(&self) -> Option<AttemptId> {
        self.attempt_id.map(AttemptId::from)
    }
}

/// The call `call`, if it is still queued.
async fn load(transaction: &mut Transaction, call: Uuid) -> Result<Option<Call>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.operation, c.delivery_id, c.engine, c.credentials, c.engine_section, c.attempt_id,
                c.section, c.engine_session, c.session_state, c.item_results, a.pnp_document,
                c.failures, c.first_failed_at
         FROM cat_engine_calls c
             LEFT JOIN attempts a ON a.tenant_id = c.tenant_id AND a.attempt_id = c.attempt_id
         WHERE c.call_id = $1",
    )
    .bind(call)
    .fetch_optional(&mut **transaction)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kernel/adaptive-delivery#Retries during an outage
    #[test]
    fn a_call_is_sent_again_after_waits_doubling_from_1_second_up_to_30() {
        let waits: Vec<i64> = (1..=8)
            .map(|failures| wait(failures).whole_seconds())
            .collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30, 30]);
        assert_eq!(wait(i32::MAX), MAX_WAIT);
    }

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
