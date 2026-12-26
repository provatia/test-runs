//! Adaptive sections: a section whose items a CAT engine selects, stage by
//! stage, as the session runs (QTI 3.0.1 information model, section 5.3;
//! CAT 1.0). The session asks its caller for a stage when it enters the
//! section and whenever the items of the last stage are exhausted, and
//! waits, its time standing still, until the stage arrives (interpretation
//! INT-006). A stage names its items by the identifiers of the section's
//! item references (interpretation INT-043).

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{Identifier, VariableValue};

use super::record::AdaptiveRecord;
use super::{
    ItemInstance, ItemKey, ItemsNeeded, Phase, Place, Plan, TestContent, TestInputError,
    TestSession, plan,
};
use crate::processing::is_score;
use crate::random::Random;
use crate::time::Timestamp;

/// Where an adaptive section stands in the plan of a session, and how far
/// it has run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdaptiveSection {
    pub(crate) section: Identifier,
    pub(crate) test_part: Identifier,
    /// The position of the item that follows the section's items, where its
    /// next stage goes.
    pub(crate) position: usize,
    /// Whether the session has entered the section, its pre-conditions
    /// holding.
    pub(crate) entered: bool,
    /// Whether the section has ended: no further stage comes.
    pub(crate) ended: bool,
    /// How many of the section's items were reported to the CAT engine.
    pub(crate) reported: usize,
    /// When the session last asked for a stage of the section.
    pub(crate) requested: Option<Timestamp>,
    /// The test outcomes the section's CAT engine has set.
    pub(crate) outcomes: BTreeSet<Identifier>,
}

impl AdaptiveSection {
    /// The section as the saved form holds it.
    pub(super) fn record(&self) -> AdaptiveRecord {
        AdaptiveRecord {
            section: self.section.clone(),
            test_part: self.test_part.clone(),
            position: self.position,
            entered: self.entered,
            ended: self.ended,
            reported: self.reported,
            requested: self.requested,
            outcomes: self.outcomes.clone(),
        }
    }

    /// The section `record` holds.
    pub(super) fn restored(record: AdaptiveRecord) -> Self {
        Self {
            section: record.section,
            test_part: record.test_part,
            position: record.position,
            entered: record.entered,
            ended: record.ended,
            reported: record.reported,
            requested: record.requested,
            outcomes: record.outcomes,
        }
    }

    /// The section of `slot`, where the plan places it, neither entered nor
    /// ended.
    pub(crate) fn of(slot: plan::AdaptiveSlot) -> Self {
        Self {
            section: slot.section,
            test_part: slot.test_part,
            position: slot.position,
            entered: false,
            ended: false,
            reported: 0,
            requested: None,
            outcomes: BTreeSet::new(),
        }
    }
}

/// The outcome variables a CAT engine reports with a stage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageOutcomes {
    /// Those of its test result.
    pub test: BTreeMap<Identifier, VariableValue>,
    /// Those of its item results, by the identifier of the item's reference.
    pub items: BTreeMap<Identifier, BTreeMap<Identifier, VariableValue>>,
}

/// What a session awaiting a stage asks its caller for: a stage of the
/// adaptive section, reporting the items presented since the last request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageRequest {
    /// The identifier of the adaptive section.
    pub section: Identifier,
    /// The items whose results the request reports, in the order presented.
    pub reported: Vec<ItemKey>,
    /// When the session asked for the stage.
    pub requested: Timestamp,
}

impl TestSession {
    /// The stage of an adaptive section the session awaits, with the items
    /// whose results it reports to the CAT engine: in a test part navigated
    /// in linear mode, those the section presented since the last request,
    /// and in one navigated in nonlinear mode, every item it presented,
    /// since the candidate may have changed any (interpretation INT-059).
    /// `None` when the session awaits no stage, suspended or not, or when
    /// the section it awaited ended while it was suspended.
    #[must_use]
    pub fn stage_request(&self, content: &TestContent) -> Option<StageRequest> {
        let adaptive = self.awaited_section()?;
        let section = &adaptive.section;
        let reported = if content.linear(&adaptive.test_part) {
            adaptive.reported
        } else {
            0
        };
        Some(StageRequest {
            requested: adaptive.requested?,
            section: section.clone(),
            reported: self
                .items_of(content, section)
                .into_iter()
                .skip(reported)
                .collect(),
        })
    }

    /// Ends the adaptive section `section`, whose stage the session awaits,
    /// its caller reporting that no stage will come, as when its CAT engine
    /// cannot supply one: the items the section presented stay, and the
    /// session moves on past it, as when a stage of no items ends it.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, unless the session awaits
    /// a stage of `section`, and unless every item session was restored.
    pub fn no_stage(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.cut_short(content, at, section)
        })
    }

    /// Applies a stage of the adaptive section `section`, as its CAT engine
    /// selects it: the engine's `outcomes` are merged into those of the test
    /// and of its items, which every run of outcome and response processing
    /// keeps, outcome processing runs on them, and the session presents the
    /// items of the item references `items`, in that order, their
    /// pre-conditions and branch rules ignored. A stage of no items ends the
    /// section, and the session moves on past it.
    ///
    /// An outcome the test, or the item, does not declare joins its outcomes
    /// as if it did. One that names a variable of another kind, a built-in
    /// one, or an outcome not declared `externalMachine` is ignored, and so
    /// is one that another CAT engine has set (CAT 1.0 implementation guide,
    /// section 4.3.2), and one of an item that neither this stage nor
    /// an earlier one of the section names
    /// (interpretation INT-112). A declared one reported without a value, or
    /// with one outside its range
    /// ([`provatia_qti::OutcomeDeclaration::out_of_range`]), holds its initial
    /// value and awaits an external score, whatever the engine reported
    /// before (interpretation INT-155).
    ///
    /// ```
    /// # use std::collections::BTreeMap;
    /// # use provatia_qti::{Identifier, Single, VariableValue};
    /// # use provatia_qti_runtime::{StageOutcomes, TestSession, Timestamp};
    /// # let (content, start, section, q1, q2) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/adaptive_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// let theta = Identifier::from_static("THETA");
    /// let estimate = VariableValue::Single(Single::Float(0.4));
    /// let outcomes = StageOutcomes {
    ///     test: BTreeMap::from([(theta.clone(), estimate.clone())]),
    ///     ..StageOutcomes::default()
    /// };
    /// session.stage(&content, Timestamp::from_unix_milliseconds(1_000), &section, &[q2.clone()], outcomes)?;
    /// assert_eq!(session.position(&content).map(|position| &position.key.reference), Some(&q2));
    /// assert_eq!(session.outcome(&theta), Some(&estimate));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Rejects the stage once the test has ended, unless the session awaits
    /// a stage of `section`, for an item reference the section does not
    /// hold, or that the session presents already or the stage names twice,
    /// for an outcome value that does not fit its declaration, and unless
    /// every item session was restored; the session still awaits the stage.
    pub fn stage(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
        items: &[Identifier],
        outcomes: StageOutcomes,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.apply_stage(content, at, section, items, outcomes)
        })
    }

    /// Applies a stage of the adaptive section `section`, which the session
    /// awaits: the items of `items`, in that order, follow those the section
    /// presented; the engine's `outcomes` are merged into those of the test
    /// and its items; and outcome processing runs on them, if there are any,
    /// before a rule or a template default reads what it makes of them. With
    /// no items, the section ends and the session moves on past it, as the
    /// section's branch rules direct. A suspended session stays suspended: it
    /// presents the stage, or moves past the section, once it resumes.
    fn apply_stage(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
        items: &[Identifier],
        outcomes: StageOutcomes,
    ) -> Result<(), TestInputError> {
        let suspended = self.require_awaiting(section)?;
        self.require_all_restored(content)?;
        let presented: BTreeSet<&Identifier> = self.plan.keys().map(|key| &key.reference).collect();
        let mut staged = BTreeSet::new();
        let mut places = Vec::with_capacity(items.len());
        for item in items {
            let place = content.place(item).map(|(_, place)| place).filter(|place| {
                place.sections.last() == Some(section) && !presented.contains(item)
            });
            match place {
                Some(place) if staged.insert(item) => places.push(place),
                _ => return Err(TestInputError::OutsidePool(item.clone())),
            }
        }
        let of_section = self.items_of(content, section);
        let reported = of_section.len();
        let of_section = of_section.into_iter().map(|key| key.reference);
        let of_section = of_section.chain(items.iter().cloned()).collect();
        let of_items = Self::taken_by_items(content, &of_section, outcomes.items)?;
        let taken: Vec<(Identifier, VariableValue)> = outcomes
            .test
            .into_iter()
            .filter(|(identifier, _)| {
                content.set_by_engines(identifier)
                    && !self.set_by_another_engine(content, section, identifier)
            })
            .collect();
        for (identifier, value) in &taken {
            let fits = content
                .outcome_declaration(identifier)
                .is_none_or(|declaration| {
                    value.fits(declaration.cardinality, declaration.base_type)
                });
            if !fits {
                return Err(TestInputError::StageOutcome(identifier.clone()));
            }
        }
        let has_outcomes = !taken.is_empty() || !of_items.is_empty();
        self.merge_test_outcomes(content, section, taken);
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            adaptive.reported = reported;
        }
        if !places.is_empty() {
            self.insert_stage(&places);
        }
        self.merge_item_outcomes(content, section, of_items)?;
        if has_outcomes {
            self.process_outcomes(content);
        }
        if places.is_empty() {
            return self.end_adaptive(content, at, section, suspended);
        }
        if suspended {
            self.phase = Phase::Suspended { awaiting: None };
        } else {
            self.stop_waiting(at);
        }
        self.give_reached(content);
        // The session enters the first item of the stage, and, in a test part
        // navigated in nonlinear mode, which started before, each of them.
        let entered = if content.linear(&self.test_part) {
            1
        } else {
            places.len()
        };
        let entered = (self.position..).take(entered).collect();
        self.evaluate_template_defaults(content, entered, false);
        Ok(())
    }

    /// The outcomes of `reported`, by the reference of the item a CAT engine
    /// reports them for, that the items `presented` take from it, of each
    /// item that takes any.
    fn taken_by_items(
        content: &TestContent,
        presented: &BTreeSet<Identifier>,
        reported: BTreeMap<Identifier, BTreeMap<Identifier, VariableValue>>,
    ) -> Result<BTreeMap<Identifier, BTreeMap<Identifier, VariableValue>>, TestInputError> {
        let mut taken = BTreeMap::new();
        for (item, mut outcomes) in reported {
            let Some((_, place)) = content.place(&item).filter(|_| presented.contains(&item))
            else {
                continue;
            };
            outcomes.retain(|outcome, _| place.item.set_by_engines(outcome));
            if let Some(outcome) = outcomes
                .iter()
                .find(|(outcome, value)| !place.item.fits_declaration(outcome, value))
                .map(|(outcome, _)| outcome.clone())
            {
                return Err(TestInputError::StageItemOutcome { item, outcome });
            }
            if !outcomes.is_empty() {
                taken.insert(item, outcomes);
            }
        }
        Ok(taken)
    }

    /// Merges the outcomes `taken` into those that the CAT engine of the
    /// adaptive section `section` has set, from which one reported with no
    /// score of it goes.
    fn merge_test_outcomes(
        &mut self,
        content: &TestContent,
        section: &Identifier,
        taken: Vec<(Identifier, VariableValue)>,
    ) {
        for (identifier, value) in taken {
            let value = value.normalized();
            if !is_score(content.outcome_declaration(&identifier), &value) {
                self.engine_outcomes.remove(&identifier);
                continue;
            }
            if let Some(adaptive) = self.adaptive_section_mut(section) {
                adaptive.outcomes.insert(identifier.clone());
            }
            self.engine_outcomes.insert(identifier, value);
        }
    }

    /// Merges the outcomes `taken`, by item reference, into the sessions of
    /// the items of the adaptive section `section`.
    fn merge_item_outcomes(
        &mut self,
        content: &TestContent,
        section: &Identifier,
        mut taken: BTreeMap<Identifier, BTreeMap<Identifier, VariableValue>>,
    ) -> Result<(), TestInputError> {
        for key in self.items_of(content, section) {
            let outcomes = taken.remove(&key.reference);
            if let Some((outcomes, index)) = outcomes.zip(self.position_of(&key)) {
                self.apply_to_item(content, index, |session, item| {
                    session.merge_engine_outcomes(item, outcomes);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    /// Whether a CAT engine other than that of the adaptive section
    /// `section` has set the test outcome `identifier`.
    fn set_by_another_engine(
        &self,
        content: &TestContent,
        section: &Identifier,
        identifier: &Identifier,
    ) -> bool {
        let engine = content.engine(section);
        self.adaptive.iter().any(|adaptive| {
            adaptive.outcomes.contains(identifier) && content.engine(&adaptive.section) != engine
        })
    }

    /// Ends the adaptive section `section`, which the session awaits a
    /// stage of, its caller reporting that no stage will come: the items it
    /// presented stay, and the session moves on past it, once it resumes
    /// when it is suspended.
    fn cut_short(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
    ) -> Result<(), TestInputError> {
        let suspended = self.require_awaiting(section)?;
        self.require_all_restored(content)?;
        self.end_adaptive(content, at, section, suspended)
    }

    /// The items resuming the session needs restored: every item when the
    /// adaptive section it awaited ended while it was suspended, which
    /// resuming moves past, or when it awaited the opening of a test part,
    /// which resuming enters if the part opened meanwhile; and the current
    /// item otherwise.
    ///
    /// ```
    /// # use provatia_qti_runtime::{ItemsNeeded, TestSession, Timestamp};
    /// # let (content, start, section, q1, q2) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/adaptive_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.suspend(&content, Timestamp::from_unix_milliseconds(1_000))?;
    /// assert_eq!(session.items_needed_to_resume(), ItemsNeeded::Positions(vec![0]));
    /// session.no_stage(&content, Timestamp::from_unix_milliseconds(2_000), &section)?;
    /// assert_eq!(session.items_needed_to_resume(), ItemsNeeded::Every);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn items_needed_to_resume(&self) -> ItemsNeeded {
        let ended = match &self.phase {
            Phase::Suspended {
                awaiting: Some(section),
            } => self
                .adaptive_section(section)
                .is_some_and(|adaptive| adaptive.ended),
            _ => false,
        };
        if ended || self.opening.is_some() {
            ItemsNeeded::Every
        } else {
            ItemsNeeded::Positions(vec![self.position])
        }
    }

    /// Takes up, at `at`, the stage of the adaptive section `section` that
    /// the session, suspended while it awaited the stage, still awaits: it
    /// awaits the stage again, or moves past the section when the section
    /// ended meanwhile.
    pub(super) fn resume_awaiting(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: Identifier,
    ) -> Result<(), TestInputError> {
        if self
            .adaptive_section(&section)
            .is_some_and(|adaptive| adaptive.ended)
        {
            self.require_all_restored(content)?;
            self.phase = Phase::Awaiting {
                section: section.clone(),
            };
            return self.move_past(content, at, &section);
        }
        self.clock = self.closes_in.map(|_| at);
        self.phase = Phase::Awaiting { section };
        Ok(())
    }

    /// Rejects a stage of the adaptive section `section`, or the news that
    /// none will come, once the test has ended and unless the session awaits
    /// a stage of it that has not ended; returns whether the session is
    /// suspended.
    fn require_awaiting(&self, section: &Identifier) -> Result<bool, TestInputError> {
        let suspended = match &self.phase {
            Phase::Closed => return Err(TestInputError::Closed),
            Phase::Awaiting {
                section: awaited, ..
            } if awaited == section => false,
            Phase::Suspended {
                awaiting: Some(awaited),
                ..
            } if awaited == section => true,
            _ => return Err(TestInputError::NotAwaiting(section.clone())),
        };
        if self
            .adaptive_section(section)
            .is_some_and(|adaptive| adaptive.ended)
        {
            return Err(TestInputError::NotAwaiting(section.clone()));
        }
        Ok(suspended)
    }

    /// Ends the adaptive section `section`, and moves on past it unless the
    /// session is `suspended`, which then moves past it once it resumes.
    pub(super) fn end_adaptive(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
        suspended: bool,
    ) -> Result<(), TestInputError> {
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            adaptive.ended = true;
        }
        if suspended {
            return Ok(());
        }
        self.move_past(content, at, section)
    }

    /// Moves on, at `at`, past the adaptive section `section`, which has
    /// ended: the session's time runs again.
    fn move_past(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
    ) -> Result<(), TestInputError> {
        self.stop_waiting(at);
        if content.linear(&self.test_part) {
            self.move_from(content, at, self.position, vec![section.clone()]);
            return Ok(());
        }
        // In a nonlinear part the session asks for a stage of the adaptive
        // section directly after this one, or else the candidate goes to the
        // item that follows, or to the one before, whose session resumes if
        // the candidate left it; the section's branch rules are ignored
        // (interpretation INT-059).
        let following = self.position;
        let test_part = self.test_part.clone();
        if let Some(next) = self.adaptive_at(content, following, &test_part) {
            self.await_stage(at, following, &test_part, next);
            return Ok(());
        }
        let landing = Some(following)
            .filter(|position| self.in_current_part(content, *position))
            .or_else(|| {
                following
                    .checked_sub(1)
                    .filter(|position| self.in_current_part(content, *position))
            });
        match landing {
            Some(position) => {
                self.reach_item(content, at, position)?;
                self.position = position;
                self.give_reached(content);
            }
            None => self.end_part(content, at),
        }
        Ok(())
    }

    /// Stops waiting at `at` for the stage that the session awaits, if any:
    /// its time runs again, and the candidate takes the test.
    pub(super) fn stop_waiting(&mut self, at: Timestamp) {
        if matches!(self.phase, Phase::Awaiting { .. }) {
            self.clock = Some(at);
            self.phase = Phase::Interacting;
        }
    }

    /// The adaptive section, not ended, of the current test part that
    /// stands at `position`, entering it when its pre-conditions hold and
    /// ending it when they do not; `None` when there is none to await.
    pub(super) fn adaptive_at(
        &mut self,
        content: &TestContent,
        position: usize,
        test_part: &Identifier,
    ) -> Option<Identifier> {
        loop {
            let adaptive = self.waiting_at(position, test_part)?;
            let (section, entered) = (adaptive.section.clone(), adaptive.entered);
            // A section's pre-conditions are ignored in a nonlinear part.
            if entered || !content.linear(test_part) || self.holds(content, &section) {
                if let Some(adaptive) = self.adaptive_section_mut(&section) {
                    adaptive.entered = true;
                }
                return Some(section);
            }
            if let Some(adaptive) = self.adaptive_section_mut(&section) {
                adaptive.ended = true;
            }
        }
    }

    /// Waits at `position`, in the test part `test_part`, for a stage of the
    /// adaptive section `section`, which the session asks for at `at`: the
    /// time of the session stands still until the stage arrives. No item
    /// session is interacting: the candidate has left the last item.
    pub(super) fn await_stage(
        &mut self,
        at: Timestamp,
        position: usize,
        test_part: &Identifier,
        section: Identifier,
    ) {
        self.position = position;
        self.test_part = test_part.clone();
        if let Some(adaptive) = self.adaptive_section_mut(&section) {
            adaptive.requested = Some(at);
        }
        self.phase = Phase::Awaiting { section };
        // The close of a scheduled test part comes nearer all the same.
        if self.closes_in.is_none() {
            self.clock = None;
        }
    }

    /// Places the items of `places`, a stage, where the session awaits it, in
    /// that order, each drawing its seed from the session's random source;
    /// what follows them moves on, the adaptive sections there included.
    fn insert_stage(&mut self, places: &[&Place]) {
        let (position, count) = (self.position, places.len());
        let shifted: BTreeMap<usize, ItemInstance> = std::mem::take(&mut self.items)
            .into_iter()
            .map(|(at, instance)| {
                let at = if at >= position { at + count } else { at };
                (at, instance)
            })
            .collect();
        self.items = shifted;
        for adaptive in &mut self.adaptive {
            if adaptive.position >= position {
                adaptive.position = adaptive.position.saturating_add(count);
            }
        }
        let random = Random::new(self.random);
        for position in (position..).take(count) {
            self.items.insert(position, ItemInstance::created(&random));
        }
        self.random = random.state();
        let keys = places.iter().map(|place| place.key.clone());
        self.plan.insert(position, keys);
        self.given.make_room(position, count);
    }

    /// The items of the adaptive section `section` the session presents, in
    /// the order presented.
    pub(super) fn items_of(&self, content: &TestContent, section: &Identifier) -> Vec<ItemKey> {
        (0..self.plan.len())
            .filter(|position| {
                self.place_at(content, *position)
                    .is_some_and(|place| place.sections.contains(section))
            })
            .filter_map(|position| self.key_at(position).cloned())
            .collect()
    }

    /// Ends the adaptive sections that a branch rule jumps past on its way
    /// to `target`, at `position`.
    pub(super) fn pass_adaptive_before(&mut self, position: usize, target: &Identifier) {
        let passed = self
            .adaptive
            .iter()
            .position(|adaptive| adaptive.section == *target)
            .unwrap_or_else(|| {
                self.adaptive
                    .partition_point(|adaptive| adaptive.position <= position)
            });
        self.pass_adaptive(passed);
    }

    /// Ends the first `count` adaptive sections of the session's plan, which
    /// a branch rule jumps past.
    pub(super) fn pass_adaptive(&mut self, count: usize) {
        for adaptive in self.adaptive.iter_mut().take(count) {
            adaptive.ended = true;
        }
    }

    pub(super) fn adaptive_section_mut(
        &mut self,
        section: &Identifier,
    ) -> Option<&mut AdaptiveSection> {
        self.adaptive
            .iter_mut()
            .find(|adaptive| adaptive.section == *section)
    }
}

impl<P: Plan> TestSession<P> {
    /// The adaptive sections the session has entered and not left, whose
    /// CAT engine may still be asked for a stage: none has ended, by a stage
    /// of no items, the news that no stage will come, the end of its time,
    /// or the end of its test part or of the test.
    #[must_use]
    pub fn running_adaptive_sections(&self) -> Vec<Identifier> {
        if self.phase == Phase::Closed {
            return Vec::new();
        }
        self.adaptive
            .iter()
            .filter(|adaptive| {
                adaptive.entered && !adaptive.ended && adaptive.test_part == self.test_part
            })
            .map(|adaptive| adaptive.section.clone())
            .collect()
    }

    /// Whether the session awaits a stage it has asked a CAT engine for,
    /// suspended or not: whether it has a [`TestSession::stage_request`].
    ///
    /// ```
    /// # use provatia_qti_runtime::TestSession;
    /// # let (content, start, section, q1, q2) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/adaptive_planets.rs"));
    /// let session = TestSession::new(&content, start, 7);
    /// assert!(session.awaits_stage(), "the section is the test's first");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn awaits_stage(&self) -> bool {
        self.awaited_section().is_some()
    }

    /// The adaptive section whose stage the session awaits, which has not
    /// ended, once the session has asked for the stage.
    fn awaited_section(&self) -> Option<&AdaptiveSection> {
        let section = self.phase.awaiting()?;
        self.adaptive_section(section)
            .filter(|adaptive| !adaptive.ended && adaptive.requested.is_some())
    }

    /// The adaptive section of the test part `test_part` that has not ended
    /// and whose next stage goes to `position`.
    pub(super) fn waiting_at(
        &self,
        position: usize,
        test_part: &Identifier,
    ) -> Option<&AdaptiveSection> {
        self.adaptive.iter().find(|adaptive| {
            adaptive.position == position && adaptive.test_part == *test_part && !adaptive.ended
        })
    }

    /// Whether an adaptive section of the current test part may present
    /// another item.
    pub(super) fn part_awaits_items(&self) -> bool {
        self.adaptive
            .iter()
            .any(|adaptive| !adaptive.ended && adaptive.test_part == self.test_part)
    }

    /// The adaptive section `section` of the session's plan.
    pub(super) fn adaptive_section(&self, section: &Identifier) -> Option<&AdaptiveSection> {
        self.adaptive
            .iter()
            .find(|adaptive| adaptive.section == *section)
    }
}
