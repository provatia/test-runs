//! Test sessions: a test session's inputs and state, the content it runs,
//! and the plan of the items it presents.

mod adaptive;
mod content;
mod error;
mod input;
mod instance;
mod item_subset;
mod key;
mod navigation;
mod phase;
mod plan;
mod processing;
mod question_numbers;
mod record;
mod results;
mod saving;
mod schedule;
mod scope;
mod setup;
mod shown;
mod timing;
mod unsettled;
mod walk;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::time::Duration;

use provatia_qti::pnp::AdditionalTime;
use provatia_qti::{
    AssessmentItem, Identifier, ItemControl, TestFeedbackAccess, VariableValue, enumeration,
};

pub use adaptive::{StageOutcomes, StageRequest};
pub(crate) use content::Place;
pub use content::{ItemVersionError, TestContent, TestContentError};
pub use error::TestInputError;
pub use input::ExternalScore;
pub use key::{ItemKey, ItemKeyError};
pub use navigation::ItemsNeeded;
pub use plan::{HeldKeys, Plan, WholePlan};
pub use record::{LostPart, Restored, SavedItem, SavedTestSession};
pub use schedule::PartWindow;
pub use setup::TestSetup;
pub use timing::{TimedUnit, TimedUnitKind};

use adaptive::AdaptiveSection;
use instance::ItemInstance;
use phase::Phase;
use question_numbers::Given;
use setup::SessionContext;

use crate::item_session::{Feedback, ItemContent, ItemSession, ItemState};
use crate::random::Random;
use crate::time::Timestamp;

enumeration! {
    /// The state of a test session.
    pub TestState {
        /// The candidate is taking the test.
        Interacting = "interacting",
        /// The session is suspended, and accepts no candidate input until it
        /// resumes; its time stands still.
        Suspended = "suspended",
        /// The session awaits a stage of an adaptive section, and accepts no
        /// candidate input until it arrives; its time stands still.
        AwaitingStage = "awaitingStage",
        /// The session awaits the opening of a scheduled test part, and
        /// accepts no candidate input until it opens; its time stands still.
        AwaitingOpening = "awaitingOpening",
        /// The test has ended.
        Closed = "closed",
    }
}

/// A move between items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Move {
    /// To the next item.
    Next,
    /// To the previous item.
    Previous,
    /// To the item of a key.
    To(ItemKey),
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Next => f.write_str("to the next item"),
            Move::Previous => f.write_str("to the previous item"),
            Move::To(key) => write!(f, "to item {key}"),
        }
    }
}

/// Where the candidate is in a test session: a test part, and an item with
/// its content.
#[derive(Debug, Clone, Copy)]
pub struct Position<'s> {
    /// The identifier of the test part.
    pub test_part: &'s Identifier,
    /// The key of the item, which the plan places at the position.
    pub key: &'s ItemKey,
    /// The content of the item its reference names.
    pub item: &'s ItemContent,
}

/// The moves available at the current position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each move is available or not, apart from the others"
)]
pub struct Moves {
    /// Whether there is a next item to move to.
    pub next: bool,
    /// Whether there is a previous item to move to.
    pub previous: bool,
    /// The items the candidate may move to directly, in the order of their
    /// numbers ([`TestSession::question_numbers`]).
    pub items: Vec<ItemKey>,
    /// Whether the candidate may end the current test part, which moves the
    /// session to the next, or ends the test after the last.
    pub end_test_part: bool,
    /// Whether the candidate may end the test.
    pub end_test: bool,
    /// Whether a move to the next item submits the current item, as it
    /// does in a test part navigated in linear mode with individual
    /// submission.
    pub next_submits: bool,
    /// Whether a move to the next item ends the current test part, in the
    /// cases in which `next_ends_test` tells that it ends the test.
    pub next_ends_test_part: bool,
    /// Whether a move to the next item, in a test part navigated in linear
    /// mode, leaves the last item of a stage of an adaptive section, after
    /// which its CAT engine may end the section, and so the test part.
    pub next_leaves_stage: bool,
    /// Whether a move to the next item ends the test once it is available:
    /// in a test part navigated in linear mode, where no item follows the
    /// current one, nor an adaptive section that may present another.
    /// Elsewhere a branch rule or the pre-conditions of the items ahead may
    /// end it all the same.
    pub next_ends_test: bool,
    /// Whether another test part follows the current one, to which its end
    /// leads where that part's pre-conditions hold, also while a minimum time
    /// holds that end back.
    pub test_part_follows: bool,
    /// Whether questions follow that the candidate has yet to reach: in a
    /// stage still to come, or in an item that asks for an answer, of a later
    /// test part or, in a test part navigated in linear mode, after the
    /// current one. A branch rule or a pre-condition may pass them over all
    /// the same, which only the move on from the current item decides.
    pub questions_follow: bool,
    /// Whether any of those questions is in the current test part.
    pub questions_follow_in_part: bool,
}

/// One session of one test: the test-level state and the plan of its items,
/// one item instance per item, with its session. The selection and ordering
/// rules of the test's sections decide the plan from the seed when the
/// session is created. An item's session is created from the seed its
/// instance records when it is first needed, and a session may be restored
/// with only the items an input needs, given its plan, or without it for an
/// input to those items alone ([`TestSession::restore_items`]), so that the
/// cost of such an input does not grow with the length of the test.
///
/// Like an item session, a test session holds no reference to its content:
/// every input, and every query of its items or moves, takes the
/// [`TestContent`] it was created or restored with. Every input rejects
/// content that lacks the reference of an item the input needs, or places it
/// elsewhere where its content fixes the plan, and content whose item is
/// not the session's ([`TestInputError::OtherContent`]). Every input takes
/// the time it happened at, a move included, so that the session reads no
/// clock.
///
/// In a test part navigated in linear mode, the candidate moves only to the
/// next item; in one navigated in nonlinear mode, to any item of the part.
/// The session of the item the candidate leaves is suspended, its time
/// standing still, and resumes when the candidate returns (QTI 3.0.1
/// information model, sections 2.2.1 and 2.8.2); in a nonlinear part, an
/// answer to a left item, as from another window, reaches it in a
/// candidate session of no duration. In a part that submits its items
/// simultaneously, no item is submitted: each passes between the
/// interacting and suspended states only, and the responses of all are
/// processed when the part ends.
#[derive(Debug, Clone, PartialEq)]
pub struct TestSession<P = WholePlan> {
    phase: Phase,
    test_part: Identifier,
    position: usize,
    /// What the session knows of its plan, the key of the item at each
    /// position, in the order presented.
    plan: P,
    /// Where a section begins that a selection with replacement may draw
    /// again and whose rules the session evaluates, by the position of its
    /// first item: how many sections hold it. An item of the same section
    /// before that position was in another draw of it. None once the test has
    /// ended.
    draws: BTreeMap<usize, usize>,
    /// The item instances held, by position: every item's, unless the
    /// session was restored with some.
    items: BTreeMap<usize, ItemInstance>,
    outcomes: BTreeMap<Identifier, VariableValue>,
    /// The state of the random source that the test's pre-conditions, branch
    /// rules, and template defaults draw from as the session runs.
    random: u64,
    /// The state from which each run of outcome processing draws, once one
    /// has drawn, so that every later run draws the same numbers.
    outcome_random: Option<u64>,
    /// The time up to which the durations count, while the session's clock
    /// runs.
    clock: Option<Timestamp>,
    /// The time spent in the test, up to the clock.
    test_duration: Duration,
    /// The time spent in each test part and section, up to the clock.
    durations: BTreeMap<Identifier, Duration>,
    /// The time that had been spent in the test when the first attempt at
    /// the current item began, from which the item's minimum time counts;
    /// zero where the item has none.
    item_begun: Duration,
    /// The sections whose maximum time has ended them.
    ended: BTreeSet<Identifier>,
    /// The additional testing time the session was created with.
    additional_time: Option<AdditionalTime>,
    /// The time added to each timed unit named, in place of
    /// `additional_time`.
    unit_additional_time: BTreeMap<Identifier, Duration>,
    /// The time granted to the test.
    test_granted: Duration,
    /// The time granted to each test part, section, and item reference.
    granted: BTreeMap<Identifier, Duration>,
    /// Whether outcome processing has run.
    processed: bool,
    /// Whether the last run of outcome processing stopped before its end.
    outcome_processing_stopped: bool,
    /// The outcomes whose value rests on a score still awaited, as the last
    /// run of outcome processing found them.
    unsettled: BTreeSet<Identifier>,
    parts_ended: BTreeSet<Identifier>,
    /// The adaptive sections of the session's plan, in document order.
    adaptive: Vec<AdaptiveSection>,
    /// The outcome values CAT engines returned with their stages, which
    /// outcome processing starts from.
    engine_outcomes: BTreeMap<Identifier, VariableValue>,
    /// The values external scorers gave the test's outcomes declared
    /// `external-scored`, NULL included, which outcome processing keeps.
    external_scores: BTreeMap<Identifier, VariableValue>,
    /// The context the session was created with, if any.
    context: Option<SessionContext>,
    /// When each scheduled test part opens and closes.
    schedule: BTreeMap<Identifier, PartWindow>,
    /// The time from the clock until the scheduled test part the candidate is
    /// in closes for the session; `None` where nothing closes it.
    closes_in: Option<Duration>,
    /// The position from which the session enters the scheduled test part
    /// whose opening it awaits, with the part.
    opening: Option<(usize, Identifier)>,
    /// The items given to the candidate, which their numbers follow.
    given: Given,
}

impl TestSession {
    /// Creates a session of `content`, in the initial state, the candidate
    /// at the first item a test part's pre-conditions, and in a part
    /// navigated in linear mode those of its sections and its reference,
    /// allow. A first draw from `seed` seeds the source the test's
    /// expressions draw from; the selection and ordering rules of the test's
    /// sections draw from it next, and then the seed of each item in the
    /// order presented. The template defaults of an item's reference are
    /// evaluated as the candidate comes to the item, or, in a part navigated
    /// in nonlinear mode, to the part, with the test's outcomes as they are
    /// then; one whose value is NULL or not one of its variable's
    /// cardinality and base type leaves the declared default. The item's
    /// session is created from its seed and template defaults, in the
    /// initial state, when first needed. A session created at `at` in which
    /// no item is left to present has ended, as [`TestSession::end_test`]
    /// ends it.
    #[must_use]
    pub fn new(content: &TestContent, at: Timestamp, seed: u64) -> Self {
        Self::create(content, at, TestSetup::new(seed), None)
    }

    /// Creates a session of `content` as [`TestSession::new`] does, with what
    /// `setup` supplies: the seed; the context, whose `QTI_CONTEXT` fields
    /// and context values the test's expressions and every item session
    /// read, an item taking the value of each context variable it declares
    /// (QTI 3.0.1 information model, section 5.34); and the additional
    /// testing time, which adjusts every maximum time limit: a multiplier
    /// multiplies each, a number of minutes is added to each, and with
    /// unlimited time none applies.
    ///
    /// ```
    /// # use std::collections::BTreeMap;
    /// # use std::time::Duration;
    /// # use provatia_qti::{AssessmentItem, AssessmentTest, Identifier};
    /// # use provatia_qti::pnp::{AdditionalTime, TimeMultiplier};
    /// # use provatia_qti_runtime::{Context, TestContent, TestSession, TestSetup, Timestamp};
    /// # let item = AssessmentItem::read(include_str!(concat!(
    /// #     env!("CARGO_MANIFEST_DIR"),
    /// #     "/doc/red-planet-item.xml"
    /// # )))?;
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored-planets-test.xml"));
    /// // The test allows an hour.
    /// let test = AssessmentTest::read(&text.replacen(
    ///     "<qti-test-part",
    ///     r#"<qti-time-limits max-time="3600"/><qti-test-part"#,
    ///     1,
    /// ))?;
    /// # let identifier = test.identifier.clone();
    /// # let items = BTreeMap::from([(Identifier::from_static("I1"), item.clone()), (Identifier::from_static("I2"), item)]);
    /// let content = TestContent::new(test, &BTreeMap::new(), items)?;
    /// let start = Timestamp::from_unix_milliseconds(0);
    /// let multiplier = TimeMultiplier::new(1.5).expect("1.5 is a multiplier");
    /// let session = TestSession::with_setup(&content, start, TestSetup {
    ///     context: Context {
    ///         candidate_identifier: Some("candidate-17".to_owned()),
    ///         ..Context::default()
    ///     },
    ///     additional_time: Some(AdditionalTime::Multiplier(multiplier)),
    ///     ..TestSetup::new(7)
    /// })?;
    /// assert_eq!(
    ///     session.remaining(&content, start).get(&identifier),
    ///     Some(&Some(Duration::from_secs(5_400))),
    ///     "an hour and a half"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Rejects a context value of a variable neither the test nor an item of
    /// it declares as a context variable, and one that does not have the
    /// cardinality and base type of each declaration of its variable.
    pub fn with_setup(
        content: &TestContent,
        at: Timestamp,
        mut setup: TestSetup,
    ) -> Result<Self, TestInputError> {
        let supplied = SessionContext::of(content, std::mem::take(&mut setup.context))?;
        Ok(Self::create(content, at, setup, supplied))
    }

    /// Creates a session of `content` at `at` with what `setup` supplies,
    /// whose context is `supplied`.
    fn create(
        content: &TestContent,
        at: Timestamp,
        setup: TestSetup,
        supplied: Option<SessionContext>,
    ) -> Self {
        let random = Random::new(setup.seed);
        // The first draw seeds the source the test's expressions draw from,
        // so that its state does not depend on the number of items.
        let expressions = random.next_u64();
        let test = content.test();
        let outcomes = provatia_qti::initial_values(&test.outcome_declarations);
        let assembled = content.assemble(&random);
        let instances = assembled.items.iter();
        let items = instances
            .map(|_| ItemInstance::created(&random))
            .enumerate()
            .collect();
        let mut session = Self {
            phase: Phase::Interacting,
            test_part: content.first_test_part().clone(),
            position: 0,
            plan: WholePlan::of(assembled.items),
            draws: assembled.draws,
            items,
            outcomes,
            random: expressions,
            outcome_random: None,
            clock: Some(at),
            test_duration: Duration::ZERO,
            durations: BTreeMap::new(),
            item_begun: Duration::ZERO,
            ended: BTreeSet::new(),
            additional_time: setup.additional_time,
            unit_additional_time: setup
                .unit_additional_time
                .into_iter()
                .map(|(unit, time)| (content.unit(&unit).cloned().unwrap_or(unit), time))
                .collect(),
            test_granted: Duration::ZERO,
            granted: BTreeMap::new(),
            processed: false,
            outcome_processing_stopped: false,
            unsettled: BTreeSet::new(),
            parts_ended: BTreeSet::new(),
            adaptive: assembled
                .adaptive
                .into_iter()
                .map(AdaptiveSection::of)
                .collect(),
            engine_outcomes: BTreeMap::new(),
            external_scores: BTreeMap::new(),
            context: supplied,
            schedule: setup.part_schedule,
            closes_in: None,
            opening: None,
            given: Given::default(),
        };
        let from = session.skip_closed_parts(content, at);
        session.advance(content, at, Some(from), true);
        session
    }

    /// The items of the session, in the order presented, each with the
    /// content of its item.
    pub fn presented_items<'s>(
        &'s self,
        content: &'s TestContent,
    ) -> impl Iterator<Item = (&'s ItemKey, &'s ItemContent)> {
        self.plan
            .keys()
            .filter_map(|key| Some((key, content.item(&key.reference)?)))
    }

    /// The item as presented to the candidate with the feedback
    /// [`TestSession::item_feedback`] gives, which presents a closed item whose
    /// feedback is withheld as it was at the start of an attempt; `None`
    /// where that feedback is `None`.
    #[must_use]
    pub fn presented(&self, content: &TestContent, key: &ItemKey) -> Option<AssessmentItem> {
        let feedback = self.item_feedback(content, key)?;
        let item = content.item(&key.reference)?;
        let session = self.item_session(content, key)?;
        Some(session.presented(item, feedback))
    }

    /// The value of a test-level outcome variable.
    #[must_use]
    pub fn outcome(&self, identifier: &Identifier) -> Option<&VariableValue> {
        self.outcomes.get(identifier)
    }

    /// The test-level outcome variables and their values.
    pub fn outcomes(&self) -> impl Iterator<Item = (&Identifier, &VariableValue)> {
        self.outcomes.iter()
    }

    /// The moves the candidate may make at `at`, as the inputs that make
    /// them check them: none while the test is suspended or awaits a test part
    /// or a stage, and none once it has ended; in a part navigated in linear
    /// mode, to the next item, and in one navigated
    /// in nonlinear mode, to the next and the previous item of the part and
    /// to any item of it; and ending the test part or the test. A move is
    /// left out that a minimum time, or an item that may not be skipped and
    /// has no response, holds back, and one that leads nowhere. A check the
    /// input makes on items not restored is left to the input.
    #[must_use]
    pub fn moves(&self, content: &TestContent, at: Timestamp) -> Moves {
        if self.phase != Phase::Interacting || self.opening.is_some() {
            return Moves::default();
        }
        let allowed = |checked: Result<(), TestInputError>| match checked {
            Ok(()) => true,
            Err(error) => matches!(error, TestInputError::NotRestored(_)),
        };
        let linear = content.linear(&self.test_part);
        let items = if linear {
            Vec::new()
        } else {
            self.given
                .positions()
                .filter(|position| self.in_current_part(content, *position))
                .filter_map(|position| self.key_at(position).cloned())
                .collect()
        };
        let next = self.position.saturating_add(1);
        let part_end = self.part_end(content);
        let ahead = if linear { next } else { part_end };
        let stage_follows = self.adaptive.iter().any(|adaptive| !adaptive.ended);
        let asks_for_answer = |position: usize| {
            self.place_at(content, position)
                .is_some_and(|place| place.item.asks_for_answer())
        };
        Moves {
            next: allowed(self.check_move(content, at, Move::Next).map(|_| ())),
            previous: !linear && allowed(self.check_move(content, at, Move::Previous).map(|_| ())),
            items,
            end_test_part: allowed(self.check_end_part(content, at)),
            end_test: allowed(self.check_end_test(content, at)),
            next_submits: linear && !content.simultaneous(&self.test_part),
            next_ends_test_part: linear
                && !self.in_current_part(content, next)
                && !self.part_awaits_items(),
            next_leaves_stage: linear
                && self
                    .waiting_at(next, &self.test_part)
                    .is_some_and(|adaptive| {
                        self.current_sections(content).contains(&adaptive.section)
                    }),
            next_ends_test: linear && next >= self.plan.len() && !stage_follows,
            test_part_follows: content
                .test()
                .test_parts
                .last()
                .is_some_and(|part| part.identifier != self.test_part),
            questions_follow: stage_follows || (ahead..self.plan.len()).any(asks_for_answer),
            questions_follow_in_part: self.part_awaits_items()
                || (ahead..part_end).any(asks_for_answer),
        }
    }

    /// The place, counted from 0, of the first item of the test part the
    /// session is in.
    #[must_use]
    pub fn part_start(&self, content: &TestContent) -> usize {
        let current = content.part_index(&self.test_part);
        self.first_position(content, 0..self.position, |part| part >= current)
    }

    /// The position after the last item of the current test part, which
    /// holds the candidate's position.
    fn part_end(&self, content: &TestContent) -> usize {
        let current = content.part_index(&self.test_part);
        self.first_position(content, self.position..self.plan.len(), |part| {
            part > current
        })
    }

    /// The first of `positions` whose test part, by its index in the test,
    /// `is_reached`, as those of all later ones are, or their end: the items
    /// of a test part are consecutive in the plan, and the test parts in
    /// document order, so a search by halves finds it.
    fn first_position(
        &self,
        content: &TestContent,
        positions: Range<usize>,
        is_reached: impl Fn(Option<usize>) -> bool,
    ) -> usize {
        let (mut low, mut high) = (positions.start, positions.end);
        while low < high {
            let middle = low + (high - low) / 2;
            let part = self
                .place_at(content, middle)
                .and_then(|place| content.part_index(&place.test_part));
            if is_reached(part) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low
    }
}

impl<P: Plan> TestSession<P> {
    /// The session's state: [`TestState::Suspended`] while it is suspended,
    /// and [`TestState::Closed`] once the test has ended, after which the
    /// session takes external scores and re-evaluations alone.
    #[must_use]
    pub fn state(&self) -> TestState {
        match self.phase {
            Phase::Interacting if self.opening.is_some() => TestState::AwaitingOpening,
            Phase::Interacting => TestState::Interacting,
            Phase::Suspended { .. } => TestState::Suspended,
            Phase::Awaiting { .. } => TestState::AwaitingStage,
            Phase::Closed => TestState::Closed,
        }
    }

    /// The identifier of the test part the session is in, whether or not it
    /// shows an item: the one it ended in, once the test has ended.
    #[must_use]
    pub fn test_part(&self) -> &Identifier {
        &self.test_part
    }

    /// Where the candidate is, or `None` while a scheduled test part has not
    /// opened or the next stage of an adaptive section is awaited, once the
    /// test has ended, and for content with no item at the position.
    #[must_use]
    pub fn position<'s>(&'s self, content: &'s TestContent) -> Option<Position<'s>> {
        if self.opening.is_some() {
            return None;
        }
        let key = self.key_at(self.position)?;
        let (_, place) = content.place(&key.reference)?;
        matches!(
            self.phase,
            Phase::Interacting | Phase::Suspended { awaiting: None }
        )
        .then_some(Position {
            test_part: &place.test_part,
            key,
            item: &place.item,
        })
    }

    /// The position, counted from 0, of the item of `key` in the order the
    /// session presents its items; `None` for an item it does not present,
    /// or whose key a session restored without its plan does not know.
    #[must_use]
    pub fn position_of(&self, key: &ItemKey) -> Option<usize> {
        self.plan.position_of(key)
    }

    /// The session of an item: the one the session holds, or, for an item
    /// whose session has not been needed, its initial session, derived from
    /// its seed. `None` for an item the session does not present, for an
    /// item that was not restored, and for content that lacks its reference
    /// or places it elsewhere than the session does.
    #[must_use]
    pub fn item_session(
        &self,
        content: &TestContent,
        key: &ItemKey,
    ) -> Option<Cow<'_, ItemSession>> {
        let position = self.position_of(key)?;
        let instance = self.items.get(&position)?;
        let place = self.place_at(content, position)?;
        Some(match &instance.session {
            Some(session) => Cow::Borrowed(session),
            None => Cow::Owned(self.derived_session(content, place, (position, instance))),
        })
    }

    /// The item session control in force for an item, or `None` for an item
    /// the session does not present.
    #[must_use]
    pub fn item_control(&self, content: &TestContent, key: &ItemKey) -> Option<ItemControl> {
        let position = self.position_of(key)?;
        self.place_at(content, position).map(|place| place.control)
    }

    /// The feedback the item of `key` is presented with, as its item
    /// session control allows: shown while an attempt is open, or after an
    /// attempt that allows another, and after the last only where
    /// `show-feedback` is true or the item is adaptive, withheld otherwise;
    /// and `None` once its last attempt has ended where `allow-review` is
    /// false (QTI 3.0.1 information model, sections 7.19.2 and 7.19.3:
    /// "the setting of show-feedback should be ignored for adaptive items
    /// when allow-review is 'true'"), and for an item the session does not
    /// present or did not restore.
    ///
    /// ```
    /// # use provatia_qti_runtime::{Feedback, TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// assert_eq!(session.item_feedback(&content, &i1), Some(Feedback::Shown));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn item_feedback(&self, content: &TestContent, key: &ItemKey) -> Option<Feedback> {
        let control = self.item_control(content, key)?;
        let item = content.item(&key.reference)?;
        let session = self.item_session(content, key)?;
        if session.state() != ItemState::Closed {
            Some(Feedback::Shown)
        } else if !control.allow_review {
            None
        } else if control.show_feedback || item.item().is_adaptive() {
            Some(Feedback::Shown)
        } else {
            Some(Feedback::Withheld)
        }
    }

    /// Whether the next submission of the item of `key`, or its last where the
    /// item is closed, can show the candidate something: the item is adaptive;
    /// the test, or the item's test part, declares feedback with access
    /// `during`; or the item holds feedback, which
    /// [`TestSession::item_feedback`] shows after that submission. False for
    /// an item the session does not present or did not restore.
    #[must_use]
    pub fn submission_shows(&self, content: &TestContent, key: &ItemKey) -> bool {
        let Some(session) = self.item_session(content, key) else {
            return false;
        };
        let place = self
            .position_of(key)
            .and_then(|position| self.place_at(content, position));
        let (Some(place), Some(item)) = (place, content.item(&key.reference)) else {
            return false;
        };
        let test = content.test();
        let of_part = test
            .test_parts
            .iter()
            .filter(|part| part.identifier == place.test_part)
            .flat_map(|part| &part.test_feedbacks);
        let closes = session.submissions_left(item).is_some_and(|left| left <= 1);
        let control = place.control;
        item.item().is_adaptive()
            || item.tells_outcomes() && (!closes || control.show_feedback && control.allow_review)
            || (test.test_feedbacks.iter().chain(of_part))
                .any(|feedback| feedback.access == TestFeedbackAccess::During)
    }

    fn key_at(&self, position: usize) -> Option<&ItemKey> {
        self.plan.key_at(position)
    }

    /// The place in `content` of the item at `position`: `None` for content
    /// that lacks its reference, or that fixes the plan and places it
    /// elsewhere.
    fn place_at<'c>(&self, content: &'c TestContent, position: usize) -> Option<&'c Place> {
        let key = self.key_at(position)?;
        let (fixed, place) = content.place(&key.reference)?;
        (!content.fixes_plan() || fixed == position).then_some(place)
    }

    /// Whether the item at `position` belongs to the current test part.
    fn in_current_part(&self, content: &TestContent, position: usize) -> bool {
        self.place_at(content, position)
            .is_some_and(|place| place.test_part == self.test_part)
    }

    /// The session of `instance`, the instance at `position` of the item
    /// `place` of `content` holds, which holds none, since the candidate was
    /// never at the item: its initial session, derived from its seed; or,
    /// once the test, its test part, or a section that holds it has ended,
    /// that session closed as the end of the unit closes it, processed with
    /// no response.
    fn derived_session(
        &self,
        content: &TestContent,
        place: &Place,
        (position, instance): (usize, &ItemInstance),
    ) -> ItemSession {
        let session = instance.initial_session(content, place, self.context.as_ref());
        if self.has_ended(content, place) {
            session.closed_unattempted(place.item.scoring(self.given.holds(position)))
        } else {
            session
        }
    }

    /// Whether the test, or the test part or a section that holds the item
    /// of `place`, has ended.
    fn has_ended(&self, content: &TestContent, place: &Place) -> bool {
        self.phase == Phase::Closed
            || self.parts_ended.contains(&place.test_part)
            || place.sections.iter().any(|section| {
                self.ended.contains(section) || self.has_closed_early(content, section)
            })
    }
}
