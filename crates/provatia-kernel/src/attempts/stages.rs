//! An attempt's adaptive sections: the call to a CAT engine queued when the
//! attempt comes to await a stage, and the last report queued when it leaves
//! a section in the middle of one; the stage, or the last outcomes, that an
//! engine answers applied to the attempt; the engine session the attempt holds
//! in each section; and End Session queued once the session receives no
//! further results.

use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_qti_runtime::{StageOutcomes, StageRequest, TestContent, TestSession};
use serde_json::json;
use time::OffsetDateTime;

use super::result::{self, RevisedBy};
use super::session::{AttemptSession, Restore};
use super::status::PositionChange;
use super::trail::{self, Action, TrailKind};
use super::{AttemptState, completion};
use crate::api::problem::ApiError;
use crate::cat_engines::calls::{self, NewCall};
use crate::cat_engines::sections::{self, EngineAccess};
use crate::cat_engines::{Stage, outcome_values};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::deliveries::ends;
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
    let ids = (tenant, attempt, delivery);
    if submit(transaction, ids, (request, item_results), true).await? {
        return Ok(());
    }
    let access = access(transaction, delivery, &request.section).await?;
    let call = NewCall::create_session((attempt, delivery), &request.section, &access);
    calls::insert(transaction, tenant, call).await?;
    Ok(())
}

/// Queues, for the attempt `attempt` of `delivery` of `tenant`, `report`, the
/// last of an adaptive section it has left: the call that it awaited a stage
/// from holds the same items, and otherwise Submit Results does, with the item
/// results `item_results` gives. One that `holds_unread`, an item whose answer
/// the kernel could not read, is not sent, as the engine would count that
/// nothing was answered: its session is ended, and what the result awaits of it
/// only a client gives. One given up, whose engine session is ended, is not
/// queued again.
pub(super) async fn report(
    transaction: &mut Transaction,
    (tenant, attempt, delivery): (TenantId, AttemptId, DeliveryId),
    (report, holds_unread): (&StageRequest, bool),
    item_results: impl FnOnce() -> Option<serde_json::Value>,
) -> Result<(), ApiError> {
    if calls::stop_awaiting(transaction, attempt, &report.section).await? {
        return Ok(());
    }
    if holds_unread {
        let section = std::slice::from_ref(&report.section);
        end_sessions(transaction, tenant, &[attempt], Some(section)).await?;
    } else {
        let ids = (tenant, attempt, delivery);
        submit(transaction, ids, (report, item_results), false).await?;
    }
    Ok(())
}

/// Whether `report`, the last of an adaptive section that `session` of
/// `content` has left, holds an item whose answer the kernel could not read.
pub(super) fn holds_unread(
    session: &TestSession,
    content: &TestContent,
    report: &StageRequest,
) -> bool {
    let mut reported = report.reported.iter();
    reported.any(|item| {
        let session = session.item_session(content, item);
        session.is_some_and(|session| session.responses_lost())
    })
}

/// Puts the item results of `attempt`, whose items a rescoring has scored anew,
/// into each call queued that is, or becomes, the last report of an adaptive
/// section. The answer to one under way, which holds the earlier ones, is not
/// taken. One written before the kernel could not read an answer it holds is
/// withdrawn, as [`report`] sends none.
pub(super) async fn correct_reports(
    transaction: &mut Transaction,
    attempt: &AttemptSession,
) -> Result<(), ApiError> {
    let (record, session) = (&attempt.record, &attempt.session);
    for report in session.last_reports(&record.content) {
        if holds_unread(session, &record.content, &report) {
            let section = Some(std::slice::from_ref(&report.section));
            end_sessions(transaction, record.tenant, &[record.id], section).await?;
            continue;
        }
        let results = (session.item_results(&record.content, &report))
            .ok_or_else(|| unreportable(record.id))?;
        calls::replace_results(transaction, record.id, &report.section, &results).await?;
    }
    Ok(())
}

/// The failure to write the item results of the attempt `attempt` in the
/// binding's form.
fn unreportable(attempt: AttemptId) -> ApiError {
    ApiError::internal(
        "the item results of a stage cannot be reported",
        [("attempt", json!(attempt))],
    )
}

/// Queues Submit Results, of the item results `item_results` gives, to the
/// engine session that the attempt `attempt` of `delivery` of `tenant` holds
/// in the section of `request`, for the stage it `awaited` or as its last
/// report; whether it holds one.
async fn submit(
    transaction: &mut Transaction,
    (tenant, attempt, delivery): (TenantId, AttemptId, DeliveryId),
    (request, item_results): (&StageRequest, impl FnOnce() -> Option<serde_json::Value>),
    awaited: bool,
) -> Result<bool, ApiError> {
    let section = &request.section;
    let held: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT engine_session, session_state FROM attempt_engine_sessions
         WHERE attempt_id = $1 AND section = $2",
    )
    .bind(attempt)
    .bind(section.as_str())
    .fetch_optional(&mut **transaction)
    .await?;
    let Some((engine_session, session_state)) = held else {
        return Ok(false);
    };
    let item_results = item_results().ok_or_else(|| unreportable(attempt))?;
    let access = access(transaction, delivery, section).await?;
    let call = NewCall::submit_results(
        (attempt, delivery),
        (section, &access),
        (&engine_session, session_state.as_deref()),
        (&item_results, awaited),
    );
    calls::insert(transaction, tenant, call).await?;
    Ok(true)
}

/// What a call to the engine of the adaptive section `section` of `delivery`
/// is sent with.
async fn access(
    transaction: &mut Transaction,
    delivery: DeliveryId,
    section: &Identifier,
) -> Result<EngineAccess, ApiError> {
    let access = sections::load_access(transaction, delivery, section).await?;
    access.ok_or_else(|| {
        ApiError::unusable_stored("delivery", "an adaptive section of its test is not stored")
    })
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
    /// The attempt no longer awaited an answer, which ended the call, or
    /// another claim took the call: the answer's engine session is not the
    /// attempt's.
    Unused,
    /// The section cannot take it, for the reason given: the call stays, to
    /// be sent again.
    Unacceptable(String),
}

/// Applies `answer`, the engine session and the stage an engine answered to
/// the call `lease` holds, for the adaptive section `section` of the attempt
/// `attempt`, in `transaction`, which ends the call: as the stage that the
/// attempt awaits ([`take_stage`]), or as the answer to the last report that it
/// owes the engine ([`take_last_outcomes`]). An answer that comes once the
/// attempt awaits neither, or after another claim took the call, changes
/// nothing. One that the section cannot take, with an item it does not
/// reference, or a value that does not fit its declaration or is not in the
/// binding's form, changes nothing and is reported so.
pub(crate) async fn apply(
    transaction: &mut Transaction,
    cache: &Arc<ContentCache>,
    lease: &Lease,
    (attempt, section): (AttemptId, &str),
    answer: Answer,
) -> Result<Applied, ApiError> {
    let section = section_of(section)?;
    let mut attempt =
        AttemptSession::lock(transaction, cache, lease.tenant, attempt, Restore::All).await?;
    let content = &attempt.record.content;
    let is_awaited = attempt
        .session
        .stage_request(content)
        .is_some_and(|request| request.section == section);
    let mut owed = attempt.session.last_reports(content).into_iter();
    if !is_awaited && !owed.any(|report| report.section == section) {
        lease.delete(transaction).await?;
        return Ok(Applied::Unused);
    }
    let Some(outcomes) = stage_outcomes(&answer.stage) else {
        return Ok(unacceptable(
            "an outcome variable is not in the binding's form",
        ));
    };
    if is_awaited {
        take_stage(transaction, lease, &mut attempt, &section, answer, outcomes).await
    } else {
        let goes_on = !answer.stage.items.is_empty();
        take_last_outcomes(
            transaction,
            lease,
            &mut attempt,
            &section,
            (outcomes, goes_on),
        )
        .await
    }
}

/// Applies `answer`, the stage of `section` that `attempt` awaits, with its
/// `outcomes`: the stage's items join the plan where the section's next stage
/// goes, the outcomes join those of the test and its items, the attempt holds
/// the engine session with the session state the engine returned, and the trail
/// records the stage, as the kernel.
async fn take_stage(
    transaction: &mut Transaction,
    lease: &Lease,
    attempt: &mut AttemptSession,
    section: &Identifier,
    Answer {
        engine_session,
        stage,
        ..
    }: Answer,
    outcomes: StageOutcomes,
) -> Result<Applied, ApiError> {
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
    let now = attempt.record.now;
    let before = attempt.before_change();
    if let Err(rejection) =
        attempt
            .session
            .stage(&content, timestamp(now), section, &items, outcomes)
    {
        return Ok(unacceptable(&rejection.to_string()));
    }
    if !lease.delete(transaction).await? {
        return Ok(Applied::Unused);
    }
    attempt.insert_stage(transaction, content.pins()).await?;
    if stage.items.is_empty() {
        forget_session(transaction, attempt.record.id, section).await?;
    } else {
        sqlx::query(
            "INSERT INTO attempt_engine_sessions (tenant_id, attempt_id, section, engine_session, session_state)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (tenant_id, attempt_id, section)
             DO UPDATE SET engine_session = excluded.engine_session, session_state = excluded.session_state",
        )
        .bind(lease.tenant)
        .bind(attempt.record.id)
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
    // A stage of no items ends the section, and the test when nothing follows.
    if stage.items.is_empty() {
        attempt.record.end_section(PositionChange::SectionEnded);
    } else {
        attempt.record.end_wait();
    }
    completion::write(transaction, attempt, EventActor::Kernel, &before).await?;
    Ok(Applied::Taken)
}

/// Applies `outcomes`, which the engine of `section` answered to the last
/// report that `attempt`, open or completed, owes it, as the kernel: the result
/// of a completed one is revised. An engine session that `goes_on`, since the
/// answer names items, which nobody is given, is ended.
async fn take_last_outcomes(
    transaction: &mut Transaction,
    lease: &Lease,
    attempt: &mut AttemptSession,
    section: &Identifier,
    (outcomes, goes_on): (StageOutcomes, bool),
) -> Result<Applied, ApiError> {
    let before = attempt.before_change();
    let now = timestamp(attempt.record.now);
    if let Err(rejection) =
        attempt
            .session
            .last_outcomes(&attempt.record.content, now, section, outcomes)
    {
        return Ok(unacceptable(&rejection.to_string()));
    }
    if !lease.delete(transaction).await? {
        return Ok(Applied::Unused);
    }
    if !goes_on {
        forget_session(transaction, attempt.record.id, section).await?;
    }
    if attempt.record.state != AttemptState::Completed {
        completion::write(transaction, attempt, EventActor::Kernel, &before).await?;
        return Ok(Applied::Taken);
    }
    attempt.update_record(transaction).await?;
    attempt.update_changed_items(transaction, &before).await?;
    let change = RevisedBy::LastReport {
        section: section.clone(),
    };
    let presented = &before.presented;
    result::revise(transaction, attempt, presented, change, EventActor::Kernel).await?;
    // The sections of a closed delivery wait for the last of its reports.
    let (tenant, delivery) = (attempt.record.tenant, attempt.record.delivery);
    ends::end_sections_if_finished(transaction, tenant, delivery).await?;
    Ok(Applied::Taken)
}

/// Forgets the engine session that the attempt `attempt` holds in `section`,
/// which its engine ended with a stage of no items: it receives no further
/// request, End Session included (CAT 1.0 implementation guide, section 4.2;
/// interpretation INT-070).
async fn forget_session(
    transaction: &mut Transaction,
    attempt: AttemptId,
    section: &Identifier,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM attempt_engine_sessions WHERE attempt_id = $1 AND section = $2")
        .bind(attempt)
        .bind(section.as_str())
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Gives up the last report of the adaptive section `section` of the attempt
/// `attempt` of `delivery` of `tenant`, whose call failed for its whole retry
/// period and is deleted: the engine session is ended, and what the attempt's
/// result awaits from the engine only a client gives any more.
pub(crate) async fn give_up_report(
    transaction: &mut Transaction,
    (tenant, delivery): (TenantId, DeliveryId),
    (attempt, section): (AttemptId, &str),
) -> Result<(), ApiError> {
    let section = section_of(section)?;
    end_sessions(transaction, tenant, &[attempt], Some(&[section])).await?;
    ends::end_sections_if_finished(transaction, tenant, delivery).await?;
    Ok(())
}

/// Ends the adaptive section `section` of the attempt `attempt` of `tenant`,
/// whose call failed for as long as a candidate waits, with content from
/// `cache`, as the kernel in `transaction`: the section keeps the items it
/// presented, the attempt records that the section was cut short and goes on
/// with what follows it, or does so once resumed when it is suspended, and is
/// completed when nothing does, and what the section's engine did not take is
/// reported to it once more. An attempt that no longer awaits the stage changes
/// nothing.
pub(crate) async fn cut_short(
    transaction: &mut Transaction,
    (cache, tenant): (&Arc<ContentCache>, TenantId),
    (attempt, section): (AttemptId, &str),
) -> Result<(), ApiError> {
    let section = section_of(section)?;
    let mut attempt =
        AttemptSession::lock(transaction, cache, tenant, attempt, Restore::All).await?;
    let awaited = attempt
        .session
        .stage_request(&attempt.record.content)
        .is_some_and(|request| request.section == section);
    if !awaited {
        return Ok(());
    }
    let before = attempt.before_change();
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
    attempt.record.end_section(PositionChange::SectionCutShort);
    completion::write(transaction, &mut attempt, EventActor::Kernel, &before).await
}

/// Records on the trail of the attempt `attempt`, as the kernel at `at`,
/// that a call to the engine of its adaptive section `section` brought no
/// stage it can take, locking the attempt's record first.
pub(crate) async fn record_failure(
    transaction: &mut Transaction,
    (attempt, section): (AttemptId, &str),
    at: OffsetDateTime,
) -> Result<(), ApiError> {
    let section = section_of(section)?;
    let tenant = super::lock(transaction, attempt).await?;
    trail::insert(
        transaction,
        tenant,
        attempt,
        Action::of(TrailKind::CatEngineFailure, EventActor::Kernel, at).on_unit(&section, None),
    )
    .await?;
    Ok(())
}

/// Queues End Session, of `tenant`, for the engine sessions `attempts` hold
/// in the adaptive sections `sections`, or in every one when `None`, which
/// then hold none, and deletes the calls still queued for a stage or as the
/// last report of these sections.
pub(super) async fn end_sessions(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempts: &[AttemptId],
    sections: Option<&[Identifier]>,
) -> Result<(), sqlx::Error> {
    calls::delete_stage_calls(transaction, attempts, sections).await?;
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
    .bind(attempts)
    .bind(calls::names_of(sections))
    .fetch_all(&mut **transaction)
    .await?;
    for session in &ended {
        let call = NewCall::end_session(
            session.delivery_id,
            &session.access,
            &session.engine_session,
        );
        calls::insert(transaction, tenant, call).await?;
    }
    Ok(())
}

/// The adaptive section `stored` names, as a call stores it.
fn section_of(stored: &str) -> Result<Identifier, ApiError> {
    stored
        .parse()
        .map_err(|_| ApiError::unusable_stored("CAT engine call", "a section is not an identifier"))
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

/// An engine session that receives no further results, with its delivery
/// and what a call to its engine is sent with.
#[derive(sqlx::FromRow)]
struct EndedSession {
    delivery_id: DeliveryId,
    #[sqlx(flatten)]
    access: EngineAccess,
    engine_session: String,
}
