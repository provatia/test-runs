//! Saving a test session in its serialised form, and restoring it, each
//! part checked against the content it is restored with.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::time::Duration;

use provatia_qti::pnp::AdditionalTime;
use provatia_qti::{BaseType, Cardinality, Identifier, VariableValue};
use serde_json::Value as Json;

use super::adaptive::AdaptiveSection;
use super::instance::ItemInstance;
use super::record::{ContextRecord, InstanceRecord, SavedAdditionalTime, TestRecord};
use super::setup::SessionContext;
use super::{
    HeldKeys, ItemKey, LostPart, Phase, Place, Plan, Restored, SavedItem, SavedTestSession,
    TestContent, TestSession, TestState, WholePlan,
};
use crate::item_session::{ItemContent, ItemSession};
use crate::saved::{self, RestoreError};
use crate::time::Timestamp;

impl TestSession {
    /// Restores a session of `content` from its serialised form, with the
    /// items `restored` names. Each item's session is the part `saved` holds
    /// for it, or its initial session when `saved` holds none. Restored with
    /// every item, the session's plan is the keys of its items; restored
    /// with some, it is the plan [`Restored::Held`] gives, of which `saved`
    /// holds the items at some positions. An input that needs an item not
    /// restored is rejected. Of a session that has ended, the order of the
    /// test parts and the position, which no input to it reads, are not
    /// checked.
    ///
    /// ```
    /// # use provatia_qti_runtime::{ItemKey, Restored, TestInputError, TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// let mut saved = session.save();
    /// assert_eq!(TestSession::restore(&content, &saved, Restored::All)?, session);
    /// // Restored with the first item only, of the plan of both.
    /// saved.items.remove(&1);
    /// let plan = [i1.clone(), i2.clone()];
    /// let mut held = TestSession::restore(&content, &saved, Restored::Held(&plan))?;
    /// held.respond(&content, Timestamp::from_unix_milliseconds(5_000), &i1, mars)?;
    /// let rejected = held.end_test(&content, Timestamp::from_unix_milliseconds(6_000));
    /// assert_eq!(rejected, Err(TestInputError::NotRestored(i2).into()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns why `saved` is not a session in a form this build reads, why
    /// its parts or its plan do not belong together, or why it is not a
    /// session of `content`.
    pub fn restore(
        content: &TestContent,
        saved: &SavedTestSession,
        restored: Restored<'_>,
    ) -> Result<Self, RestoreError> {
        let parts = SavedParts::read(content, saved)?;
        let plan_length = parts.test.plan_length;
        let keys = match restored {
            Restored::All => every_key(content, parts.keys())?,
            Restored::Held(plan) if plan.len() != plan_length => {
                return Err(RestoreError::PlanLength {
                    saved: plan_length,
                    restored: plan.len(),
                });
            }
            Restored::Held(plan) => plan.to_vec(),
        };
        let positions = check_plan(content, &parts.test.phase, keys.iter().enumerate())?;
        if let Some(missing) = content
            .places()
            .get(keys.len())
            .filter(|_| content.fixes_plan())
        {
            return Err(RestoreError::MissingReference(
                missing.key.reference.clone(),
            ));
        }
        if keys.len() < plan_length {
            return Err(RestoreError::PlanGap(keys.len()));
        }
        for (position, key) in parts.keys() {
            if keys.get(position).is_some_and(|planned| planned != key) {
                return Err(RestoreError::ReferenceMismatch(key.reference.clone()));
            }
        }
        Self::restore_parts(content, parts, WholePlan::new(keys, positions))
    }

    /// Restores an open session of `content` as [`TestSession::terminate`]
    /// would have left it at its last input, for a session that
    /// [`TestSession::restore`] rejects: its item sessions close with the
    /// responses they hold, and outcome processing runs. Of the candidate's
    /// walk through the test, nothing is read but the time spent and the
    /// numbers of the questions given, so that one out of order ends too.
    ///
    /// Each part that does not restore is returned beside the session, which
    /// has in the place of an item's session one that closed after an attempt
    /// without responses, which are lost ([`ItemSession::responses_lost`]),
    /// and whose response processing stopped if it scores any or an external
    /// score is awaited ([`ItemSession::stopped_processing`]), and in the
    /// place of the test-level part one that gave the candidate every item,
    /// whose outcome processing stopped
    /// ([`TestSession::outcome_processing_stopped`]) until the outcomes are
    /// processed again.
    ///
    /// # Errors
    ///
    /// Returns why the instance of an item is not in a form this build reads,
    /// or why the plan of `saved` is not one of `content`.
    pub fn restore_ended(
        content: &TestContent,
        saved: &SavedTestSession,
    ) -> Result<(Self, Vec<LostPart>), RestoreError> {
        let mut saved = saved.clone();
        let mut lost = Vec::new();
        for (&position, item) in &mut saved.items {
            let place = content.place(&item.reference).map(|(_, place)| place);
            let restored = place
                .zip(item.session.as_ref())
                .map(|(place, session)| ItemSession::restore(&place.item, session));
            if let Some(Err(error)) = restored {
                item.session = None;
                lost.push(LostPart {
                    item: Some(position),
                    error,
                });
            }
        }
        let read = saved::from_versioned(&saved.test)
            .and_then(|test| Self::ended(content, test, &mut saved, &lost));
        let session = match read {
            Ok(session) => session,
            Err(error) => {
                let unknown = TestRecord::unknown(content, saved.items.len())?;
                let mut session = Self::ended(content, unknown, &mut saved, &lost)?;
                session.stop_outcome_processing(content);
                lost.push(LostPart { item: None, error });
                session
            }
        };
        Ok((session, lost))
    }

    /// The session of the test-level part `test` with the items of `saved`,
    /// ended at its last input, the items that `lost` names without their
    /// responses.
    fn ended(
        content: &TestContent,
        test: TestRecord,
        saved: &mut SavedTestSession,
        lost: &[LostPart],
    ) -> Result<Self, RestoreError> {
        let clock = test.clock;
        saved.test = saved::to_versioned(&TestRecord {
            phase: Phase::Closed,
            draws: BTreeMap::new(),
            given: test.given.before(test.plan_length),
            ..test
        });
        let mut session = Self::restore(content, saved, Restored::All)?;
        for position in lost.iter().filter_map(|part| part.item) {
            session.lose_responses(content, position);
        }
        let held = session.items.values();
        let begun = held.filter_map(|item| item.session.as_ref()?.interacting_since());
        // While the test's clock stands still, so does each item's, and any
        // moment ends them alike.
        let last_input = clock
            .or_else(|| begun.max())
            .unwrap_or(Timestamp::from_unix_milliseconds(0));
        session.finish(content, last_input);
        Ok(session)
    }

    /// Gives the item at `position` a session that closed without responses.
    fn lose_responses(&mut self, content: &TestContent, position: usize) {
        let place = self.place_at(content, position);
        if let Some((place, instance)) = place.zip(self.items.get(&position)) {
            let initial = instance.initial_session(content, place, self.context.as_ref());
            if let Some(instance) = self.items.get_mut(&position) {
                instance.session = Some(initial.closed_without_responses(&place.item));
            }
        }
    }
}

impl TestSession<HeldKeys> {
    /// Restores a session of `content` from its serialised form with the items
    /// `saved` holds and without its plan: the session takes the key of each
    /// item from the item's own parts, so that nothing a caller reads for it
    /// grows with the length of the test. It offers the inputs to the items it
    /// holds, and none of those or of the queries that walk the plan; an input
    /// at a time by which a maximum time has elapsed is rejected
    /// ([`PlanNotRestored`](super::TestInputError::PlanNotRestored)), since
    /// ending a timed unit needs every item.
    ///
    /// ```
    /// # use provatia_qti_runtime::{TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// let mut saved = session.save();
    /// // Restored with the first item only, and nothing of the second.
    /// saved.items.remove(&1);
    /// let mut held = TestSession::restore_items(&content, &saved)?;
    /// let at = Timestamp::from_unix_milliseconds(5_000);
    /// held.respond(&content, at, &i1, mars.clone())?;
    /// session.respond(&content, at, &i1, mars)?;
    /// assert_eq!(held.save_item_session(0), session.save_item_session(0));
    /// assert_eq!(held.save_test(), session.save_test());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// Such a session has no move to offer:
    ///
    /// ```compile_fail
    /// # use provatia_qti_runtime::{Move, TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut held = TestSession::restore_items(&content, &TestSession::new(&content, start, 7).save())?;
    /// held.navigate(&content, Timestamp::from_unix_milliseconds(1_000), Move::Next)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns why `saved` is not a session in a form this build reads, why
    /// the keys of its items do not belong to one plan, or why it is not a
    /// session of `content`.
    pub fn restore_items(
        content: &TestContent,
        saved: &SavedTestSession,
    ) -> Result<Self, RestoreError> {
        let parts = SavedParts::read(content, saved)?;
        let positions = check_plan(content, &parts.test.phase, parts.keys())?;
        let keys = parts
            .keys()
            .map(|(position, key)| (position, key.clone()))
            .collect();
        let length = parts.test.plan_length;
        Self::restore_parts(content, parts, HeldKeys::new(keys, positions, length))
    }
}

impl<P: Plan> TestSession<P> {
    /// The session in its serialised form: the test-level part, and the
    /// parts of each item the session holds.
    #[must_use]
    pub fn save(&self) -> SavedTestSession {
        SavedTestSession {
            test: self.save_test(),
            items: self
                .items
                .iter()
                .filter_map(|(position, instance)| {
                    let key = self.plan.key_at(*position)?;
                    let item = SavedItem {
                        reference: key.reference.clone(),
                        instance: instance.save(key),
                        session: instance.session.as_ref().map(ItemSession::save),
                    };
                    Some((*position, item))
                })
                .collect(),
        }
    }

    /// The instance part of the serialised form of the item at `position`,
    /// if the session holds it. It is fixed when the session is created, or
    /// when the stage of an adaptive section brings the item: no input
    /// changes it.
    ///
    /// ```
    /// # use provatia_qti_runtime::{TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// let instance = session.save_instance(0);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// session.respond(&content, Timestamp::from_unix_milliseconds(5_000), &i1, mars)?;
    /// assert_eq!(session.save_instance(0), instance);
    /// assert!(session.save_instance(2).is_none(), "the test has two items");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn save_instance(&self, position: usize) -> Option<Json> {
        Some(self.items.get(&position)?.save(self.plan.key_at(position)?))
    }

    /// The test-level part of the serialised form, whose size does not grow
    /// with the number of items.
    #[must_use]
    pub fn save_test(&self) -> Json {
        saved::to_versioned(&TestRecord {
            phase: self.phase.clone(),
            test_part: self.test_part.clone(),
            position: self.position,
            plan_length: self.plan.length(),
            draws: self.draws.clone(),
            outcomes: saved::to_saved(&self.outcomes),
            random: self.random,
            outcome_random: self.outcome_random,
            clock: self.clock,
            test_duration_milliseconds: saved::milliseconds(self.test_duration),
            duration_milliseconds: self
                .durations
                .iter()
                .map(|(group, spent)| (group.clone(), saved::milliseconds(*spent)))
                .collect(),
            item_begun_milliseconds: NonZeroU64::new(saved::milliseconds(self.item_begun)),
            ended: self.ended.clone(),
            additional_time: self.additional_time.map(SavedAdditionalTime::from),
            unit_additional_milliseconds: self
                .unit_additional_time
                .iter()
                .map(|(unit, added)| (unit.clone(), saved::milliseconds(*added)))
                .collect(),
            test_granted_milliseconds: saved::milliseconds(self.test_granted),
            granted_milliseconds: self
                .granted
                .iter()
                .map(|(holder, granted)| (holder.clone(), saved::milliseconds(*granted)))
                .collect(),
            processed: self.processed,
            outcome_processing_stopped: self.outcome_processing_stopped,
            unsettled: self.unsettled.clone(),
            parts_ended: self.parts_ended.clone(),
            adaptive: self.adaptive.iter().map(AdaptiveSection::record).collect(),
            engine_outcomes: saved::to_saved(&self.engine_outcomes),
            external_scores: saved::to_saved(&self.external_scores),
            context: self.context.as_ref().map(|context| ContextRecord {
                qti_context: (&context.qti_context).into(),
                values: saved::to_saved(&context.values),
            }),
            part_schedule: self.schedule.clone(),
            closes_in_milliseconds: self.closes_in.map(saved::milliseconds),
            opening: self.opening.clone(),
            given: self.given.clone(),
        })
    }

    /// The session part of the serialised form of the item at `position`,
    /// if the session holds the item and its session has been needed.
    #[must_use]
    pub fn save_item_session(&self, position: usize) -> Option<Json> {
        self.items
            .get(&position)?
            .session
            .as_ref()
            .map(ItemSession::save)
    }

    /// The positions, in order, of the items held whose session
    /// [`TestSession::save_item_session`] gives: those an input changed, and
    /// those whose template defaults were evaluated once the test session
    /// was created. The session of any other follows from its instance.
    ///
    /// ```
    /// # use provatia_qti_runtime::{TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let mut session = TestSession::new(&content, start, 7);
    /// session.begin(&content, Timestamp::from_unix_milliseconds(0))?;
    /// session.end_test(&content, Timestamp::from_unix_milliseconds(9_000))?;
    /// assert_eq!(session.sessions_held().collect::<Vec<_>>(), [0]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn sessions_held(&self) -> impl Iterator<Item = usize> {
        self.items
            .iter()
            .filter(|(_, instance)| instance.session.is_some())
            .map(|(position, _)| *position)
    }

    /// The session `parts` of a saved session hold, of `content`, with the
    /// plan `plan`, which knows the key of each item `parts` holds: each
    /// item's session restored, and the session checked against the
    /// content.
    fn restore_parts(
        content: &TestContent,
        parts: SavedParts<'_>,
        plan: P,
    ) -> Result<Self, RestoreError> {
        let mut items = BTreeMap::new();
        for (position, instance) in parts.items {
            let SavedInstance {
                key,
                record,
                place,
                saved,
            } = instance;
            let session = saved
                .session
                .as_ref()
                .map(|session| ItemSession::restore(&place.item, session))
                .transpose()?;
            let reevaluated = session.as_ref().is_some_and(ItemSession::reevaluated);
            if reevaluated && !content.carries_version(&key.reference) {
                return Err(RestoreError::ItemVersion(key.reference));
            }
            let template_defaults = saved::from_saved(record.template_defaults);
            check_template_defaults(&place.item, &template_defaults)?;
            let instance = ItemInstance {
                seed: record.seed,
                template_defaults,
                session,
            };
            items.insert(position, instance);
        }
        let session = Self::from_record(parts.test, plan, items);
        session.check_versions(content)?;
        session.check_timed_units(content)?;
        session.check_adaptive(content)?;
        if let Some(context) = &session.context {
            context.check(content)?;
        }
        if session.phase != Phase::Closed {
            session.check_position(content)?;
        }
        session.check_given()?;
        let declared: BTreeMap<&Identifier, (Cardinality, Option<BaseType>)> = content
            .test()
            .outcome_declarations
            .iter()
            .map(|declaration| {
                (
                    &declaration.identifier,
                    (declaration.cardinality, declaration.base_type),
                )
            })
            .collect();
        // The outcomes of CAT engines need no declaration.
        let undeclared = |identifier: &Identifier| {
            session.engine_outcomes.contains_key(identifier) && content.set_by_engines(identifier)
        };
        let declared_alone = |values: &BTreeMap<Identifier, VariableValue>| {
            let mut values = values.clone();
            values.retain(|identifier, _| {
                declared.contains_key(identifier) || !undeclared(identifier)
            });
            values
        };
        saved::check_variables(
            &declared_alone(&session.outcomes),
            declared
                .iter()
                .map(|(identifier, (cardinality, base_type))| {
                    (*identifier, *cardinality, *base_type)
                }),
        )?;
        saved::check_declared(&declared_alone(&session.engine_outcomes), &declared)?;
        saved::check_declared(&session.external_scores, &declared)?;
        Ok(session)
    }

    /// The session `test`, the test-level part of a saved session, holds,
    /// with the plan `plan` and the item instances `items`.
    fn from_record(test: TestRecord, plan: P, items: BTreeMap<usize, ItemInstance>) -> Self {
        Self {
            phase: test.phase,
            test_part: test.test_part,
            position: test.position,
            plan,
            draws: test.draws,
            items,
            outcomes: saved::from_saved(test.outcomes),
            random: test.random,
            outcome_random: test.outcome_random,
            clock: test.clock,
            test_duration: Duration::from_millis(test.test_duration_milliseconds),
            durations: test
                .duration_milliseconds
                .into_iter()
                .map(|(group, spent)| (group, Duration::from_millis(spent)))
                .collect(),
            item_begun: Duration::from_millis(
                test.item_begun_milliseconds.map_or(0, NonZeroU64::get),
            ),
            ended: test.ended,
            additional_time: test.additional_time.map(AdditionalTime::from),
            unit_additional_time: test
                .unit_additional_milliseconds
                .into_iter()
                .map(|(unit, added)| (unit, Duration::from_millis(added)))
                .collect(),
            test_granted: Duration::from_millis(test.test_granted_milliseconds),
            granted: test
                .granted_milliseconds
                .into_iter()
                .map(|(holder, granted)| (holder, Duration::from_millis(granted)))
                .collect(),
            processed: test.processed,
            outcome_processing_stopped: test.outcome_processing_stopped,
            unsettled: test.unsettled,
            parts_ended: test.parts_ended,
            adaptive: test
                .adaptive
                .into_iter()
                .map(AdaptiveSection::restored)
                .collect(),
            engine_outcomes: saved::from_saved(test.engine_outcomes),
            external_scores: saved::from_saved(test.external_scores),
            context: test.context.map(|context| SessionContext {
                qti_context: context.qti_context.into(),
                values: saved::from_saved(context.values),
            }),
            schedule: test.part_schedule,
            closes_in: test.closes_in_milliseconds.map(Duration::from_millis),
            opening: test.opening,
            given: test.given,
        }
    }

    /// Rejects a restored open session whose position is in another test part
    /// than its own, or outside its plan, whose positions are by phase:
    /// while the candidate interacts, that of an item; while the session
    /// awaits a stage, that of the adaptive section it awaits; while it
    /// awaits the opening of a test part, that of an item or of any adaptive
    /// section, where the part before ended when the section's stages ended,
    /// and where the section opens the part awaited. An adaptive section
    /// stands at the position of the item that follows it, which may be of
    /// the next part. Rejects also a session restored with only some items
    /// that lacks the item at its position while the candidate interacts.
    fn check_position(&self, content: &TestContent) -> Result<(), RestoreError> {
        let at_section = |adaptive: &&AdaptiveSection| adaptive.position == self.position;
        let at_item = || {
            self.place_at(content, self.position)
                .map(|place| &place.test_part)
        };
        let test_part = match self.phase.awaiting() {
            Some(section) => self
                .adaptive_section(section)
                .filter(at_section)
                .map(|adaptive| &adaptive.test_part),
            None if self.has_left_part() => {
                let item = at_item();
                let mut sections = self
                    .adaptive
                    .iter()
                    .filter(at_section)
                    .map(|adaptive| &adaptive.test_part);
                let own = item
                    .into_iter()
                    .chain(sections.clone())
                    .find(|part| **part == self.test_part);
                // Without its whole plan, the item at the position may be
                // one it does not hold, of the part that follows a section.
                own.or(item)
                    .or_else(|| self.plan.items().and_then(|_| sections.next()))
            }
            None => at_item(),
        };
        match test_part {
            // Without its whole plan, a session cannot tell where an item it
            // does not hold stands. While the candidate interacts, it needs
            // the item at the candidate's position, as the sections whose
            // time limits it checks are those of that item.
            None if self.plan.items().is_none() && self.plan.key_at(self.position).is_none() => {
                if self.state() == TestState::Interacting {
                    Err(RestoreError::PlanGap(self.position))
                } else {
                    Ok(())
                }
            }
            None => Err(RestoreError::PositionOutsideTest),
            Some(test_part) if *test_part != self.test_part => Err(misplaced(
                content.has_test_part(&self.test_part),
                &self.test_part,
            )),
            Some(_) => Ok(()),
        }
    }

    /// Rejects a restored session that gave an item outside its plan, or drew
    /// a section there, or that stands at an item it did not give.
    fn check_given(&self) -> Result<(), RestoreError> {
        let stands_at_item = self.phase != Phase::Closed
            && self.phase.awaiting().is_none()
            && self.opening.is_none();
        let last_draw = self.draws.last_key_value().map(|(first, _)| *first);
        if !self.given.fits(self.plan.length())
            || last_draw.is_some_and(|first| first >= self.plan.length())
            || (stands_at_item && !self.given.holds(self.position))
        {
            return Err(RestoreError::PositionOutsideTest);
        }
        Ok(())
    }

    /// Rejects a restored session that names a test part, section, or item
    /// reference the content lacks: in the parts ended, the time spent in
    /// each part and section, the sections ended, the time granted to
    /// each unit, and the schedule of the test parts, of which the session
    /// may await one.
    fn check_timed_units(&self, content: &TestContent) -> Result<(), RestoreError> {
        let group = |group: &&Identifier| content.group(group) == Some(*group);
        let unknown = self
            .parts_ended
            .iter()
            .find(|part| !content.has_test_part(part))
            .or_else(|| {
                self.durations
                    .keys()
                    .chain(&self.ended)
                    .find(|identifier| !group(identifier))
            })
            .or_else(|| {
                self.granted
                    .keys()
                    .find(|holder| !group(holder) && content.place(holder).is_none())
            })
            .or_else(|| {
                self.schedule
                    .keys()
                    .chain(self.opening.iter().map(|(_, part)| part))
                    .find(|part| !content.has_test_part(part))
            });
        match unknown {
            Some(unknown) => Err(RestoreError::UnknownReference(unknown.clone())),
            None => Ok(()),
        }
    }

    /// Rejects a restored session that does not hold one record of each
    /// adaptive section of the content, in document order, with its test
    /// part; and an open one that places one outside a whole plan, or before
    /// an adaptive section that comes earlier, or that awaits a stage it has
    /// not asked for.
    fn check_adaptive(&self, content: &TestContent) -> Result<(), RestoreError> {
        let expected = content.adaptive_sections();
        if let Some(extra) = self.adaptive.get(expected.len()) {
            return Err(RestoreError::UnknownReference(extra.section.clone()));
        }
        if let Some((missing, _)) = expected.get(self.adaptive.len()) {
            return Err(RestoreError::MissingReference(missing.clone()));
        }
        let mut earlier = 0;
        for (adaptive, (section, test_part)) in self.adaptive.iter().zip(expected) {
            if adaptive.section != *section || adaptive.test_part != *test_part {
                let known = expected.iter().any(|(known, _)| *known == adaptive.section);
                return Err(misplaced(known, &adaptive.section));
            }
            let beyond = |position| self.plan.items().is_some_and(|items| position > items);
            let is_misplaced = adaptive.position < earlier
                || beyond(adaptive.position)
                || beyond(adaptive.reported);
            if is_misplaced && self.phase != Phase::Closed {
                return Err(RestoreError::PositionOutsideTest);
            }
            earlier = adaptive.position;
        }
        // A section the session awaits was asked for a stage, and has not
        // ended, unless it ended while the session was suspended.
        let suspended = matches!(self.phase, Phase::Suspended { .. });
        let asked = self.phase.awaiting().is_none_or(|section| {
            self.adaptive_section(section).is_some_and(|adaptive| {
                adaptive.requested.is_some() && (suspended || !adaptive.ended)
            })
        });
        if asked {
            Ok(())
        } else {
            Err(RestoreError::Lifecycle)
        }
    }

    /// Rejects a session restored with content that carries a version of an
    /// item reference none of whose instances known to the plan was
    /// re-evaluated, where every one is restored; an instance not restored
    /// may be the one re-evaluated, as [`Restored::Held`] states.
    fn check_versions(&self, content: &TestContent) -> Result<(), RestoreError> {
        for reference in content.versioned() {
            let mut instances = self
                .plan
                .known()
                .filter(|(_, key)| key.reference == *reference)
                .map(|(position, _)| self.items.get(&position))
                .peekable();
            if instances.peek().is_none() {
                continue;
            }
            // Without its whole plan, a session may present instances of a
            // numbered reference it does not hold.
            let mut reevaluated = self.plan.items().is_none() && content.numbered(reference);
            for instance in instances {
                let Some(instance) = instance else {
                    reevaluated = true;
                    break;
                };
                reevaluated |= instance
                    .session
                    .as_ref()
                    .is_some_and(ItemSession::reevaluated);
            }
            if !reevaluated {
                return Err(RestoreError::ItemVersion(reference.clone()));
            }
        }
        Ok(())
    }
}

/// The parts of a saved test session: the test-level part, and each item's
/// instance with its key and its place in the content the session is
/// restored with, by position.
struct SavedParts<'s> {
    test: TestRecord,
    items: BTreeMap<usize, SavedInstance<'s>>,
}

impl<'s> SavedParts<'s> {
    /// The parts of `saved`, a session of `content`. The items are checked
    /// before the test-level position, so that a session saved with other
    /// content is rejected naming its item.
    fn read(content: &'s TestContent, saved: &'s SavedTestSession) -> Result<Self, RestoreError> {
        let test: TestRecord = saved::from_versioned(&saved.test)?;
        let mut items = BTreeMap::new();
        for (&position, item) in &saved.items {
            if position >= test.plan_length {
                return Err(RestoreError::ItemOutsideTest {
                    position,
                    items: test.plan_length,
                });
            }
            let record: InstanceRecord = saved::from_versioned(&item.instance)?;
            let Some((_, place)) = content.place(&item.reference) else {
                return Err(RestoreError::UnknownReference(item.reference.clone()));
            };
            let key = ItemKey {
                reference: item.reference.clone(),
                occurrence: record.occurrence,
            };
            items.insert(
                position,
                SavedInstance {
                    key,
                    record,
                    place,
                    saved: item,
                },
            );
        }
        Ok(Self { test, items })
    }

    /// The key of each item held, by position, in order.
    fn keys(&self) -> impl Iterator<Item = (usize, &ItemKey)> {
        self.items
            .iter()
            .map(|(position, instance)| (*position, &instance.key))
    }
}

/// One item of a saved test session: its key, its instance, the place of
/// its reference in the content, and its saved parts.
struct SavedInstance<'s> {
    key: ItemKey,
    record: InstanceRecord,
    place: &'s Place,
    saved: &'s SavedItem,
}

/// The plan of a session restored with every item: the keys of its items
/// `instances`, each by its position, in order, which must hold one at each
/// position from the first; at each position of the content's, where it
/// fixes the plan.
fn every_key<'k>(
    content: &TestContent,
    instances: impl Iterator<Item = (usize, &'k ItemKey)>,
) -> Result<Vec<ItemKey>, RestoreError> {
    let mut plan = Vec::new();
    for (expected, (position, key)) in instances.enumerate() {
        if position != expected {
            return Err(match content.places().get(expected) {
                Some(place) if content.fixes_plan() => {
                    RestoreError::MissingReference(place.key.reference.clone())
                }
                _ => RestoreError::PlanGap(expected),
            });
        }
        plan.push(key.clone());
    }
    Ok(plan)
}

/// Checks that `keys`, the keys of a session restored with `content`, each
/// by its position, in order, belong to a plan of its test: each key names
/// an item reference of the content, and numbers its instance exactly when
/// a section that holds the reference selects with replacement; no key
/// appears twice; the test parts follow one another in document order,
/// unless `phase` is that of a session that has ended; and, where the
/// content fixes the plan, each key is the item reference of its position in
/// document order. Returns the position of each key.
fn check_plan<'k>(
    content: &TestContent,
    phase: &Phase,
    keys: impl Iterator<Item = (usize, &'k ItemKey)>,
) -> Result<BTreeMap<ItemKey, usize>, RestoreError> {
    let mut positions = BTreeMap::new();
    let mut part = None;
    for (position, key) in keys {
        let Some((fixed, place)) = content.place(&key.reference) else {
            return Err(RestoreError::UnknownReference(key.reference.clone()));
        };
        let items = content.places().len();
        if content.fixes_plan() && position >= items {
            return Err(RestoreError::ItemOutsideTest { position, items });
        }
        let numbered = key.occurrence.is_some() == content.numbered(&key.reference);
        let fixed = !content.fixes_plan() || fixed == position;
        let this_part = content.part_index(&place.test_part);
        let in_order = this_part >= part || *phase == Phase::Closed;
        part = this_part;
        if !numbered || !fixed || !in_order || positions.insert(key.clone(), position).is_some() {
            return Err(RestoreError::ReferenceMismatch(key.reference.clone()));
        }
    }
    Ok(positions)
}

/// Checks `template_defaults`, restored for an instance of `item`: each is
/// a value of a template variable `item` declares, of its cardinality and
/// base type.
fn check_template_defaults(
    item: &ItemContent,
    template_defaults: &BTreeMap<Identifier, VariableValue>,
) -> Result<(), RestoreError> {
    for (template, value) in template_defaults {
        let declaration = item
            .template_declaration(template)
            .ok_or_else(|| RestoreError::UndeclaredVariable(template.clone()))?;
        if !value.fits(declaration.cardinality, declaration.base_type) {
            return Err(RestoreError::MistypedVariable(template.clone()));
        }
    }
    Ok(())
}

/// The rejection of a restored session that places `identifier`, a test
/// part or section, where the content does not: a mismatch where the
/// content has it elsewhere, as `known` states, an unknown reference where
/// the content lacks it.
fn misplaced(known: bool, identifier: &Identifier) -> RestoreError {
    if known {
        RestoreError::ReferenceMismatch(identifier.clone())
    } else {
        RestoreError::UnknownReference(identifier.clone())
    }
}
