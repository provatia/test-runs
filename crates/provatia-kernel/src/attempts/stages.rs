//! An attempt's adaptive sections: the call to a CAT engine queued when the
//! attempt comes to await a stage, the stage an engine answers applied to
//! the attempt, the engine session the attempt holds in each section, and
//! End Session queued once the session receives no further results.

use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_qti_runtime::{StageOutcomes, StageRequest};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::completion;
use super::session::{AttemptSession, Restore};
use super::trail::{self, Action, TrailKind};
use crate::api::problem::ApiError;
use crate::cat_engines::calls::{self, NewCall};
use crate::cat_engines::sections::{self, EngineAccess};
use crate::cat_engines::{Stage, outcome_values};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::events::EventActor;
use crate::id::{AttemptId, DeliveryId, TenantId};
use crate::queue::Lease;
use crate::timestamps::timestamp;

/// Queues, for the attempt `attempt` of `delivery` of `tenant`, which has
/// come to await the stage `request` asks for, the call to the section's
/// engine: Submit Results to the engine session the attempt holds in the
/// section, with the item results `item_results` gives, or else Create
/// Session.
pub(super) async fn request(
    transaction: &mut Transaction,
    (tenant, attempt, delivery): (TenantId, AttemptId, DeliveryId),
    request: &StageRequest,
    item_results: impl FnOnce() -> Option<serde_json::Value>,
) -> Result<(), ApiError> {
    let section = &request.section;
    let access = sections::access(transaction, delivery, section)
        .await?
        .ok_or_else(|| {
            ApiError::unusable_stored("delivery", "an adaptive section of its test is not stored")
        })?;
    let held: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT engine_session, session_state FROM attempt_engine_sessions
         WHERE attempt_id = $1 AND section = $2",
    )
    .bind(attempt.uuid())
    .bind(section.as_str())
    .fetch_optional(&mut **transaction)
    .await?;
    let ids = (attempt, delivery);
    let Some((engine_session, session_state)) = held else {
        let call = NewCall::create_session(ids, section, &access);
        calls::insert(transaction, tenant, call).await?;
        return Ok(());
    };
    let item_results = item_results().ok_or_else(|| {
        ApiError::internal(
            "the item results of a stage cannot be reported",
            [("attempt", json!(attempt))],
        )
    })?;
    let call = NewCall::submit_results(
        ids,
        (section, &access),
        (&engine_session, session_state.as_deref()),
        &item_results,
    );
    calls::insert(transaction, tenant, call).await?;
    Ok(())
}

/// What an engine answered to a call for a stage.
#[derive(Debug)]
pub(crate) struct Answer {
    /// The engine session the stage is of.
    pub(crate) engine_session: String,
    pub(crate) stage: Stage,
    /// Whether the call created the engine session: Create Session.
    pub(crate) created: bool,
}

/// What became of a stage an engine answered.
#[derive(Debug)]
pub(crate) enum Applied {
    /// The attempt took it, which ended the call.
    Taken,
    /// The attempt no longer awaited it, which ended the call, or another
    /// claim took the call: the answer's engine session is not the
    /// attempt's.
    Unused,
    /// The section cannot take it, for the reason given: the call stays, to
    /// be sent again.
    Unacceptable(String),
}

/// Applies `answer`, the engine session and the stage an engine answered
/// to the call `lease` holds, which the attempt `attempt` awaits a stage of
/// the adaptive section `section` from: the stage's items join the plan
/// where the section's next stage goes, the engine's outcomes join those of
/// the test and its items, the attempt holds the engine session with the
/// session state the engine returned, and the trail records the stage, as
/// the kernel, in `transaction`, which ends the call. An answer that comes
/// once the attempt no longer awaits the stage, or after another claim took
/// the call, changes nothing. A stage the section cannot take, with an item
/// it does not reference, or a value that does not fit its declaration or
/// is not in the binding's form, changes nothing and is reported so.
pub(crate) async fn apply(
    transaction: &mut Transaction,
    cache: &Arc<ContentCache>,
    lease: &Lease,
    (attempt, section): (AttemptId, &str),
    answer: Answer,
) -> Result<Applied, ApiError> {
    let Answer {
        engine_session,
        stage,
        ..
    } = answer;
    let section: Identifier = section.parse().map_err(|_| {
        ApiError::unusable_stored("CAT engine call", "a section is not an identifier")
    })?;
    let section = &section;
    let mut attempt =
        AttemptSession::lock(transaction, cache, lease.tenant, attempt, Restore::All).await?;
    let now = attempt.record.now;
    let awaited = attempt
        .session
        .stage_request(&attempt.record.content)
        .is_some_and(|request| request.section == *section);
    if !awaited {
        calls::delete_claimed(transaction, lease).await?;
        return Ok(Applied::Unused);
    }
    let Some(outcomes) = stage_outcomes(&stage) else {
        return Ok(unacceptable(
            "an outcome variable is not in the binding's form",
        ));
    };
    let Ok(items) = stage
        .items
        .iter()
        .map(|item| item.parse())
        .collect::<Result<Vec<Identifier>, _>>()
    else {
        return Ok(unacceptable("an item identifier is not an identifier"));
    };
    // The stage's items are pinned as the attempt's plan pins its items,
    // with the replacements of the rescorings up to the latest when it
    // started.
    let content = Arc::clone(&attempt.record.content);
    let presented = attempt.presented();
    let before = attempt.item_sessions();
    if let Err(rejection) = attempt.session.stage(
        &attempt.record.content,
        timestamp(now),
        section,
        &items,
        outcomes,
    ) {
        return Ok(unacceptable(&rejection.to_string()));
    }
    if !calls::delete_claimed(transaction, lease).await? {
        return Ok(Applied::Unused);
    }
    attempt.insert_stage(transaction, content.pins()).await?;
    if stage.items.is_empty() {
        // A stage of no items ends the engine session, which receives no
        // further request, End Session included (CAT 1.0 implementation
        // guide, section 4.2; interpretation INT-070).
        sqlx::query("DELETE FROM attempt_engine_sessions WHERE attempt_id = $1 AND section = $2")
            .bind(attempt.record.id.uuid())
            .bind(section.as_str())
            .execute(&mut **transaction)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO attempt_engine_sessions (tenant_id, attempt_id, section, engine_session, session_state)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (tenant_id, attempt_id, section)
             DO UPDATE SET engine_session = excluded.engine_session, session_state = excluded.session_state",
        )
        .bind(lease.tenant.uuid())
        .bind(attempt.record.id.uuid())
        .bind(section.as_str())
        .bind(&engine_session)
        .bind(&stage.session_state)
        .execute(&mut **transaction)
        .await?;
    }
    attempt
        .append_to_trail(
            transaction,
            Action::of(TrailKind::AdaptiveStageReceived, EventActor::Kernel, now)
                .on_unit(section, None),
        )
        .await?;
    attempt.record.end_wait();
    // A stage of no items ends the section, and the test when nothing follows.
    let change = (presented.as_slice(), &before);
    completion::write(transaction, &mut attempt, EventActor::Kernel, change).await?;
    Ok(Applied::Taken)
}

/// Ends the adaptive section `section` of the attempt `attempt` of `tenant`,
/// whose call failed for the whole retry period, with content from `cache`, as
/// the kernel in `transaction`, which ended the call: the section keeps the
/// items it presented, the attempt records that the section was cut short and
/// goes on with what follows it, or does so once resumed when it is suspended,
/// and is completed when nothing does, and the engine session the attempt holds
/// in the section is ended. An attempt that no longer awaits the stage changes
/// nothing.
pub(crate) async fn cut_short(
    transaction: &mut Transaction,
    (cache, tenant): (&Arc<ContentCache>, TenantId),
    (attempt, section): (AttemptId, &str),
) -> Result<(), ApiError> {
    let section: Identifier = section.parse().map_err(|_| {
        ApiError::unusable_stored("CAT engine call", "a section is not an identifier")
    })?;
    let mut attempt =
        AttemptSession::lock(transaction, cache, tenant, attempt, Restore::All).await?;
    let awaited = attempt
        .session
        .stage_request(&attempt.record.content)
        .is_some_and(|request| request.section == section);
    if !awaited {
        return Ok(());
    }
    let presented = attempt.presented();
    let before = attempt.item_sessions();
    attempt
        .session
        .no_stage(
            &attempt.record.content,
            timestamp(attempt.record.now),
            &section,
        )
        .map_err(|rejection| {
            ApiError::internal(
                "an adaptive section cannot be cut short",
                [("reason", json!(provatia_service::log::chain(&rejection)))],
            )
        })?;
    attempt.record.sections_cut_short.push(section);
    attempt.record.end_wait();
    let change = (presented.as_slice(), &before);
    completion::write(transaction, &mut attempt, EventActor::Kernel, change).await
}

/// Locks the record of the attempt `attempt` in `transaction`, and returns
/// its tenant.
///
/// # Errors
///
/// Returns `not_found` for an attempt no request retrieves.
pub(crate) async fn lock_record(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<TenantId, ApiError> {
    let tenant: Option<Uuid> = sqlx::query_scalar(
        "SELECT tenant_id FROM retrievable_attempts WHERE attempt_id = $1 FOR UPDATE",
    )
    .bind(attempt.uuid())
    .fetch_optional(&mut **transaction)
    .await?;
    tenant
        .map(TenantId::from)
        .ok_or_else(|| super::not_found(attempt))
}

/// Records on the trail of the attempt `attempt`, as the kernel at `at`,
/// that a call to the engine of its adaptive section `section` brought no
/// stage it can take, locking the attempt's record first.
pub(crate) async fn record_failure(
    transaction: &mut Transaction,
    (attempt, section): (AttemptId, &str),
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    let section: Identifier = section.parse().map_err(|_| {
        ApiError::unusable_stored("CAT engine call", "a section is not an identifier")
    })?;
    let tenant = lock_record(transaction, attempt).await?;
    trail::insert(
        transaction,
        tenant,
        attempt,
        Action::of(TrailKind::CatEngineFailure, EventActor::Kernel, at).on_unit(&section, None),
    )
    .await?;
    Ok(())
}

/// The outcome variables `stage` reports, of the test and of items, or
/// `None` when one is not in the binding's form. A variable an engine
/// reports twice for an item has the later value.
fn stage_outcomes(stage: &Stage) -> Option<StageOutcomes> {
    let mut outcomes = StageOutcomes {
        test: outcome_values(&stage.outcomes)?,
        ..StageOutcomes::default()
    };
    for (item, reported) in &stage.item_outcomes {
        let item = item.parse().ok()?;
        let of_item = outcomes.items.entry(item).or_default();
        of_item.extend(outcome_values(reported)?);
    }
    Some(outcomes)
}

/// What becomes of a stage the section cannot take for `reason`.
fn unacceptable(reason: &str) -> Applied {
    Applied::Unacceptable(reason.to_owned())
}

/// Queues End Session, of `tenant`, for the engine sessions `attempts` hold
/// in the adaptive sections `sections`, or in every one when `None`, which
/// then hold none.
pub(super) async fn end_sessions(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempts: &[AttemptId],
    sections: Option<&[Identifier]>,
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    let sections: Option<Vec<&str>> =
        sections.map(|sections| sections.iter().map(Identifier::as_str).collect());
    let ended: Vec<EndedSession> = sqlx::query_as(
        "DELETE FROM attempt_engine_sessions s
         USING attempts a, adaptive_sections x, delivery_cat_engines e
         WHERE s.attempt_id = ANY ($1) AND ($2::text[] IS NULL OR s.section = ANY ($2))
               AND a.tenant_id = s.tenant_id AND a.attempt_id = s.attempt_id
               AND x.tenant_id = a.tenant_id AND x.delivery_id = a.delivery_id
               AND x.section = s.section
               AND e.tenant_id = x.tenant_id AND e.delivery_id = x.delivery_id
               AND e.engine = x.engine
         RETURNING a.delivery_id, x.engine, e.credentials, x.engine_section, s.engine_session",
    )
    .bind(&attempts)
    .bind(sections)
    .fetch_all(&mut **transaction)
    .await?;
    for session in &ended {
        let delivery = DeliveryId::from(session.delivery_id);
        let call = NewCall::end_session(delivery, &session.access, &session.engine_session);
        calls::insert(transaction, tenant, call).await?;
    }
    Ok(())
}

/// An engine session that receives no further results, with its delivery
/// and what a call to its engine is sent with.
#[derive(sqlx::FromRow)]
struct EndedSession {
    delivery_id: Uuid,
    #[sqlx(flatten)]
    access: EngineAccess,
    engine_session: String,
}

/// Deletes the engine sessions of `attempts`.
pub(super) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM attempt_engine_sessions WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}
