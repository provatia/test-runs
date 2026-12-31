//! Ending an attempt: every item session closes, the attempt completes, and
//! its result is created, in one transaction.

use provatia_qti_runtime::TestState;
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;

use super::session::{AttemptSession, Before, ItemWrite};
use super::silences::{self, Silence};
use super::status::PositionChange;
use super::trail::{Action, TrailKind};
use super::{AttemptState, reevaluation, result};
use crate::api::problem::ApiError;
use crate::database::Transaction;
use crate::deliveries::ends;
use crate::events::{self, EventActor, EventType, NewEvent, Resource};
use crate::id::DeliveryId;

/// Writes what `actor` changed of `attempt` from what it was `before`: a
/// change that ended the test, which restored every item, completes the
/// attempt, and after any other the record and the item sessions that changed
/// are written.
pub(super) async fn write(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
    actor: EventActor,
    before: &Before,
) -> Result<(), ApiError> {
    if attempt.session.state() == TestState::Closed {
        return complete(transaction, attempt, actor, &before.presented).await;
    }
    attempt.update_record(transaction).await?;
    attempt.update_changed_items(transaction, before).await
}

/// Completes `attempt`, restored with every item, whose test session has
/// ended, as `actor`, at the moment that ended it, the record's `now`: its item
/// sessions are re-evaluated against the replacements of rescorings recorded
/// since it started, the attempt record and the sessions of the items that hold
/// one are written, as that of an item the candidate was never at follows from
/// its seed, once what could not be read of them is kept beside; the completion
/// is appended to the trail, `attempt.completed` is recorded, and the result is
/// created, recording the items at the plan indexes `presented` marks, those
/// presented before the test ended.
pub(super) async fn complete(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
    actor: EventActor,
    presented: &[bool],
) -> Result<(), ApiError> {
    let now = attempt.record.now;
    let last_heard_at = silences::end(transaction, attempt.record.id, now).await?;
    reevaluation::reevaluate(transaction, attempt).await?;
    attempt.record.state = AttemptState::Completed;
    attempt.record.breaks.end(attempt.record.now);
    attempt.keep_unreadable(transaction).await?;
    attempt.update_record(transaction).await?;
    let ended: Vec<ItemWrite> = attempt
        .session
        .sessions_held()
        .map(|index| ItemWrite {
            index,
            revision: attempt.revision(index).map_or(0, |revision| revision + 1),
        })
        .collect();
    attempt.update_items(transaction, &ended).await?;
    let action = Action::of(TrailKind::AttemptCompleted, actor, now).after_silence(last_heard_at);
    attempt.append_to_trail(transaction, action).await?;
    let completed = NewEvent {
        kind: EventType::AttemptCompleted,
        actor,
        resource: Resource::Attempt(attempt.record.id),
        state: json!(CompletedAttempt {
            delivery: attempt.record.delivery,
            state: AttemptState::Completed,
            completed_at: attempt.record.now,
            reason: attempt.record.position_change,
            silences: silences::list(transaction, attempt.record.id).await?,
        }),
        preview: attempt.record.preview,
    };
    let stored = result::insert(transaction, attempt, actor, presented).await?;
    events::insert_all(
        transaction,
        attempt.record.tenant,
        std::iter::once(completed).chain(stored),
    )
    .await?;
    if attempt.record.content.has_adaptive_sections() {
        ends::end_sections_if_finished(transaction, attempt.record.tenant, attempt.record.delivery)
            .await?;
    }
    Ok(())
}

/// The state of an attempt that its `attempt.completed` event holds.
#[derive(Serialize)]
struct CompletedAttempt {
    delivery: DeliveryId,
    state: AttemptState,
    #[serde(with = "time::serde::rfc3339")]
    completed_at: OffsetDateTime,
    reason: PositionChange,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    silences: Vec<Silence>,
}
