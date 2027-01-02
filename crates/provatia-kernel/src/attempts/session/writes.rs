//! The writes of an attempt's session: its record, its plan as a stage
//! extends it, and its item sessions.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::Identifier;
use provatia_qti_runtime::{ItemKey, ItemState, Plan, StageRequest, TestContent, TestSession};
use serde_json::{Value, json};

use super::{AttemptSession, Following, ItemRow, Stages, index_in};
use crate::api::problem::ApiError;
use crate::attempts::interaction_states::InteractionStates;
use crate::attempts::plan::{self, ItemArrays, PlannedItem, stored_index};
use crate::attempts::status::AwaitedTestPart;
use crate::attempts::timers::Timers;
use crate::attempts::trail::{self, Action};
use crate::attempts::{AttemptState, deadlines, stages};
use crate::content::pins::PinnedItem;
use crate::database::Transaction;
use crate::database::notifications::Subject;

impl AttemptSession {
    /// Follows the session's adaptive sections: a session that comes to
    /// await a stage queues the call for it; one that comes to owe an engine
    /// a last report has it sent; and one that is done with a section drops
    /// the call still unsent, and ends the attempt's engine session in it.
    pub(super) async fn follow_sections(
        &mut self,
        transaction: &mut Transaction,
    ) -> Result<(), ApiError> {
        let content = &self.record.content;
        let ids = (self.record.tenant, self.record.id, self.record.delivery);
        let stages = Stages::of(&self.session, content);
        let item_results = |request: &StageRequest| self.session.item_results(content, request);
        if let Some(request) = &stages.awaited
            && self.stages.awaited.as_ref() != Some(request)
        {
            stages::request(transaction, ids, request, || item_results(request)).await?;
        }
        for report in self.session.last_reports(content) {
            if !self.stages.owed.contains(&report.section) {
                let holds_unread = stages::holds_unread(&self.session, content, &report);
                let results = || item_results(&report);
                stages::report(transaction, ids, (&report, holds_unread), results).await?;
            }
        }
        let mut finished = stages.finished.clone();
        finished.retain(|section| !self.stages.finished.contains(section));
        // A session whose test-level part was lost does not know which sections
        // it entered.
        let sections = (!self.unreadable.test).then_some(&*finished);
        if sections.is_none_or(|sections| !sections.is_empty()) {
            let (tenant, attempt, _) = ids;
            stages::end_sessions(transaction, tenant, &[attempt], sections).await?;
        }
        self.stages = stages;
        Ok(())
    }

    /// Writes the plan as the stage the session took last left it: the
    /// items of the stage, which `pinned` gives the item versions of by the
    /// identifier of their item reference, join it where the section's next
    /// stage went, and the item sessions of the items after them move along
    /// with their indexes. The attempt was restored with every item.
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
        sqlx::query("DELETE FROM item_sessions WHERE attempt_id = $1 AND plan_index >= $2")
            .bind(self.record.id)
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
        let taken = plan::of_session(&self.session, &self.record.content, pinned)
            .skip(at)
            .take(count)
            .collect::<Result<Vec<_>, _>>()?;
        self.plan.extend((at..).zip(taken));
        plan::store(
            transaction,
            self.record.tenant,
            self.record.id,
            self.plan.values(),
        )
        .await?;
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
    /// part of the session; its deadline when the next one changes; and what
    /// its adaptive sections ask of their CAT engines.
    pub(in crate::attempts) async fn update_record(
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
                 questions_answered = $20, refused_rescorings = $21, order_taken = $22,
                 time_runs_from = coalesce($23, 'infinity')
             WHERE attempt_id = $1",
        )
        .bind(self.record.id)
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
        .bind(self.record.order_taken)
        .bind(match self.record.state {
            AttemptState::InProgress => Some(self.record.now),
            AttemptState::Suspended => self.record.breaks.limit_reached_at(),
            AttemptState::Completed => None,
        })
        .execute(&mut **transaction)
        .await?;
        if deadline != self.record.deadline {
            let attempt = (self.record.tenant, self.record.id);
            deadlines::update(transaction, attempt, self.record.now, deadline).await?;
            self.record.deadline = deadline;
        }
        P::follow_sections(self, transaction).await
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
            let chosen_labels = restored
                .filter(|_| answered)
                .and_then(|(content, session)| session.chosen_labels(content))
                .filter(|_| self.is_shown(&item.key));
            self.record.chosen_labels.set(*index, chosen_labels);
        }
    }

    /// The saved session of each item held, by plan index.
    pub(super) fn item_sessions(&self) -> BTreeMap<usize, Option<Value>> {
        self.session
            .save()
            .items
            .into_iter()
            .map(|(index, item)| (index, item.session))
            .collect()
    }

    /// Writes the session of each item held whose saved session differs
    /// from the one `before` the change, as for an item a move left or
    /// reached.
    pub(in crate::attempts) async fn update_changed_items(
        &mut self,
        transaction: &mut Transaction,
        before: &Before,
    ) -> Result<(), ApiError> {
        let changed: Vec<ItemWrite> = self
            .item_sessions()
            .into_iter()
            .filter(|(index, session)| {
                session.is_some() && before.item_sessions.get(index) != Some(session)
            })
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
        if !self.rows.contains_key(&index) {
            return self.update_items(transaction, &[write]).await;
        }
        let (session, interaction_states) = self.revised(&write)?;
        sqlx::query(
            "UPDATE item_sessions
             SET session = $3::json, revision = $4, interaction_states = $5::json
             WHERE attempt_id = $1 AND plan_index = $2",
        )
        .bind(self.record.id)
        .bind(stored_index(index)?)
        .bind(session)
        .bind(revision)
        .bind(interaction_states)
        .execute(&mut **transaction)
        .await?;
        Ok(())
    }

    /// Gives the item session that `write` names its revision, and returns
    /// the JSON its row holds of the session and of its interaction states.
    fn revised(&mut self, write: &ItemWrite) -> Result<(String, String), ApiError> {
        let session = self.session.save_item_session(write.index).ok_or_else(|| {
            ApiError::unusable_stored("attempt", "the item session to store was not restored")
        })?;
        let row = self.rows.entry(write.index).or_insert_with(|| ItemRow {
            revision: write.revision,
            interaction_states: InteractionStates::default(),
        });
        row.revision = write.revision;
        let interaction_states = row.interaction_states.stored();
        Ok((session.to_string(), interaction_states.to_string()))
    }

    /// Writes the item sessions `writes` names, in one statement however
    /// many they are, with their items where they have no row.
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
            let (session, interaction_states) = self.revised(write)?;
            indexes.push(stored_index(write.index)?);
            sessions.push(session);
            states.push(interaction_states);
        }
        let revisions: Vec<i32> = writes.iter().map(|write| write.revision).collect();
        let planned = writes
            .iter()
            .map(|write| self.planned(write.index))
            .collect::<Result<Vec<_>, _>>()?;
        let planned = ItemArrays::of(planned.into_iter());
        // The sessions and the states, which hold every response, are given
        // away, so that they are freed once encoded, before the statement is
        // written to the connection.
        sqlx::query(
            "INSERT INTO item_sessions
                 (tenant_id, attempt_id, plan_index, item_key, item_id, item_version, instance,
                  session, revision, interaction_states)
             SELECT $1, $2, *
             FROM unnest($3::integer[], $4::text[], $5::uuid[], $6::integer[], $7::json[],
                         $8::json[], $9::integer[], $10::json[])
             ON CONFLICT (tenant_id, attempt_id, plan_index)
             DO UPDATE SET session = excluded.session, revision = excluded.revision,
                           interaction_states = excluded.interaction_states",
        )
        .bind(self.record.tenant)
        .bind(self.record.id)
        .bind(&indexes)
        .bind(&planned.keys)
        .bind(&planned.items)
        .bind(&planned.versions)
        .bind(&planned.instances)
        .bind(sessions)
        .bind(&revisions)
        .bind(states)
        .execute(&mut **transaction)
        .await?;
        Ok(())
    }

    /// Keeps the stored parts of the session that an end of the attempt could
    /// not read, beside what the end writes in their place.
    pub(in crate::attempts) async fn keep_unreadable(
        &self,
        transaction: &mut Transaction,
    ) -> Result<(), ApiError> {
        let stored = |indexes: &BTreeSet<usize>| {
            let indexes = indexes.iter().copied().map(stored_index);
            indexes.collect::<Result<Vec<i32>, _>>()
        };
        let items = stored(&self.unreadable.items)?;
        let states = stored(&self.unreadable.states)?;
        if !items.is_empty() || !states.is_empty() {
            sqlx::query(
                "UPDATE item_sessions
                 SET unreadable = CASE WHEN plan_index = ANY ($2)
                         THEN json_build_object(
                             'session', session, 'interaction_states', interaction_states)
                         ELSE json_build_object('interaction_states', interaction_states) END
                 WHERE attempt_id = $1 AND plan_index = ANY ($2 || $3)",
            )
            .bind(self.record.id)
            .bind(items)
            .bind(states)
            .execute(&mut **transaction)
            .await?;
        }
        if self.unreadable.test {
            sqlx::query("UPDATE attempts SET unreadable = test_session WHERE attempt_id = $1")
                .bind(self.record.id)
                .execute(&mut **transaction)
                .await?;
        }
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

/// An attempt before a change, which what the change writes is told from.
#[derive(Debug)]
pub(in crate::attempts) struct Before {
    /// Whether each item restored, in order of plan index, was presented.
    pub(in crate::attempts) presented: Vec<bool>,
    /// The saved session of each item held, by plan index.
    pub(in crate::attempts) item_sessions: BTreeMap<usize, Option<Value>>,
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
        plan: &BTreeMap<usize, PlannedItem>,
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
