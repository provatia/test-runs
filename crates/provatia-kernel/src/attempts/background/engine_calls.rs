//! The worker of the calls to CAT engines that `crate::cat_engines::calls`
//! queues. A [`Worker`](crate::queue::Worker) of any instance claims a call
//! once it is due, sends it, and then applies the answer to the attempt that
//! awaits it, in a transaction of the call's tenant, sending the calls of
//! different engines at once. A worker that stops between sending a call and
//! recording its answer leaves the call to be sent again, with what it sent
//! the first time; a call that fails is sent again after a wait, for its
//! retry period.

use std::sync::Arc;

use provatia_service::log;
use reqwest::Url;
use serde_json::json;
use thiserror::Error;
use time::OffsetDateTime;

use crate::api::problem::ApiError;
use crate::attempts::accommodations;
use crate::attempts::session::{AttemptSession, Restore};
use crate::attempts::stages::{self, Answer, Applied};
use crate::cat_engines::calls::{self, Call, NewCall, Operation};
use crate::cat_engines::{
    Authorized, CatEngines, CredentialKeys, Credentials, CredentialsOpenError, EngineCallError,
    EngineCallFailure,
};
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction, read_time, tenant_transaction};
use crate::id::{AttemptId, TenantId};
use crate::queue::{Lease, ProcessingFailure, Queue, QueueTable};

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
    /// authorizes it, and returns the answer. One that creates a session
    /// sends `pnp_document`, that of the attempt, if it has one.
    async fn ask(
        &self,
        authorized: &Authorized<'_>,
        (call, pnp_document): (&Call, Option<&str>),
    ) -> Result<Answer, EngineCallError> {
        let section = &call.access.engine_section;
        let (Some(session), Some(item_results)) = (&call.engine_session, &call.item_results) else {
            let created = self
                .engines
                .create_session(authorized, section, pnp_document)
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
    /// [`Self::ask`] does, and applies the stage the engine answers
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
        (call, pnp_document, authorized): (&Call, Option<&str>, &Authorized<'_>),
        (attempt, section): (AttemptId, &str),
    ) -> Result<(), ProcessingFailure> {
        let answer = match self.ask(authorized, (call, pnp_document)).await {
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
    /// give, and a last time at the end of its retry period; a call still
    /// failing then is not sent again: the adaptive section whose stage an
    /// attempt awaits from it ends, and a last report or an ending call is
    /// given up and logged as an `error`. Only while the lease still holds the
    /// call does an attempt's trail record the failure of the call it awaits a
    /// stage from.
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
        // change to the attempt that deletes its call locks them, and what is
        // due is applied, so that its trail stays in the order of time.
        if let Some((attempt, _)) = stage {
            let restore = Restore::Current;
            match AttemptSession::lock(
                &mut transaction,
                &self.cache,
                lease.tenant,
                attempt,
                restore,
            )
            .await
            {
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
        // The attempt may have left the section while the call was sent, which
        // then failed for the first time as its last report.
        let Some(queued) = calls::load(&mut transaction, lease.row).await? else {
            transaction.commit().await?;
            return Ok(());
        };
        let now = read_time(&mut transaction).await?;
        let is_refused = matches!(failure, CallError::Call(error) if error.is_refusal());
        let next = queued.next_try(now, is_refused);
        let held = match next {
            Some(due) => {
                calls::requeue(&mut transaction, lease, (&queued, is_refused), (now, due)).await?
            }
            None => lease.delete(&mut transaction).await?,
        };
        if held {
            let of = (lease.tenant, call.delivery);
            let followed = match stage {
                Some(stage) if queued.awaited => {
                    self.record_failure(&mut transaction, of.0, stage, (now, next.is_none()))
                        .await
                }
                Some(stage) if next.is_none() => {
                    stages::give_up_report(&mut transaction, of, stage).await
                }
                _ => Ok(()),
            };
            if followed.is_err() {
                return Err(ProcessingFailure::Attempt);
            }
            if next.is_none() && !queued.awaited {
                log::error(
                    "a call to a CAT engine failed for its retry period, and is no longer sent",
                    [
                        ("engine", json!(call.access.engine)),
                        ("call", json!(call.operation.name())),
                        ("tenant", json!(lease.tenant)),
                        ("delivery", json!(call.delivery)),
                        ("attempt", json!(call.attempt())),
                        ("engine_section", json!(call.access.engine_section)),
                        ("engine_session", json!(call.engine_session)),
                        ("error", json!(log::chain(failure))),
                    ],
                );
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Records on the trail of an attempt of `tenant` that the call it awaits
    /// the stage `stage` from failed at `now`, and ends the section where the
    /// call `is_given_up`.
    async fn record_failure(
        &self,
        transaction: &mut Transaction,
        tenant: TenantId,
        stage: (AttemptId, &str),
        (now, is_given_up): (OffsetDateTime, bool),
    ) -> Result<(), ApiError> {
        stages::record_failure(transaction, stage, now).await?;
        if is_given_up {
            stages::cut_short(transaction, (&self.cache, tenant), stage).await?;
        }
        Ok(())
    }
}

impl Queue for CatEngineCalls {
    const TABLE: QueueTable = calls::QUEUE;
    const WOKEN: bool = true;

    /// Sends the claimed call and records its answer, in a transaction that
    /// ends the call while the lease still holds it: a stage, or the answer to
    /// a last report, is applied to its attempt, and an ending call accepted
    /// ends. The lease is extended before the access token is found, and again
    /// before the call is sent, since the call takes up to 40 seconds, and so
    /// does the request for a token where none is held. A call that an attempt
    /// awaits a stage from and that cannot be prepared changes nothing: it is
    /// the kernel's failure, logged as the queue logs every failure of a row,
    /// and the attempt waits until the call can be sent. Any other, for which
    /// no candidate waits, then fails as one that its engine does not answer
    /// does, so that a last report is sent once the kernel can prepare it.
    async fn process(
        &self,
        database: &Database,
        lease: &mut Lease,
    ) -> Result<(), ProcessingFailure> {
        let mut transaction = tenant_transaction(database, lease.tenant).await?;
        let Some(mut call) = calls::load(&mut transaction, lease.row).await? else {
            // Another worker ended the call once this lease ended.
            return Ok(());
        };
        let pnp_document = match call.attempt() {
            Some(attempt) if call.operation == Operation::CreateSession => {
                accommodations::load_pnp_document(&mut transaction, attempt).await?
            }
            _ => None,
        };
        transaction.commit().await?;
        if !lease.extend(database).await? {
            return Ok(());
        }
        let (engine, credentials) = match self.prepare(lease.tenant, &mut call) {
            Ok(prepared) => prepared,
            Err(error) if !call.awaited => {
                let failure = CallError::Preparation(error);
                return self.fail(database, lease, &call, (&failure, None)).await;
            }
            Err(error) => return Err(ProcessingFailure::Preparation(error.into())),
        };
        let authorized = match self.engines.authorize(&engine, &credentials).await {
            Ok(authorized) => authorized,
            Err(error) => {
                let failure = CallError::Call(error);
                return self.fail(database, lease, &call, (&failure, None)).await;
            }
        };
        if !lease.extend(database).await? {
            return Ok(());
        }
        if let (Some(attempt), Some(section)) = (call.attempt(), call.section.as_deref()) {
            return self
                .process_stage(
                    database,
                    lease,
                    (&call, pnp_document.as_deref(), &authorized),
                    (attempt, section),
                )
                .await;
        }
        match self.end(&authorized, &call).await {
            Ok(()) => {
                let mut transaction = tenant_transaction(database, lease.tenant).await?;
                if lease.delete(&mut transaction).await? {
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
    /// The call was not sent, since the kernel cannot prepare it.
    #[error(transparent)]
    Preparation(CallPreparationError),
    /// The call failed, or its answer is not one the kernel reads.
    #[error("the call to the CAT engine failed")]
    Call(#[source] EngineCallError),
    /// The engine answered with a stage the attempt cannot take, for the
    /// reason given.
    #[error("the CAT engine answered with a stage the attempt cannot take: {0}")]
    Unacceptable(String),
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
            calls::insert(
                transaction,
                tenant,
                NewCall::end_session(call.delivery, &call.access, &session),
            )
            .await
        }
        None => Ok(()),
    }
}
