//! The writes of an attempt's session: its record, its plan as a stage
//! extends it, and its item sessions.

use std::collections::BTreeMap;

use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemKey, ItemState, Plan, TestContent, TestSession};
use serde_json::{Value, json};
use uuid::Uuid;

use super::super::following::AwaitedTestPart;
use super::super::interaction_states::InteractionStates;
use super::super::plan::{self, DeliveredItem, PlannedItem};
use super::super::timers::Timers;
use super::super::trail::{self, Action};
use super::super::{AttemptState, deadlines, stages};
use super::{AttemptSession, Following, ItemRow, index_in, stored_index};
use crate::api::problem::ApiError;
use crate::cat_engines::calls;
use crate::content::pins::PinnedItem;
use crate::database::Transaction;
use crate::database::notifications::Subject;
use crate::id::AttemptId;

impl AttemptSession {
    /// Writes the attempt record as [`AttemptSession::write_record`] writes
    /// it, and follows the session's adaptive sections: a session that
    /// comes to await a stage queues the call for it, one that no longer
    /// awaits it drops the call still unsent, and one that left an adaptive
    /// section ends the attempt's engine session in it.
    pub(in crate::attempts) async fn update_record(
        &mut self,
        transaction: &mut Transaction,
    ) -> Result<(), ApiError> {
        self.write_record(transaction).await?;
        let awaited = self.session.stage_request(&self.record.content);
        if let Some(request) = awaited
            .as_ref()
            .filter(|request| Some(*request) != self.stages.awaited.as_ref())
        {
            stages::request(
                transaction,
                (self.record.tenant, self.record.id, self.record.delivery),
                request,
                || self.session.item_results(&self.record.content, request),
            )
            .await?;
        } else if awaited.is_none() && self.stages.awaited.is_some() {
            // The attempt no longer awaits the stage, which it took or, once
            // completed, never will: the call for it, if still unsent, is
            // not sent.
            calls::delete_stage_calls(transaction, &[self.record.id]).await?;
        }
        self.stages.awaited = awaited;
        let running = self.session.running_adaptive_sections();
        let left: Vec<Identifier> = self
            .stages
            .running
            .iter()
            .filter(|section| !running.contains(section))
            .cloned()
            .collect();
        if !left.is_empty() {
            stages::end_sessions(
                transaction,
                self.record.tenant,
                &[self.record.id],
                Some(&left),
            )
            .await?;
        }
        self.stages.running = running;
        Ok(())
    }

    /// Writes the plan as the stage the session took last left it: the
    /// items of the stage, which `pinned` gives the item versions of by the
    /// identifier of their item reference, join it where the section's next
    /// stage went, and the plan rows and item sessions of the items after
    /// them move along with their indexes. The attempt was restored with
    /// every item.
    pub(in crate::attempts) async fn insert_stage(
        &mut self,
        transaction: &mut Transaction,
        pinned: &BTreeMap<Identifier, PinnedItem>,
    ) -> Result<(), ApiError> {
        let keys: Vec<ItemKey> = self
            .session
            .presented_items(&self.record.content)
            .map(|(key, _)| key.clone())
            .collect();
        let Some(count) = keys
            .len()
            .checked_sub(self.plan.len())
            .filter(|count| *count > 0)
        else {
            return Ok(());
        };
        let at = self
            .plan
            .values()
            .zip(&keys)
            .position(|(held, taken)| held.key != *taken)
            .unwrap_or(self.plan.len());
        plan::delete_from(transaction, self.record.id, stored_index(at)?).await?;
        sqlx::query("DELETE FROM item_sessions WHERE attempt_id = $1 AND plan_index >= $2")
            .bind(self.record.id.uuid())
            .bind(stored_index(at)?)
            .execute(&mut **transaction)
            .await?;
        let shifted = |index: usize| if index >= at { index + count } else { index };
        self.plan = std::mem::take(&mut self.plan)
            .into_iter()
            .map(|(index, item)| (shifted(index), item))
            .collect();
        self.rows = std::mem::take(&mut self.rows)
            .into_iter()
            .map(|(index, row)| (shifted(index), row))
            .collect();
        self.record.responded.insert(at, count);
        self.record.closed_unanswered.insert(at, count);
        self.record.chosen_labels.insert(at, count);
        self.record.questions_answered.insert(at, count);
        for (offset, key) in keys[at..at + count].iter().enumerate() {
            let item = pinned.get(&key.reference).ok_or_else(|| {
                ApiError::unusable_stored(
                    "content",
                    "a test version pins no item for one of its references",
                )
            })?;
            self.plan.insert(
                at + offset,
                DeliveredItem {
                    key: key.clone(),
                    item: item.item,
                    version: item.version,
                },
            );
        }
        let planned = (at..keys.len())
            .map(|index| {
                Ok(PlannedItem {
                    index,
                    delivered: self.planned(index)?.clone(),
                    instance: self.session.save_instance(index).ok_or_else(|| {
                        ApiError::internal(
                            "a session holds no instance of a planned item",
                            [("index", json!(index))],
                        )
                    })?,
                })
            })
            .collect::<Result<Vec<_>, ApiError>>()?;
        plan::insert(transaction, self.record.tenant, self.record.id, &planned).await?;
        let moved: Vec<ItemWrite> = self
            .rows
            .keys()
            .filter(|index| **index >= at + count)
            .map(|index| self.keeping_revision(*index))
            .collect();
        self.update_items(transaction, &moved).await
    }
}

impl<P: Following> AttemptSession<P> {
    /// Writes the attempt record: the attempt's state and the test-level
    /// part of the session; and its deadline when the next one changes.
    pub(in crate::attempts) async fn write_record(
        &mut self,
        transaction: &mut Transaction,
    ) -> Result<(), ApiError> {
        self.update_responded();
        let state = FollowedState::of(
            (self.record.state, self.record.breaks.is_running()),
            &self.session,
            &self.record.content,
            &self.plan,
        )?;
        // An attempt that awaits a stage has no position to lose as it ends.
        let is_ended = state.state == AttemptState::Completed
            && self.record.stored_state.state != AttemptState::Completed;
        if is_ended || state.position != self.record.stored_state.position {
            self.record.position_change = self.record.change;
        }
        if state != self.record.stored_state || self.record.limits_changed {
            self.record.version += 1;
            transaction.notify_after_commit(Subject::Attempt(self.record.id));
            self.record.stored_state = state;
            self.record.limits_changed = false;
        }
        let position = self
            .record
            .stored_state
            .position
            .map(stored_index)
            .transpose()?;
        let timers = Timers::of(&self.session, &self.record.content, self.record.now);
        let deadline = self.deadline();
        let (break_milliseconds, break_save, break_started_at) = self.record.breaks.stored();
        sqlx::query(
            "UPDATE attempts
             SET state = $2, version = $3, position = $4, position_change = $5, test_session = $6,
                 timers = $7, items_presented = $8, responded = $9, scored_rescoring = $10,
                 sections_cut_short = $11, awaiting_stage = $12, response_bytes = $13,
                 chosen_labels = $14, awaiting_test_part = $15, break_milliseconds = $16,
                 break_save = $17, break_started_at = $18, closed_unanswered = $19,
                 questions_answered = $20, refused_rescorings = $21
             WHERE attempt_id = $1",
        )
        .bind(self.record.id.uuid())
        .bind(self.record.state)
        .bind(self.record.version)
        .bind(position)
        .bind(self.record.position_change)
        .bind(self.session.save_test())
        .bind(timers.stored())
        .bind(self.record.items_presented)
        .bind(&self.record.responded)
        .bind(self.record.scored_rescoring)
        .bind(unless_empty(
            self.record
                .sections_cut_short
                .iter()
                .map(Identifier::as_str)
                .collect::<Vec<_>>(),
        ))
        .bind(self.record.stored_state.awaiting_stage)
        .bind(self.record.response_bytes)
        .bind(unless_empty(self.record.chosen_labels.stored()))
        .bind(
            self.record
                .stored_state
                .awaiting_test_part
                .as_ref()
                .map(sqlx::types::Json),
        )
        .bind(break_milliseconds)
        .bind(break_save)
        .bind(break_started_at)
        .bind(&self.record.closed_unanswered)
        .bind(unless_empty(self.record.questions_answered.stored()))
        .bind(
            (!self.record.refused_rescorings.is_empty())
                .then_some(sqlx::types::Json(&self.record.refused_rescorings)),
        )
        .execute(&mut **transaction)
        .await?;
        if deadline != self.record.deadline {
            deadlines::update(transaction, self.record.tenant, self.record.id, deadline).await?;
            self.record.deadline = deadline;
        }
        Ok(())
    }

    /// Brings the items the record holds as responded to, those it holds as
    /// closed without an answer, the labels chosen, and the questions answered
    /// of those that stand for several, up to date with each item restored. An
    /// item is responded to when its session holds a response the candidate
    /// gave, the default they chose included.
    fn update_responded(&mut self) {
        for (index, item) in &self.plan {
            let restored = self
                .record
                .content
                .item(&item.key.reference)
                .zip(self.session.item_session(&self.record.content, &item.key));
            let answered = restored
                .as_ref()
                .is_some_and(|(content, session)| session.answered(content));
            self.record.responded.set(*index, answered);
            let closed_unanswered = restored.as_ref().is_some_and(|(content, session)| {
                session.state() == ItemState::Closed && !answered && content.asks_for_answer()
            });
            self.record.closed_unanswered.set(*index, closed_unanswered);
            let questions_answered = restored
                .as_ref()
                .filter(|(content, _)| content.item().questions() > 1)
                .map_or(0, |(content, session)| session.questions_answered(content));
            self.record
                .questions_answered
                .set(*index, questions_answered);
            self.record.chosen_labels.set(
                *index,
                restored
                    .filter(|_| answered)
                    .and_then(|(content, session)| session.chosen_labels(content)),
            );
        }
    }

    /// The saved session of each item held, by plan index.
    pub(in crate::attempts) fn item_sessions(&self) -> BTreeMap<usize, Option<Value>> {
        self.session
            .save()
            .items
            .into_iter()
            .map(|(index, item)| (index, item.session))
            .collect()
    }

    /// Writes the session of each item held whose saved session differs
    /// from `before`, as [`AttemptSession::item_sessions`] gave it, as for
    /// an item a move left or reached.
    pub(in crate::attempts) async fn update_changed_items(
        &mut self,
        transaction: &mut Transaction,
        before: &BTreeMap<usize, Option<Value>>,
    ) -> Result<(), ApiError> {
        let changed: Vec<ItemWrite> = self
            .item_sessions()
            .into_iter()
            .filter(|(index, session)| session.is_some() && before.get(index) != Some(session))
            .map(|(index, _)| self.keeping_revision(index))
            .collect();
        self.update_items(transaction, &changed).await
    }

    /// The write of the item session at `index` with the revision it has: a
    /// change that is not the candidate's leaves a candidate's next save
    /// based on the revision it last saw.
    fn keeping_revision(&self, index: usize) -> ItemWrite {
        ItemWrite {
            index,
            revision: self.revision(index).unwrap_or(0),
        }
    }

    /// Writes the item sessions at `indexes` as
    /// [`AttemptSession::keeping_revision`] says.
    pub(in crate::attempts) async fn update_items_keeping_revision(
        &mut self,
        transaction: &mut Transaction,
        indexes: impl IntoIterator<Item = usize>,
    ) -> Result<(), ApiError> {
        let writes: Vec<ItemWrite> = indexes
            .into_iter()
            .map(|index| self.keeping_revision(index))
            .collect();
        self.update_items(transaction, &writes).await
    }

    /// Writes the item session at `index` with `revision`.
    pub(in crate::attempts) async fn update_item(
        &mut self,
        transaction: &mut Transaction,
        index: usize,
        revision: i32,
    ) -> Result<(), ApiError> {
        let write = ItemWrite { index, revision };
        self.update_items(transaction, &[write]).await
    }

    /// Writes the item sessions `writes` names, in one statement however
    /// many they are.
    pub(in crate::attempts) async fn update_items(
        &mut self,
        transaction: &mut Transaction,
        writes: &[ItemWrite],
    ) -> Result<(), ApiError> {
        if writes.is_empty() {
            return Ok(());
        }
        let mut indexes = Vec::with_capacity(writes.len());
        let mut sessions = Vec::with_capacity(writes.len());
        let mut states = Vec::with_capacity(writes.len());
        for write in writes {
            indexes.push(stored_index(write.index)?);
            sessions.push(self.session.save_item_session(write.index).ok_or_else(|| {
                ApiError::unusable_stored("attempt", "the item session to store was not restored")
            })?);
            let interaction_states = self
                .rows
                .remove(&write.index)
                .map_or_else(InteractionStates::default, |row| row.interaction_states);
            states.push(interaction_states.stored());
            self.rows.insert(
                write.index,
                ItemRow {
                    revision: write.revision,
                    interaction_states,
                },
            );
        }
        let revisions: Vec<i32> = writes.iter().map(|write| write.revision).collect();
        sqlx::query(
            "INSERT INTO item_sessions
                 (tenant_id, attempt_id, plan_index, session, revision, interaction_states)
             SELECT $1, $2, * FROM unnest($3::integer[], $4::jsonb[], $5::integer[], $6::jsonb[])
             ON CONFLICT (tenant_id, attempt_id, plan_index)
             DO UPDATE SET session = excluded.session, revision = excluded.revision,
                           interaction_states = excluded.interaction_states",
        )
        .bind(self.record.tenant.uuid())
        .bind(self.record.id.uuid())
        .bind(&indexes)
        .bind(&sessions)
        .bind(&revisions)
        .bind(&states)
        .execute(&mut **transaction)
        .await?;
        Ok(())
    }

    /// Appends `action` to the attempt's trail.
    pub(in crate::attempts) async fn append_to_trail(
        &self,
        transaction: &mut Transaction,
        action: Action<'_>,
    ) -> Result<(), ApiError> {
        trail::insert(transaction, self.record.tenant, self.record.id, action).await?;
        Ok(())
    }
}

/// `list` as the record of an attempt stores it: NULL where it is empty, as
/// it is for most attempts, since each change writes the whole row anew.
fn unless_empty<T, L: AsRef<[T]>>(list: L) -> Option<L> {
    (!list.as_ref().is_empty()).then_some(list)
}

/// Deletes the item sessions of `attempts`.
pub(in crate::attempts) async fn delete(
    transaction: &mut Transaction,
    attempts: &[AttemptId],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<Uuid> = attempts.iter().map(|attempt| attempt.uuid()).collect();
    sqlx::query("DELETE FROM item_sessions WHERE attempt_id = ANY ($1)")
        .bind(&attempts)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// A write of an item session.
#[derive(Debug)]
pub(in crate::attempts) struct ItemWrite {
    /// The plan index of its item.
    pub(in crate::attempts) index: usize,
    pub(in crate::attempts) revision: i32,
}

/// What a waiting candidate request follows: the attempt's state and the
/// plan index of the candidate's position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FollowedState {
    state: AttemptState,
    /// Whether it is suspended for a break, which a client's suspension
    /// takes over.
    on_break: bool,
    position: Option<usize>,
    /// Whether the session awaits a stage of an adaptive section,
    /// suspended or not.
    pub(super) awaiting_stage: bool,
    /// The scheduled test part whose opening the session awaits, suspended
    /// or not.
    pub(super) awaiting_test_part: Option<AwaitedTestPart>,
}

impl FollowedState {
    /// The state `state` of the attempt, `on_break` or not, whose session is
    /// `session` of `content`, restored with the items of `plan`, which hold
    /// the candidate's position.
    pub(super) fn of<P: Plan>(
        (state, on_break): (AttemptState, bool),
        session: &TestSession<P>,
        content: &TestContent,
        plan: &BTreeMap<usize, DeliveredItem>,
    ) -> Result<Self, ApiError> {
        let position = session
            .position(content)
            .map(|position| {
                index_in(plan, position.key).ok_or_else(|| {
                    ApiError::internal(
                        "the item the candidate is at was not restored",
                        [("item", json!(position.key.to_string()))],
                    )
                })
            })
            .transpose()?;
        Ok(Self {
            state,
            on_break,
            position,
            awaiting_stage: session.awaits_stage(),
            awaiting_test_part: AwaitedTestPart::of(session, content),
        })
    }
}
