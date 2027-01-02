//! An attempt's runtime session, kept in the three kinds of row
//! [`super`] describes, restored from them ([`stored`]) with the attempt
//! record locked, so that changes to one attempt apply one at a time, and
//! written back ([`writes`]). A completed one is restored for a reading too,
//! from a snapshot that locks nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::future;
use std::sync::Arc;

use provatia_qti::{Identifier, NavigationMode};
use provatia_qti_runtime::{
    HeldKeys, ItemContent, ItemKey, ItemSession, ItemState, Move, Plan, StageRequest, TestContent,
    TestInputError, TestSession, TestState, WholePlan,
};
use provatia_service::log;
use serde_json::{Value, json};
use time::OffsetDateTime;

mod stored;
mod writes;

use stored::{RecordLock, RestoredItems, StoredAttempt, Unreadable, stored_sections};
pub(super) use stored::{Restore, begin_reading};
use writes::FollowedState;
pub(super) use writes::{Before, ItemWrite};

use super::AttemptState;
use super::breaks::Breaks;
use super::completion;
use super::effects::{self, Effect};
use super::interaction_states::InteractionStates;
use super::plan::PlannedItem;
use super::recorded;
use super::reevaluation::{LeftOut, Refused};
use super::rejections::{
    Input, awaiting_opening, awaiting_stage, completed, input_rejected, suspended,
};
use super::responded::{ChosenLabels, ItemSet, QuestionsAnswered};
use super::status::{AttemptStatus, NamedTestPart, PositionChange};
use super::timers::Timers;
use super::trail::{Action, SuspensionReason, TrailKind};
use crate::api::problem::ApiError;
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::content::test_content::{self, Replacements, Source};
use crate::content::tests_at_hand::TestsAtHand;
use crate::database::{Opening, Transaction};
use crate::deliveries::ReviewPolicy;
use crate::events::EventActor;
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId, TestId};
use crate::timestamps::{moment, timestamp};

/// What an attempt whose session knows its plan follows of the session's
/// adaptive sections, as of when it was restored or its record was last
/// written: the next write tells the CAT engines what differs since.
#[derive(Default)]
pub(super) struct Stages {
    /// The stage the session awaits.
    awaited: Option<StageRequest>,
    /// The sections whose engines it owes a last report.
    owed: Vec<Identifier>,
    /// The sections whose engines it asks and tells nothing more.
    finished: Vec<Identifier>,
}

impl Stages {
    /// Those of `session`, a session of `content`.
    fn of(session: &TestSession, content: &TestContent) -> Self {
        let owed = session.last_reports(content).into_iter();
        Self {
            awaited: session.stage_request(content),
            owed: owed.map(|report| report.section).collect(),
            finished: session.finished_adaptive_sections(),
        }
    }
}

/// What an attempt follows of the adaptive sections of its session, by what
/// the session knows of its plan.
pub(super) trait Following: Plan + Sized {
    /// What a write of the record compares with the session's adaptive
    /// sections.
    type Stages;

    /// Follows the adaptive sections of the session of `attempt`, whose
    /// record `transaction` has just written.
    fn follow_sections(
        attempt: &mut AttemptSession<Self>,
        transaction: &mut Transaction,
    ) -> impl Future<Output = Result<(), ApiError>> + Send;
}

/// A session with its whole plan takes the inputs that ask a CAT engine
/// for a stage, take one up, or leave an adaptive section.
impl Following for WholePlan {
    type Stages = Stages;

    fn follow_sections(
        attempt: &mut AttemptSession,
        transaction: &mut Transaction,
    ) -> impl Future<Output = Result<(), ApiError>> + Send {
        attempt.follow_sections(transaction)
    }
}

/// A session restored with only its items takes no input that changes its
/// adaptive sections.
impl Following for HeldKeys {
    type Stages = ();

    fn follow_sections(
        _: &mut AttemptSession<Self>,
        _: &mut Transaction,
    ) -> impl Future<Output = Result<(), ApiError>> + Send {
        future::ready(Ok(()))
    }
}

/// An attempt apart from its items: its identity, its record as restored
/// and as the next write of the record stores it, and its content.
pub(super) struct AttemptRecord {
    pub(super) tenant: TenantId,
    pub(super) id: AttemptId,
    pub(super) delivery: DeliveryId,
    /// The test version the delivery delivers.
    pub(super) test: (TestId, i32),
    /// The candidate's identifier, as the client gave it.
    pub(super) candidate: String,
    /// Whether the attempt is a preview.
    pub(super) preview: bool,
    /// The attempt's PNP document, as stored.
    pub(super) pnp_document: Option<String>,
    pub(super) state: AttemptState,
    /// The content the delivery's test version pins, with the replacements.
    pub(super) content: Arc<CachedTest>,
    /// The version of the stored state and position.
    version: i32,
    /// The state and position last stored; a change that alters them
    /// advances `version`.
    stored_state: FollowedState,
    /// Whether a timed unit ended or its time limit changed other than by the
    /// passage of time, which the next write of the record advances `version`
    /// for.
    limits_changed: bool,
    /// Why the stored position last changed.
    pub(super) position_change: PositionChange,
    /// Why the position changes if the next write of the record changes
    /// it: a time limit elapsing, unless the request moves the candidate or
    /// ends the attempt, or a stage or its absence ends a wait, and sets it
    /// so.
    pub(super) change: PositionChange,
    /// The deadline the last write of the record gave the queue, which the
    /// session restored states: the queue's row, read with the record, may
    /// be older than the record where the request waited for its lock.
    deadline: Option<OffsetDateTime>,
    /// The adaptive sections a CAT engine that did not recover cut short,
    /// which the next write of the record stores.
    pub(super) sections_cut_short: Vec<Identifier>,
    /// The scheduled test parts that closed before the attempt started.
    test_parts_closed_before_start: Vec<NamedTestPart>,
    /// How many items have been presented, which the next write of the
    /// record stores.
    items_presented: i32,
    /// The items that hold a response the candidate gave, those restored
    /// or not, as of the last write of the record.
    pub(super) responded: ItemSet,
    /// The items that ask for an answer, hold none, and are closed, so that
    /// they take none any more, those restored or not, as of the last write
    /// of the record.
    pub(super) closed_unanswered: ItemSet,
    /// The labels of the choices chosen in the items that have labels,
    /// those restored or not, as of the last write of the record.
    pub(super) chosen_labels: ChosenLabels,
    /// How many questions are answered of the items that stand for several,
    /// those restored or not, as of the last write of the record.
    pub(super) questions_answered: QuestionsAnswered,
    /// The bytes by which the candidate's changes have made the responses
    /// of the attempt longer, which the next write of the record stores.
    pub(super) response_bytes: i64,
    /// The kernel's time of the request, at which the session's time limits
    /// were applied and its timers are read.
    pub(super) now: OffsetDateTime,
    /// The end of the attempt's delivery, if it has one.
    pub(super) ends_at: Option<OffsetDateTime>,
    /// Whether the attempt's delivery has a candidate's end wait for every
    /// answer.
    pub(super) end_waits_for_answers: bool,
    /// The minutes before the end of a time limit at which the delivery has
    /// its candidates warned.
    pub(super) time_warning_minutes: i32,
    /// The breaks of its candidate.
    pub(super) breaks: Breaks,
    /// The highest `order` of the suspensions and resumptions asked for with
    /// one, 0 before the first.
    pub(super) order_taken: i64,
    /// The review policy that holds for the attempt: its own, if a client
    /// gave it one, or its delivery's.
    pub(super) review_policy: ReviewPolicy,
    /// The number of the delivery's latest rescoring when the attempt
    /// started, whose replacements its plan pins, 0 before the first.
    pub(super) pinned_rescoring: i32,
    /// The number of the delivery's rescoring whose replacements the item
    /// sessions were re-evaluated against, 0 before the first.
    pub(super) scored_rescoring: i32,
    /// The rescorings up to `scored_rescoring` whose replacement the
    /// sessions of the item refused.
    pub(super) refused_rescorings: Refused,
    /// The replacements of the rescorings up to `pinned_rescoring`, which
    /// the plan pins, and of those after it up to `scored_rescoring`, which
    /// the item sessions were re-evaluated against.
    pub(super) replacements: Replacements,
    /// The items the last rescoring of which their sessions refused, each
    /// with that rescoring.
    pub(super) left_out: Vec<(ItemId, LeftOut)>,
    /// The instance's cache of content, from which a change takes the
    /// content of replacements.
    pub(super) cache: Arc<ContentCache>,
}

impl AttemptRecord {
    /// Keeps the reason of the last change of the position, the candidate's
    /// start or move into the section, as the wait for a stage it led to
    /// ends.
    pub(super) const fn end_wait(&mut self) {
        self.change = self.position_change;
    }

    /// Makes `change`, what ended the adaptive section that the attempt awaited
    /// a stage of, the reason of its next position, or of its end, which a
    /// suspended attempt reaches once it is resumed.
    pub(super) const fn end_section(&mut self, change: PositionChange) {
        self.position_change = change;
        self.end_wait();
    }
}

/// An attempt restored for a change, its record locked until the transaction
/// ends, or, completed, for a reading. Its session knows the whole plan, or,
/// for one item, only the keys of the items it holds.
pub(super) struct AttemptSession<P: Following = WholePlan> {
    /// The attempt apart from its items, which a session holding fewer
    /// items keeps whole.
    pub(super) record: AttemptRecord,
    /// The items restored, as the plan holds them, by plan index.
    pub(super) plan: BTreeMap<usize, PlannedItem>,
    /// The runtime's session.
    pub(super) session: TestSession<P>,
    /// What the row of each item session restored that has one records
    /// beside the session, by plan index.
    rows: BTreeMap<usize, ItemRow>,
    /// What an end of the attempt could not read of its stored session.
    unreadable: Unreadable,
    /// What the attempt follows of its session's adaptive sections.
    stages: P::Stages,
}

impl AttemptSession {
    /// Locks the record of the attempt `id` of `tenant` and restores the
    /// attempt, with its content from `cache` and the items `restore`
    /// names, as of the kernel's time: a timed unit whose maximum time has
    /// elapsed is ended, with every item restored, and the attempt is
    /// completed when the test has ended, as the kernel, in the transaction.
    /// Through each outage that it has yet to, the attempt stands still first,
    /// once what was due before that is applied.
    pub(super) async fn lock(
        transaction: &mut Transaction,
        cache: &Arc<ContentCache>,
        tenant: TenantId,
        id: AttemptId,
        restore: Restore<'_>,
    ) -> Result<Self, ApiError> {
        let mut tests = TestsAtHand::new(cache, tenant);
        loop {
            let read = StoredAttempt::read(transaction, &tests, id, RecordLock::Exclusive).await;
            let stored = match read {
                Ok(stored) => stored,
                Err(halt) => {
                    tests.read(halt, Source::Within(transaction)).await?;
                    continue;
                }
            };
            let Some(ended_at) = stored.outage_ended_at else {
                return Self::of_stored(transaction, stored, restore).await;
            };
            let mut attempt = Self::of_stored(transaction, stored, Restore::Ending).await?;
            attempt.stand_still(transaction, ended_at).await?;
        }
    }

    /// Opens a transaction for a request to the attempt `id` of `tenant`, and
    /// restores the attempt in it as [`AttemptSession::lock`] does, once what
    /// is due is applied ([`StoredAttempt::begin`]).
    pub(super) async fn begin(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        attempt: (TenantId, AttemptId),
        restore: Restore<'_>,
    ) -> Result<(Transaction, Self), ApiError> {
        let (mut transaction, stored) =
            StoredAttempt::begin(opening, cache, attempt, RecordLock::Exclusive).await?;
        let attempt = Self::of_stored(&mut transaction, stored, restore).await?;
        Ok((transaction, attempt))
    }

    /// Opens a transaction for a reading of the completed
    /// attempt `id` of `tenant`, as [`StoredAttempt::begin_completed`] does,
    /// and restores it in it with every item; `None` unless it is completed.
    pub(super) async fn begin_completed(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        attempt: (TenantId, AttemptId),
    ) -> Result<Option<(Transaction, Self)>, ApiError> {
        let Some((mut transaction, stored)) =
            StoredAttempt::begin_completed(opening, cache, attempt).await?
        else {
            return Ok(None);
        };
        let attempt = Self::of_stored(&mut transaction, stored, Restore::All).await?;
        Ok(Some((transaction, attempt)))
    }

    /// The attempt `stored` holds, restored as [`AttemptSession::lock`]
    /// restores it. An attempt open at its delivery's end, once that has
    /// passed, is restored with every item as of the end and completed then. A
    /// break that reached its limit before ends there, whenever that is
    /// found, so that the attempt's time runs from the limit.
    async fn of_stored(
        transaction: &mut Transaction,
        mut stored: StoredAttempt,
        restore: Restore<'_>,
    ) -> Result<Self, ApiError> {
        if stored.is_due() {
            // What is due writes the attempt's deadline and may then lock the
            // delivery, as a completion does, and as PostgreSQL does to check
            // the foreign key of a row that one transaction writes twice.
            // Applying the delivery's end locks the delivery and then the
            // deadlines, so the delivery is locked first here too.
            stored.lock_delivery(transaction).await?;
        }
        let record = &stored.record;
        let now = stored.now;
        let ended = record
            .ends_at
            .filter(|ends_at| *ends_at <= now && record.state != AttemptState::Completed);
        let (restore, now) = match (ended, restore) {
            (Some(ends_at), _) => (Restore::Ending, ends_at),
            (None, Restore::Ending) => (restore, now),
            // Ending a timed unit reads every item.
            (None, _) if record.due_at.is_some_and(|due| due <= now) => (Restore::All, now),
            (None, _) => (restore, now),
        };
        let limit = record
            .breaks
            .limit_reached_at()
            .filter(|limit| *limit < now || (*limit == now && ended.is_none()));
        let (restored, elapsed) =
            RestoredItems::for_change(transaction, &stored, restore, now).await?;
        // A session restored as ended has no break left to end.
        let limit = limit.filter(|_| restored.session.state() != TestState::Closed);
        let is_open = stored.record.state != AttemptState::Completed;
        let stages = if is_open && restored.session.state() == TestState::Closed {
            // A session restored as ended does not tell what it had asked of
            // its engines, so that everything it leaves differs.
            Stages::default()
        } else {
            Stages::of(&restored.session, &stored.content)
        };
        let mut attempt = Self::restored(stored, restored, stages, limit.unwrap_or(now))?;
        if limit.is_some() {
            attempt.end_break_at_limit(transaction).await?;
            attempt.record.now = now;
            attempt.record.change = PositionChange::TimeLimitElapsed;
        }
        let elapsed = elapsed
            || (limit.is_some() && attempt.deadline().is_some_and(|deadline| deadline <= now));
        if elapsed {
            attempt.end_elapsed(transaction).await?;
        }
        if ended.is_some() && attempt.record.state != AttemptState::Completed {
            attempt.end_with_delivery(transaction).await?;
        }
        Ok(attempt)
    }

    /// Ends the candidate's break as the kernel, in the attempt restored as
    /// of the moment the break reached its limit.
    async fn end_break_at_limit(&mut self, transaction: &mut Transaction) -> Result<(), ApiError> {
        let before = self.before_change();
        self.resume()?;
        effects::write(
            transaction,
            (EventActor::Kernel, None),
            self,
            Effect::Resumed(Some(SuspensionReason::Break)),
            &before,
        )
        .await
    }

    /// Has the attempt, restored with every item as of the moment its time
    /// began to stand still in an outage, stand still until the outage
    /// `ended_at`, as in a suspension by the kernel from the one to the other
    /// (`specs/kernel/outages` "Time during an outage"). One completed since, or
    /// whose session cannot be restored for its walk, only passes over the
    /// outage.
    async fn stand_still(
        &mut self,
        transaction: &mut Transaction,
        ended_at: OffsetDateTime,
    ) -> Result<(), ApiError> {
        if self.session.state() == TestState::Closed {
            sqlx::query(
                "UPDATE attempts SET time_runs_from = greatest(time_runs_from, $2) WHERE attempt_id = $1",
            )
            .bind(self.record.id)
            .bind(ended_at)
            .execute(&mut **transaction)
            .await?;
            return Ok(());
        }
        let before = self.before_change();
        self.suspend()?;
        self.append_for_outage(transaction, TrailKind::Suspended)
            .await?;
        self.record.now = ended_at;
        self.resume()?;
        self.append_for_outage(transaction, TrailKind::Resumed)
            .await?;
        self.change_limits();
        completion::write(transaction, self, EventActor::Kernel, &before).await
    }

    /// Appends `kind`, a suspension or a resumption by the kernel for an outage,
    /// to the attempt's trail.
    async fn append_for_outage(
        &self,
        transaction: &mut Transaction,
        kind: TrailKind,
    ) -> Result<(), ApiError> {
        let action = Action::of(kind, EventActor::Kernel, self.record.now);
        self.append_to_trail(transaction, action.for_reason(SuspensionReason::Outage))
            .await
    }

    /// Completes the attempt, restored with every item as of its delivery's
    /// end, at that end: its test session is terminated with the responses
    /// recorded before it, and the kernel completes it.
    async fn end_with_delivery(&mut self, transaction: &mut Transaction) -> Result<(), ApiError> {
        let presented = self.presented();
        self.record.change = PositionChange::DeliveryEnded;
        self.terminate()?;
        self.append_to_trail(
            transaction,
            Action::of(
                TrailKind::DeliveryEnded,
                EventActor::Kernel,
                self.record.now,
            ),
        )
        .await?;
        completion::complete(transaction, self, EventActor::Kernel, &presented).await
    }

    /// Ends each timed unit whose maximum time has elapsed, every item
    /// restored, and writes what that changes: the attempt completed by the
    /// kernel when the test has ended, as of the moment it did, and
    /// otherwise the record and the item sessions closed.
    async fn end_elapsed(&mut self, transaction: &mut Transaction) -> Result<(), ApiError> {
        let before = self.before_change();
        let left = self
            .session
            .position(&self.record.content)
            .map(|position| (position.key.clone(), position.test_part.clone()));
        let now = timestamp(self.record.now);
        let mut elapsed = Vec::new();
        // Each moment by itself, since the trail gives it, however late the
        // kernel comes to it.
        while let Some(reached) = self
            .session
            .next_expiry(&self.record.content)
            .filter(|reached| *reached <= now)
        {
            let (awaited, position) = (self.session.awaited_opening().is_some(), self.position());
            let ended = self
                .session
                .end_elapsed(&self.record.content, reached)
                .map_err(|error| ApiError::unusable_stored("attempt", &log::chain(&error)))?;
            let reached = moment(reached).unwrap_or(self.record.now);
            for unit in &ended {
                let action = Action::of(TrailKind::TimeLimitElapsed, EventActor::Kernel, reached);
                self.append_to_trail(transaction, action.on_unit(unit, None))
                    .await?;
            }
            elapsed.extend(ended);
            // The last moment that moved the candidate gives the reason.
            if self.position() != position {
                self.record.change = if awaited {
                    PositionChange::TestPartOpened
                } else {
                    PositionChange::TimeLimitElapsed
                };
            }
            if self.session.state() == TestState::Closed {
                self.record.now = reached;
            }
        }
        // The end of a unit closes its items also where the candidate stays
        // at one of them, as in a nonlinear test part.
        if !elapsed.is_empty() {
            self.change_limits();
        }
        self.move_on(transaction, left.as_ref(), &elapsed).await?;
        completion::write(transaction, self, EventActor::Kernel, &before).await
    }

    /// Moves the candidate to the next item, as their own move would, where
    /// the time of `left`, the item they were at in a linear test part, is
    /// among the units `elapsed` ended and the candidate is still there. A
    /// move that the candidate could not make either, as one held by the
    /// minimum time of a section, is not made, and the item offers it once
    /// that time has passed.
    async fn move_on(
        &mut self,
        transaction: &mut Transaction,
        left: Option<&(ItemKey, Identifier)>,
        elapsed: &[Identifier],
    ) -> Result<(), ApiError> {
        let Some((key, part)) = left else {
            return Ok(());
        };
        let linear = self
            .record
            .content
            .test()
            .test_parts
            .iter()
            .any(|test_part| {
                test_part.identifier == *part && test_part.navigation_mode == NavigationMode::Linear
            });
        // An item reference drawn twice names both instances, so the item
        // the candidate is at is the one closed.
        let closed = self
            .session
            .item_session(&self.record.content, key)
            .is_some_and(|session| session.state() == ItemState::Closed);
        if !linear
            || !closed
            || !elapsed.contains(&key.reference)
            || self.position().as_ref() != Some(key)
        {
            return Ok(());
        }
        let moved =
            self.session
                .navigate(&self.record.content, timestamp(self.record.now), Move::Next);
        if moved.is_err() {
            return Ok(());
        }
        let destination = self.position();
        self.append_to_trail(
            transaction,
            Action::of(TrailKind::Navigated, EventActor::Kernel, self.record.now)
                .on_item(destination.as_ref()),
        )
        .await
    }

    /// The attempt as it stands, before a change.
    pub(super) fn before_change(&self) -> Before {
        Before {
            presented: self.presented(),
            item_sessions: self.item_sessions(),
        }
    }

    /// Whether each item restored, by plan index, has been presented.
    pub(super) fn presented(&self) -> Vec<bool> {
        self.plan
            .keys()
            .map(|index| self.was_presented(*index))
            .collect()
    }

    /// Ends the test session of the open attempt with the responses recorded
    /// so far, unless it was restored as ended ([`Restore::Ending`]).
    pub(super) fn terminate(&mut self) -> Result<(), ApiError> {
        if self.session.state() == TestState::Closed {
            return Ok(());
        }
        self.session
            .terminate(&self.record.content, timestamp(self.record.now))
            .map_err(|rejection| {
                effects::rejected("an open attempt cannot be terminated", &rejection)
            })
    }

    /// Suspends the attempt, in progress.
    pub(super) fn suspend(&mut self) -> Result<(), ApiError> {
        self.session
            .suspend(&self.record.content, timestamp(self.record.now))
            .map_err(|rejection| {
                effects::rejected("an attempt in progress cannot be suspended", &rejection)
            })?;
        self.record.state = AttemptState::Suspended;
        Ok(())
    }

    /// Resumes the attempt, suspended, which ends a break of its candidate.
    /// It goes on past an adaptive section, or into a scheduled test part,
    /// whose wait ended meanwhile.
    pub(super) fn resume(&mut self) -> Result<(), ApiError> {
        let awaited = self.session.awaited_opening().is_some();
        self.session
            .resume(&self.record.content, timestamp(self.record.now))
            .map_err(|rejection| {
                effects::rejected("a suspended attempt cannot be resumed", &rejection)
            })?;
        self.record.end_wait();
        if awaited && self.session.awaited_opening().is_none() {
            self.record.change = PositionChange::TestPartOpened;
        }
        self.record.breaks.end(self.record.now);
        self.record.state = AttemptState::InProgress;
        Ok(())
    }

    /// Records that a timed unit ended or its time limit changed other than
    /// by the passage of time, as when time is granted, so that the next
    /// write of the record advances the version and wakes the candidate's
    /// waiting request.
    pub(super) fn change_limits(&mut self) {
        self.record.limits_changed = true;
    }

    /// Counts the current item as presented, when it first is.
    pub(super) fn count_presented(&mut self) {
        self.record.items_presented += 1;
    }

    /// The items annulled whose points the candidate has, those they never
    /// opened too.
    pub(super) fn annulled_items(&self) -> BTreeSet<ItemId> {
        let keys = self.session.annulled_items(&self.record.content);
        keys.filter_map(|key| self.plan.get(&self.index_of(key)?))
            .map(|planned| planned.item)
            .collect()
    }
}

impl AttemptSession<HeldKeys> {
    /// Opens a transaction for a candidate's change to the item of `key` of
    /// the attempt `id` of `tenant`, once what is due is applied
    /// ([`StoredAttempt::begin`]), and restores the attempt in it with its
    /// record locked: with the current item and that item, and without the
    /// plan, whose row is read only for an item that the candidate is not
    /// at, or that was not presented.
    pub(super) async fn begin_item(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        attempt: (TenantId, AttemptId),
        key: &ItemKey,
    ) -> Result<(Transaction, Self), ApiError> {
        let (mut transaction, stored) =
            StoredAttempt::begin(opening, cache, attempt, RecordLock::Exclusive).await?;
        let attempt = Self::of_item(&mut transaction, stored, key).await?;
        Ok((transaction, attempt))
    }

    /// Opens a transaction for a reading of the item of
    /// `key` of the completed attempt `id` of `tenant`, as
    /// [`StoredAttempt::begin_completed`] does, and restores it in it as
    /// [`AttemptSession::begin_item`] does; `None` unless it is completed.
    pub(super) async fn begin_completed_item(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        attempt: (TenantId, AttemptId),
        key: &ItemKey,
    ) -> Result<Option<(Transaction, Self)>, ApiError> {
        let Some((mut transaction, stored)) =
            StoredAttempt::begin_completed(opening, cache, attempt).await?
        else {
            return Ok(None);
        };
        let attempt = Self::of_item(&mut transaction, stored, key).await?;
        Ok(Some((transaction, attempt)))
    }

    /// Applies `input`, by which the candidate changes the item of `item`, to
    /// the session, given with the attempt's content; one that a suspended
    /// attempt takes leaves it suspended, its time standing still.
    pub(super) fn change_item(
        &mut self,
        item: &ItemKey,
        input: impl FnOnce(&mut TestSession<HeldKeys>, &TestContent) -> Result<(), TestInputError>,
    ) -> Result<(), ApiError> {
        let content: &TestContent = &self.record.content;
        if self.record.state == AttemptState::Suspended {
            self.session
                .during_suspension(|session| input(session, content))
        } else {
            input(&mut self.session, content)
        }
        .map_err(|rejection| input_rejected(Input::Save(item), &rejection))
    }

    /// The attempt `stored` holds, restored with the current item and the
    /// item of `key`.
    async fn of_item(
        transaction: &mut Transaction,
        stored: StoredAttempt,
        key: &ItemKey,
    ) -> Result<Self, ApiError> {
        let now = stored.now;
        let restored = RestoredItems::of_item(transaction, &stored, key).await?;
        Self::restored(stored, restored, (), now)
    }
}

impl<P: Following> AttemptSession<P> {
    /// The attempt `stored` holds, restored with the items of `restored`,
    /// following `stages` of its session, as of `now`.
    fn restored(
        stored: StoredAttempt,
        restored: RestoredItems<P>,
        stages: P::Stages,
        now: OffsetDateTime,
    ) -> Result<Self, ApiError> {
        let RestoredItems {
            session,
            plan,
            rows,
            unreadable,
        } = restored;
        let StoredAttempt {
            tenant,
            id,
            record,
            replacements,
            left_out,
            content,
            cache,
            ..
        } = stored;
        let stored_state = FollowedState::of(
            (record.state, record.breaks.is_running()),
            &session,
            &content,
            &plan,
        )?;
        let deadline = next_deadline(&session, &content, &record.breaks);
        Ok(Self {
            record: AttemptRecord {
                tenant,
                id,
                delivery: record.delivery_id,
                test: (record.test_id, record.test_version),
                candidate: record.candidate,
                preview: record.preview,
                pnp_document: record.pnp_document,
                state: record.state,
                content,
                version: record.version,
                stored_state,
                limits_changed: false,
                position_change: record.position_change,
                change: PositionChange::TimeLimitElapsed,
                deadline,
                sections_cut_short: stored_sections(&record.sections_cut_short)?,
                test_parts_closed_before_start: record.test_parts_closed_before_start.0,
                items_presented: record.items_presented,
                responded: record.responded,
                closed_unanswered: record.closed_unanswered,
                chosen_labels: record.chosen_labels,
                questions_answered: record.questions_answered,
                response_bytes: record.response_bytes,
                now,
                ends_at: record.ends_at,
                end_waits_for_answers: record.end_waits_for_answers,
                time_warning_minutes: record.time_warning_minutes,
                breaks: record.breaks,
                order_taken: record.order_taken,
                review_policy: record.review_policy,
                pinned_rescoring: record.pinned_rescoring,
                scored_rescoring: record.scored_rescoring,
                refused_rescorings: record.refused_rescorings,
                replacements,
                left_out,
                cache,
            },
            plan,
            session,
            rows,
            unreadable,
            stages,
        })
    }

    /// The next moment at which time alone changes the attempt, which its
    /// deadline in the queue is to hold.
    pub(super) fn deadline(&self) -> Option<OffsetDateTime> {
        next_deadline(&self.session, &self.record.content, &self.record.breaks)
    }

    /// The attempt as the candidate follows it, as of the request.
    pub(super) fn status(&self) -> AttemptStatus {
        let timers = Timers::of(&self.session, &self.record.content, self.record.now);
        AttemptStatus::new(
            self.record.id,
            (
                self.record.state,
                self.record.version,
                self.record.stored_state.awaiting_stage,
            ),
            (self.position().as_ref(), self.record.position_change),
            (&timers, self.record.time_warning_minutes),
            (
                self.record.stored_state.awaiting_test_part.clone(),
                self.record.test_parts_closed_before_start.clone(),
            ),
            (self.record.ends_at, &self.record.breaks),
            self.record.now,
        )
    }

    /// Whether the item at `index` has been presented: its session has a
    /// row, and an attempt at it has begun. The session of an item the
    /// candidate left before it was presented, or that a rescoring
    /// re-evaluated, has a row and no attempt.
    pub(super) fn was_presented(&self, index: usize) -> bool {
        self.rows.contains_key(&index)
            && self
                .plan
                .get(&index)
                .and_then(|item| self.session.item_session(&self.record.content, &item.key))
                .is_some_and(|session| session.num_attempts() > 0)
    }

    /// Refuses a change unless the attempt is open: in progress or
    /// suspended.
    pub(super) fn require_open(&self) -> Result<(), ApiError> {
        match self.record.state {
            AttemptState::InProgress | AttemptState::Suspended => Ok(()),
            AttemptState::Completed => Err(completed()),
        }
    }

    /// Refuses a change unless the attempt is in progress.
    pub(super) fn require_in_progress(&self) -> Result<(), ApiError> {
        match self.record.state {
            AttemptState::InProgress => Ok(()),
            AttemptState::Suspended => Err(suspended()),
            AttemptState::Completed => Err(completed()),
        }
    }

    /// The key of the item the candidate is at.
    pub(super) fn position(&self) -> Option<ItemKey> {
        self.session
            .position(&self.record.content)
            .map(|position| position.key.clone())
    }

    /// The key of the item the candidate is at, which an attempt in
    /// progress has unless it awaits a stage or the opening of a test part,
    /// which is refused (`awaiting_stage`, `awaiting_opening`).
    pub(super) fn current_key(&self) -> Result<ItemKey, ApiError> {
        match self.session.state() {
            TestState::AwaitingStage => return Err(awaiting_stage()),
            TestState::AwaitingOpening => return Err(awaiting_opening()),
            _ => {}
        }
        self.position().ok_or_else(|| {
            ApiError::internal(
                "an attempt in progress has no current item",
                [("attempt", json!(self.record.id))],
            )
        })
    }

    /// The plan index of the item the candidate is at, refused as
    /// [`Self::current_key`] refuses it.
    pub(super) fn current_index(&self) -> Result<usize, ApiError> {
        let key = self.current_key()?;
        self.index_of(&key).ok_or_else(|| {
            ApiError::unusable_stored("attempt", "the current item lies outside the plan")
        })
    }

    /// The plan index of the item of `key`: its position in the order the
    /// attempt presents its items.
    pub(super) fn index_of(&self, key: &ItemKey) -> Option<usize> {
        index_in(&self.plan, key)
    }

    /// The item the attempt delivers at `index`, which the attempt was
    /// restored with.
    pub(super) fn planned(&self, index: usize) -> Result<&PlannedItem, ApiError> {
        self.plan.get(&index).ok_or_else(|| {
            ApiError::internal(
                "an item the request needs was not restored",
                [("index", json!(index))],
            )
        })
    }

    /// The number of the version of the item `planned` whose processing gave
    /// its session's outcomes: the replacement its session was re-evaluated
    /// against, or else the version delivered.
    pub(super) fn scored_version(&self, planned: &PlannedItem) -> i32 {
        let replacement = self.record.replacements.of(planned.item);
        replacement.version.unwrap_or(planned.version)
    }

    /// The version that scored the item `planned`, where it is another than the
    /// one delivered.
    pub(super) fn rescored_by(
        &self,
        planned: &PlannedItem,
    ) -> Result<Option<&CachedItem>, ApiError> {
        let version = self.scored_version(planned);
        (version != planned.version)
            .then(|| self.record.content.item_version(planned.item, version))
            .transpose()
    }

    /// The number of the test version whose scoring gives the test's
    /// outcomes: the one a rescoring put in place, or else the version
    /// delivered.
    pub(super) fn scored_test_version(&self) -> i32 {
        let scoring = self.record.replacements.scoring();
        scoring.unwrap_or(self.record.test.1)
    }

    /// The last rescoring of the item `planned`, where its sessions refused
    /// it.
    pub(super) fn left_out(&self, planned: &PlannedItem) -> Option<LeftOut> {
        self.record
            .left_out
            .iter()
            .find(|(item, _)| *item == planned.item)
            .map(|(_, left_out)| *left_out)
    }

    /// The content the attempt was delivered: that of its test version with
    /// the replacements its plan pins, and without those its item sessions
    /// were re-evaluated against since, whose markup the candidate was
    /// never shown.
    pub(super) async fn delivered_content(
        &self,
        transaction: &mut Transaction,
    ) -> Result<Arc<CachedTest>, ApiError> {
        if self.record.replacements.reevaluated().is_empty() {
            return Ok(Arc::clone(&self.record.content));
        }
        test_content::replaced(
            transaction,
            &self.record.cache,
            self.record.tenant,
            self.record.test,
            &self.record.replacements.delivered(),
        )
        .await
    }

    /// The content of the item of `key` and its session, which the attempt
    /// was restored with.
    pub(super) fn item(
        &self,
        key: &ItemKey,
    ) -> Result<(&ItemContent, Cow<'_, ItemSession>), ApiError> {
        self.record
            .content
            .item(&key.reference)
            .zip(self.session.item_session(&self.record.content, key))
            .ok_or_else(|| {
                ApiError::internal(
                    "an item session the request needs was not restored",
                    [("item", json!(key.to_string()))],
                )
            })
    }

    /// Whether the candidate may see the item of `key` and their responses to
    /// it: until its last attempt ends, and then where its effective
    /// `allow-review` is true.
    pub(super) fn is_shown(&self, key: &ItemKey) -> bool {
        self.session
            .item_feedback(&self.record.content, key)
            .is_some()
    }

    /// The responses recorded to the item of `key`, each in the JSON binding
    /// of QTI values, as its candidate is given them: none where the item is
    /// not shown.
    pub(super) fn shown_responses(
        &self,
        key: &ItemKey,
    ) -> Result<BTreeMap<Identifier, Value>, ApiError> {
        let (item, session) = self.item(key)?;
        Ok(if self.is_shown(key) {
            recorded::responses(item.item(), &session)
        } else {
            BTreeMap::new()
        })
    }

    /// The revision of the item session at `index`, or `None` before the
    /// item is presented.
    pub(super) fn revision(&self, index: usize) -> Option<i32> {
        self.rows.get(&index).map(|row| row.revision)
    }

    /// The state each portable custom interaction of the item at `index`
    /// last reported, by the identifier of the response it is bound to.
    pub(super) fn interaction_states(&self, index: usize) -> Option<&BTreeMap<Identifier, String>> {
        self.rows
            .get(&index)
            .map(|row| row.interaction_states.by_response())
    }

    /// Records `states`, the states portable custom interactions of the
    /// item at `index` report, by the identifier of the response each is
    /// bound to, in the place of those they reported before; the next
    /// [`Self::update_item`] stores them.
    pub(super) fn report_states(
        &mut self,
        index: usize,
        states: BTreeMap<Identifier, String>,
    ) -> Result<(), ApiError> {
        let row = self.rows.get_mut(&index).ok_or_else(|| {
            ApiError::internal(
                "an item session reporting states has no row",
                [("index", json!(index))],
            )
        })?;
        row.interaction_states.extend(states);
        Ok(())
    }
}

/// The next moment at which a maximum time of `session`, a session of
/// `content`, elapses, a scheduled test part of it opens or closes, or the
/// one of `breaks` that runs reaches its limit.
fn next_deadline<P: Plan>(
    session: &TestSession<P>,
    content: &TestContent,
    breaks: &Breaks,
) -> Option<OffsetDateTime> {
    let expiry = session.next_expiry(content).and_then(moment);
    expiry.into_iter().chain(breaks.limit_reached_at()).min()
}

/// What an item session's row records beside the session.
#[derive(Debug, Clone)]
struct ItemRow {
    revision: i32,
    interaction_states: InteractionStates,
}

/// The plan index of the item of `key` among the items of `plan`.
fn index_in(plan: &BTreeMap<usize, PlannedItem>, key: &ItemKey) -> Option<usize> {
    plan.iter()
        .find(|(_, item)| item.key == *key)
        .map(|(index, _)| *index)
}
