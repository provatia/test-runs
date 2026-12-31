//! What suspending, resuming, granting time to, or terminating an attempt
//! writes, whoever did it: the entry in the trail, the event, and the end the
//! attempt may come to by it.

use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_qti_runtime::TestInputError;
use provatia_service::log;
use serde_json::json;

use super::session::{AttemptSession, Before, Restore};
use super::trail::{Action, SuspensionReason, TrailKind};
use super::{AttemptState, completion, silences};
use crate::api::problem::ApiError;
use crate::content::cache::ContentCache;
use crate::database::{Database, Transaction};
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::{AttemptId, TenantId};

/// What was done to an attempt, by a client, its candidate, or the kernel,
/// which [`write()`] writes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Effect<'a> {
    /// It suspended the attempt, for the reason given, if one was.
    Suspended(Option<SuspensionReason>),
    /// It suspended the attempt for a break of its candidate, or gave back one
    /// that a suspension took over.
    BreakTaken,
    /// It resumed the attempt, for [`SuspensionReason::Break`] where that
    /// ended a break.
    Resumed(Option<SuspensionReason>),
    /// It granted `seconds` to the timed unit `unit`.
    TimeGranted { unit: &'a Identifier, seconds: i32 },
    /// It ended the test session, so the attempt is completed.
    Terminated,
}

/// Writes `effect`, which `actor` made on `attempt`, by the `request` of a
/// client that names it, with its entry in the trail and its event, and what
/// else it changed from `before`, as [`completion::write`] does.
pub(super) async fn write(
    transaction: &mut Transaction,
    (actor, request): (EventActor, Option<&str>),
    attempt: &mut AttemptSession,
    effect: Effect<'_>,
    before: &Before,
) -> Result<(), ApiError> {
    let (kind, event) = match effect {
        Effect::Suspended(_) | Effect::BreakTaken => {
            (TrailKind::Suspended, Some(EventType::AttemptSuspended))
        }
        Effect::Resumed(_) => (TrailKind::Resumed, Some(EventType::AttemptResumed)),
        Effect::TimeGranted { .. } => (TrailKind::TimeGranted, None),
        Effect::Terminated => (TrailKind::Terminated, None),
    };
    let reason = match effect {
        Effect::Suspended(reason) | Effect::Resumed(reason) => reason,
        Effect::BreakTaken => Some(SuspensionReason::Break),
        Effect::TimeGranted { .. } | Effect::Terminated => None,
    };
    let position = attempt.position();
    let mut action = Action::of(kind, actor, attempt.record.now).for_request(request);
    if matches!(effect, Effect::BreakTaken) {
        action = action.on_item(position.as_ref());
    }
    if let Some(reason) = reason {
        action = action.for_reason(reason);
    }
    if let Effect::TimeGranted { unit, seconds } = effect {
        action = action.on_unit(unit, Some(seconds));
    }
    let (id, now) = (attempt.record.id, attempt.record.now);
    if matches!(kind, TrailKind::Suspended) {
        action = action.after_silence(silences::read(transaction, id, now).await?);
    }
    attempt.append_to_trail(transaction, action).await?;
    if matches!(kind, TrailKind::Resumed) {
        silences::begin(transaction, (attempt.record.tenant, id), now).await?;
    }
    if let Some(kind) = event {
        let mut state =
            json!({ "delivery": attempt.record.delivery, "state": attempt.record.state });
        if let Some(reason) = reason {
            state["reason"] = json!(reason);
        }
        events::insert(
            transaction,
            attempt.record.tenant,
            NewEvent {
                kind,
                actor,
                resource: Resource::Attempt(attempt.record.id),
                state,
                preview: attempt.record.preview,
            },
        )
        .await?;
    }
    // A termination ends the test, and so may resuming, which moves past an
    // adaptive section that ended while the attempt was suspended.
    completion::write(transaction, attempt, actor, before).await
}

/// Suspends the attempt `id` of `tenant`, of the database `database`, by the
/// kernel for `reason`, if it is in progress (`specs/kernel/safe-exam-browser`
/// "Attempt suspended on a failed check"); an attempt suspended, for a
/// break included, or completed meanwhile is left as it is.
///
/// # Errors
///
/// Returns the problem of a database or content failure.
pub(super) async fn suspend_for(
    (database, cache): (&Database, &Arc<ContentCache>),
    (tenant, id): (TenantId, AttemptId),
    reason: SuspensionReason,
) -> Result<(), ApiError> {
    let (mut transaction, mut attempt) =
        AttemptSession::begin(database, cache, (tenant, id), Restore::Current).await?;
    if attempt.record.state == AttemptState::InProgress {
        let before = attempt.before_change();
        attempt.suspend()?;
        write(
            &mut transaction,
            (EventActor::Kernel, None),
            &mut attempt,
            Effect::Suspended(Some(reason)),
            &before,
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// The problem of an intervention the runtime rejected with `rejection`,
/// which the attempt's state allowed: the kernel failed, as `message` says.
pub(super) fn rejected(message: &str, rejection: &TestInputError) -> ApiError {
    ApiError::internal(message, [("reason", json!(log::chain(rejection)))])
}
