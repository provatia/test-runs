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
use crate::random::Random;
use crate::saved;
use crate::time::Timestamp;

/// Where an adaptive section stands in the plan of a session, and how far
/// it has run.
#[derive(Debug, Clone, PartialEq)]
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
    /// Whether the candidate has opened or answered an item of the section
    /// since the last report that its CAT engine answered.
    pub(crate) unreported: bool,
    /// The outcomes that the CAT engine, or the scorer who gave a score in its
    /// place, counted of each item that a re-evaluation has given others since,
    /// by the reference of the item.
    pub(crate) counted: BTreeMap<Identifier, BTreeMap<Identifier, VariableValue>>,
}

impl AdaptiveSection {
    /// Whether the section's CAT engine is owed a last report: the section
    /// has ended before the engine answered a report of all that the
    /// candidate did in it.
    fn owes_report(&self) -> bool {
        self.ended && self.unreported
    }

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
            unreported: self.unreported,
            counted: self
                .counted
                .iter()
                .map(|(item, outcomes)| (item.clone(), saved::to_saved(outcomes)))
                .collect(),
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
            unreported: record.unreported,
            counted: record
                .counted
                .into_iter()
                .map(|(item, outcomes)| (item, saved::from_saved(outcomes)))
                .collect(),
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
            unreported: false,
            counted: BTreeMap::new(),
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
/// adaptive section, reporting the items presented since the last request; or,
/// of a section it has left, the outcomes its engine answers to a last report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageRequest {
    /// The identifier of the adaptive section.
    pub section: Identifier,
    /// The items whose results the request reports, in the order presented.
    pub reported: Vec<ItemKey>,
    /// When the session last asked for a stage of the section.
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
        Some(StageRequest {
            requested: adaptive.requested?,
            section: adaptive.section.clone(),
            reported: self.unreported(content, adaptive),
        })
    }

    /// The last reports the session owes CAT engines, each of an adaptive
    /// section it left otherwise than as the engine ends it, as by a time
    /// limit, with the test, or since no stage came, where the candidate has
    /// opened or answered an item since the last report that was answered:
    /// the items to report as [`TestSession::stage_request`] gives them, but
    /// for those the candidate never began. Its engine's answer goes to
    /// [`TestSession::last_outcomes`].
    #[must_use]
    pub fn last_reports(&self, content: &TestContent) -> Vec<StageRequest> {
        self.adaptive
            .iter()
            .filter(|adaptive| adaptive.owes_report())
            .filter_map(|adaptive| {
                let mut reported = self.unreported(content, adaptive);
                reported.retain(|key| self.has_begun(key));
                Some(StageRequest {
                    requested: adaptive.requested?,
                    section: adaptive.section.clone(),
                    reported,
                })
            })
            .collect()
    }

    /// The items of `adaptive` whose results no answered report of its CAT
    /// engine holds, or holds as they stand: in a test part navigated in
    /// linear mode those presented since, in one navigated in nonlinear mode
    /// all.
    fn unreported(&self, content: &TestContent, adaptive: &AdaptiveSection) -> Vec<ItemKey> {
        let reported = if content.linear(&adaptive.test_part) {
            adaptive.reported
        } else {
            0
        };
        let items = self.items_of(content, &adaptive.section);
        items.into_iter().skip(reported).collect()
    }

    /// Whether the candidate has begun the item of `key`.
    fn has_begun(&self, key: &ItemKey) -> bool {
        self.position_of(key)
            .and_then(|position| self.items.get(&position)?.session.as_ref())
            .is_some_and(|session| session.num_attempts() > 0)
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
    /// section, whose items close in a test part navigated in nonlinear mode,
    /// and the session moves on past it.
    ///
    /// An outcome the test, or the item, does not declare joins its outcomes
    /// as if it did. One that names a variable of another kind, a built-in
    /// one, or an outcome not declared `externalMachine` is ignored, and so
    /// is one that another CAT engine has set (CAT 1.0 implementation guide,
    /// section 4.3.2), and one of an item that neither this stage nor
    /// an earlier one of the section names
    /// (interpretation INT-112). A declared one reported without a value, or
    /// with one outside its range
    /// ([`provatia_qti::OutcomeDeclaration::out_of_range`]), holds what the
    /// engine reported and awaits an external score (interpretation INT-155).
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

    /// Takes the `outcomes` that the CAT engine of the adaptive section
    /// `section` answers to the last report the session owes it
    /// ([`TestSession::last_reports`]), during the test or after it has ended,
    /// as [`TestSession::stage`] takes those of a stage, but for one of the
    /// test that the engine of a later section has set since, and for all of
    /// the test once a scorer has given one of them; and reruns outcome
    /// processing. Until then each outcome the engine had set keeps its value,
    /// and one declared `external-scored` awaits a score.
    ///
    /// # Errors
    ///
    /// Rejects the outcomes unless the session owes a report of `section`, for
    /// a value that does not fit its declaration, and unless every item
    /// session was restored; the report is still owed.
    pub fn last_outcomes(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
        outcomes: StageOutcomes,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            session.apply_last_outcomes(content, section, outcomes)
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
        let taken = self.taken_outcomes(content, (section, &of_section), outcomes)?;
        let has_outcomes = !taken.test.is_empty() || !taken.items.is_empty();
        self.forget_counted(content, section);
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            adaptive.reported = reported;
            adaptive.unreported = false;
        }
        if !places.is_empty() {
            self.insert_stage(&places);
        }
        self.merge_outcomes(content, section, taken)?;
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

    /// Applies `outcomes`, which the CAT engine of the adaptive section
    /// `section` answers to its last report.
    fn apply_last_outcomes(
        &mut self,
        content: &TestContent,
        section: &Identifier,
        mut outcomes: StageOutcomes,
    ) -> Result<(), TestInputError> {
        if !self.owes_report(section) {
            return Err(TestInputError::NotAwaiting(section.clone()));
        }
        self.require_all_restored(content)?;
        outcomes.test.retain(|outcome, _| {
            let later = self.adaptive.iter().rev();
            let mut later = later.take_while(|adaptive| adaptive.section != *section);
            !later.any(|adaptive| adaptive.outcomes.contains(outcome))
        });
        let presented = self.items_of(content, section).into_iter();
        let presented = presented.map(|key| key.reference).collect();
        let mut taken = self.taken_outcomes(content, (section, &presented), outcomes)?;
        let earlier = self
            .adaptive_section(section)
            .map(|adaptive| &adaptive.outcomes);
        let mut of_engine = earlier.into_iter().flatten().chain(taken.test.keys());
        if of_engine.any(|outcome| self.external_scores.contains_key(outcome)) {
            // What an engine reports of the test is one estimate, and a
            // scorer's stands in its place.
            taken.test.clear();
        } else {
            self.forget_counted(content, section);
        }
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            adaptive.unreported = false;
        }
        self.merge_outcomes(content, section, taken)?;
        self.process_outcomes(content);
        Ok(())
    }

    /// Forgets what the CAT engine of the adaptive section `section` counted
    /// before of the items that the report it answers holds.
    fn forget_counted(&mut self, content: &TestContent, section: &Identifier) {
        let reported = self
            .adaptive_section(section)
            .map(|adaptive| self.unreported(content, adaptive));
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            for key in reported.into_iter().flatten() {
                adaptive.counted.remove(&key.reference);
            }
        }
    }

    /// Records, where the item of `key` is one of an adaptive section, what
    /// its CAT engine counted of it, the outcomes it had `before` a
    /// re-evaluation, unless it has the same ones now.
    pub(super) fn record_counted(
        &mut self,
        content: &TestContent,
        key: &ItemKey,
        before: BTreeMap<Identifier, VariableValue>,
    ) {
        let section = content
            .place(&key.reference)
            .and_then(|(_, place)| place.sections.last().cloned());
        let now = self.outcomes_begun(key);
        let adaptive = section.and_then(|section| self.adaptive_section_mut(&section));
        let Some((now, adaptive)) = now.zip(adaptive) else {
            return;
        };
        let counted = adaptive.counted.entry(key.reference.clone());
        let counted = counted.or_insert(before);
        let is_same = counted
            .iter()
            .all(|(outcome, value)| now.get(outcome).is_none_or(|now| now == value));
        if is_same {
            adaptive.counted.remove(&key.reference);
        }
    }

    /// The outcomes that the item of `key` has by its response processing, of
    /// one that the candidate has begun.
    pub(super) fn outcomes_begun(
        &self,
        key: &ItemKey,
    ) -> Option<BTreeMap<Identifier, VariableValue>> {
        let session = self.items.get(&self.position_of(key)?)?.session.as_ref()?;
        (session.num_attempts() > 0).then(|| session.processed_outcomes().clone())
    }

    /// The test's outcomes that rest on what an item scored before: those that
    /// the CAT engine of an adaptive section set, or a scorer in its place,
    /// where a re-evaluation has since given an item of the section that the
    /// candidate began other outcomes than were counted then; in the order
    /// declared, and none that awaits a score. Each stays until the engine
    /// answers another report of the item, or a scorer gives a score for one of
    /// those the engine set, the same value included.
    #[must_use]
    pub fn outdated_outcomes<'c>(&self, content: &'c TestContent) -> Vec<&'c Identifier> {
        let awaiting = self.awaiting_external_test_scores(content);
        let declared = content.test().outcome_declarations.iter();
        declared
            .map(|declaration| &declaration.identifier)
            .filter(|outcome| {
                let mut adaptive = self.adaptive.iter();
                !awaiting.contains(outcome)
                    && adaptive.any(|adaptive| {
                        !adaptive.counted.is_empty() && adaptive.outcomes.contains(outcome)
                    })
            })
            .collect()
    }

    /// What the session takes of `outcomes`, which the CAT engine of the
    /// adaptive section `section`, whose items are `presented`, reports: of
    /// the test, and of each item that takes any.
    fn taken_outcomes(
        &self,
        content: &TestContent,
        (section, presented): (&Identifier, &BTreeSet<Identifier>),
        outcomes: StageOutcomes,
    ) -> Result<StageOutcomes, TestInputError> {
        let items = Self::taken_by_items(content, presented, outcomes.items)?;
        let mut test = outcomes.test;
        test.retain(|outcome, _| {
            content.set_by_engines(outcome)
                && !self.set_by_another_engine(content, section, outcome)
        });
        let misfit = test.iter().find(|(outcome, value)| {
            content
                .outcome_declaration(outcome)
                .is_some_and(|declaration| {
                    !value.fits(declaration.cardinality, declaration.base_type)
                })
        });
        match misfit {
            Some((outcome, _)) => Err(TestInputError::StageOutcome(outcome.clone())),
            None => Ok(StageOutcomes { test, items }),
        }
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

    /// Merges the outcomes `taken`, which the CAT engine of the adaptive
    /// section `section` reports, into those that engines have set, of the
    /// test and of the section's items.
    fn merge_outcomes(
        &mut self,
        content: &TestContent,
        section: &Identifier,
        taken: StageOutcomes,
    ) -> Result<(), TestInputError> {
        if let Some(adaptive) = self.adaptive_section_mut(section) {
            adaptive.outcomes.extend(taken.test.keys().cloned());
        }
        let of_test = taken.test.into_iter();
        self.engine_outcomes
            .extend(of_test.map(|(identifier, value)| (identifier, value.normalized())));
        let mut of_items = taken.items;
        for key in self.items_of(content, section) {
            let outcomes = of_items.remove(&key.reference);
            if let Some((outcomes, index)) = outcomes.zip(self.position_of(&key)) {
                self.apply_to_item(content, index, |item, _| {
                    item.merge_engine_outcomes(outcomes);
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

    /// Ends the adaptive sections that `left` accepts, which the session
    /// leaves or does not enter: no further stage of them comes.
    pub(super) fn leave_adaptive(&mut self, left: impl Fn(&AdaptiveSection) -> bool) {
        for adaptive in self.adaptive.iter_mut().filter(|adaptive| left(adaptive)) {
            adaptive.ended = true;
        }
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
            Phase::Awaiting { section: awaited } if awaited == section => false,
            Phase::Suspended {
                awaiting: Some(awaited),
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

    /// Ends the adaptive section `section`, whose engine ends it or gives no
    /// stage, and moves on past it unless the session is `suspended`, which
    /// then moves past it once it resumes. In a test part navigated in
    /// nonlinear mode the items it presented close, since the candidate may
    /// come back to them and its engine takes no other answer to them
    /// (interpretation INT-059).
    pub(super) fn end_adaptive(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
        suspended: bool,
    ) -> Result<(), TestInputError> {
        self.leave_adaptive(|adaptive| adaptive.section == *section);
        let closes =
            !content.linear(&self.test_part) && !self.items_of(content, section).is_empty();
        if closes {
            self.close_items(content, at, |_, place| place.sections.contains(section));
        }
        if closes || self.owes_report(section) {
            // Outcome processing reads the items as they closed, and which
            // outcomes await the engine's answer to its last report.
            self.process_outcomes(content);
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
        let shifted = |at: usize| if at >= position { at + count } else { at };
        self.items = std::mem::take(&mut self.items)
            .into_iter()
            .map(|(at, instance)| (shifted(at), instance))
            .collect();
        self.draws = std::mem::take(&mut self.draws)
            .into_iter()
            .map(|(at, within)| (shifted(at), within))
            .collect();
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

    /// Drops what CAT engines reported of the test beside `outcome`, for which
    /// a scorer gives a score: it tells of the engine's estimate, and not of
    /// the scorer's, which counts the items as they are.
    pub(super) fn drop_reported_with(&mut self, outcome: &Identifier) {
        for adaptive in &mut self.adaptive {
            if adaptive.outcomes.contains(outcome) {
                adaptive.counted.clear();
                self.engine_outcomes
                    .retain(|reported, _| !adaptive.outcomes.contains(reported));
            }
        }
    }
}

impl<P: Plan> TestSession<P> {
    /// The adaptive sections whose CAT engine the session has asked for
    /// stages, and which it asks and tells nothing more: each has ended, and
    /// its engine is owed no last report ([`TestSession::last_reports`]).
    #[must_use]
    pub fn finished_adaptive_sections(&self) -> Vec<Identifier> {
        self.adaptive
            .iter()
            .filter(|adaptive| adaptive.entered && adaptive.ended && !adaptive.unreported)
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

    /// Whether the CAT engine of the adaptive section `section` is owed a
    /// last report.
    fn owes_report(&self, section: &Identifier) -> bool {
        self.adaptive_section(section)
            .is_some_and(AdaptiveSection::owes_report)
    }

    /// Notes that the candidate has opened or answered the item at `position`,
    /// of which the CAT engine of its adaptive section, if one holds it, has
    /// no report as it now stands.
    pub(super) fn note_unreported(&mut self, content: &TestContent, position: usize) {
        let place = self.place_at(content, position);
        let section = place.and_then(|place| place.sections.last());
        if let Some(adaptive) = section.and_then(|section| self.adaptive_section_mut(section)) {
            adaptive.unreported = true;
        }
    }

    /// Whether the adaptive section `section` has closed its items otherwise
    /// than as its maximum time elapsed, which then never does: in a test part
    /// navigated in nonlinear mode, as its CAT engine ended it, or since no
    /// stage came.
    pub(super) fn has_closed_early(&self, content: &TestContent, section: &Identifier) -> bool {
        !self.ended.contains(section)
            && self
                .adaptive_section(section)
                .is_some_and(|adaptive| adaptive.ended && !content.linear(&adaptive.test_part))
    }

    /// Whether the CAT engine that set the test's outcome `outcome` last is owed
    /// a last report, whose answer may change the outcome.
    pub(super) fn awaits_last_outcome(&self, outcome: &Identifier) -> bool {
        self.adaptive
            .iter()
            .rfind(|adaptive| adaptive.outcomes.contains(outcome))
            .is_some_and(AdaptiveSection::owes_report)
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

    pub(super) fn adaptive_section_mut(
        &mut self,
        section: &Identifier,
    ) -> Option<&mut AdaptiveSection> {
        self.adaptive
            .iter_mut()
            .find(|adaptive| adaptive.section == *section)
    }
}
