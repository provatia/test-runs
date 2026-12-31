//! The time of a test session: the duration of each timed unit, the test,
//! its parts, its sections, and its item references, measured from the
//! timestamps of its inputs; the maximum times that end a unit when they
//! elapse; and the minimum times that hold the candidate in a unit (QTI
//! 3.0.1 information model, section 2.8.5, as interpretation INT-036 reads
//! when each time starts).

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::{Identifier, Lexical, TimeLimits};

use super::plan::Keys;
use super::{Phase, Place, Plan, TestContent, TestInputError, TestSession};
use crate::item_session::{ItemSession, ItemState};
use crate::time::Timestamp;

/// The time limits of a timed unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limits {
    /// The time the candidate must spend in the unit before leaving it.
    pub(crate) minimum: Option<Duration>,
    /// The time after which the unit ends.
    pub(crate) maximum: Option<Duration>,
    /// Whether the unit stays open when its maximum elapses, and ends with
    /// the first submission accepted after it.
    pub(crate) late_submission: bool,
}

impl Limits {
    /// The limits `declared` states, a time that is negative or not finite
    /// standing for none.
    pub(crate) fn of(declared: &TimeLimits) -> Self {
        let seconds = |value: Option<&Lexical<f64>>| {
            value.and_then(|value| Duration::try_from_secs_f64(*value.value()).ok())
        };
        Self {
            minimum: seconds(declared.min_time.as_ref()),
            maximum: seconds(declared.max_time.as_ref()),
            late_submission: declared
                .allow_late_submission
                .as_ref()
                .is_some_and(|late| *late.value()),
        }
    }
}

/// A timed unit the candidate is in, as [`TestSession::timed_units`] lists
/// it, with the time it has left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedUnit<'c> {
    /// What the unit is.
    pub kind: TimedUnitKind,
    /// The identifier of the test, the test part, the section, or the item
    /// reference.
    pub identifier: Identifier,
    /// The title of the test, of a test part that declares one, of a
    /// section, or of the item an item reference names.
    pub title: Option<&'c str>,
    /// Whether the candidate sees the unit: false for a section whose
    /// `visible` is false, whose time limits apply all the same.
    pub visible: bool,
    /// The time left before the unit's maximum time elapses, or `None`
    /// where no maximum time applies.
    pub remaining: Option<Duration>,
}

/// The kinds of unit a maximum time applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimedUnitKind {
    /// The test, whose end ends every other unit.
    Test,
    /// A test part.
    TestPart,
    /// A section.
    Section,
    /// The item of an item reference.
    Item,
}

/// A timed unit of a test session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unit {
    Test,
    /// A test part or a section, by its identifier.
    Group(Identifier),
    /// The item at a position.
    Item(usize),
    /// The opening of the scheduled test part the session awaits.
    Opening,
}

impl TestSession {
    /// Ends each timed unit whose maximum time has elapsed by `at`, in the
    /// order they elapsed, as any input at `at` would before it takes effect:
    /// the input of a caller that applies the time limits when no candidate
    /// input arrives. Returns the identifiers of the units it ended, in that
    /// order; a unit that allows late submission stays open, and is not among
    /// them.
    ///
    /// # Errors
    ///
    /// Rejects the input unless every item session was restored, when a
    /// unit has elapsed by `at`, since ending it closes item sessions and
    /// runs outcome processing; the session is then left as it was.
    pub fn end_elapsed(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<Vec<Identifier>, TestInputError> {
        let mut ended = Vec::new();
        while self.phase != Phase::Closed {
            let Some((moment, unit)) = self.first_expiry(content, at) else {
                break;
            };
            self.require_all_restored(content)?;
            ended.extend(self.unit_identifier(content, &unit));
            self.settle(content, moment);
            self.end_unit(content, moment, &unit);
        }
        Ok(ended)
    }

    /// The time left at `at` before the maximum time of each timed unit the
    /// candidate is in, those [`TestSession::timed_units`] lists, by its
    /// identifier.
    #[must_use]
    pub fn remaining(
        &self,
        content: &TestContent,
        at: Timestamp,
    ) -> BTreeMap<Identifier, Option<Duration>> {
        self.timed_units(content, at)
            .into_iter()
            .map(|unit| (unit.identifier, unit.remaining))
            .collect()
    }

    /// The maximum time of the test, test part, section, or item reference
    /// whose identifier is `scope`, adjusted by the session's additional
    /// testing time and extended by the time granted to it; `None` for a
    /// unit with no maximum time and for an identifier that names none. An
    /// identifier that the test shares with another unit names the test.
    #[must_use]
    pub fn maximum_time(&self, content: &TestContent, scope: &Identifier) -> Option<Duration> {
        let holder = if *scope == content.test().identifier {
            None
        } else {
            Some(content.unit(scope)?)
        };
        self.maximum_of(content, holder)
    }

    /// The maximum time of the test part, section, or item reference
    /// `holder`, or of the test where it is `None`: the least of the one it
    /// declares and the time it stays open as a scheduled test part.
    fn maximum_of(&self, content: &TestContent, holder: Option<&Identifier>) -> Option<Duration> {
        let declared = self
            .limits_of(content, holder)
            .and_then(|limits| limits.maximum);
        declared
            .into_iter()
            .chain(holder.and_then(|part| self.open_time(content, part)))
            .min()
    }

    /// Ends the outermost timed unit that holds the item at `position` and
    /// whose time limits allow late submission and whose maximum time has
    /// elapsed by `at`, a submission of the item having been accepted. Those
    /// inside it end with it, so that the candidate goes on after it alone.
    pub(super) fn end_late(&mut self, content: &TestContent, at: Timestamp, position: usize) {
        let sections = self.sections_at(content, position).into_iter();
        let late = [Unit::Test, Unit::Group(self.test_part.clone())]
            .into_iter()
            .chain(sections.map(Unit::Group))
            .chain([Unit::Item(position)])
            .find(|unit| {
                self.limits(content, unit).is_some_and(|limits| {
                    limits.late_submission
                        && limits
                            .maximum
                            .is_some_and(|maximum| self.spent(unit, at) >= maximum)
                })
            });
        if let Some(unit) = late {
            self.end_unit(content, at, &unit);
        }
    }

    /// Rejects a move at `at` from the current item of a test part navigated
    /// in linear mode to `moved` before the minimum time of each unit it
    /// leaves has passed: of the item, and of the sections, the part, and
    /// the test that it ends or goes out of.
    pub(super) fn require_minimums(
        &self,
        content: &TestContent,
        at: Timestamp,
        moved: &TestSession,
    ) -> Result<(), TestInputError> {
        let mut groups = vec![self.test_part.clone()];
        groups.extend(self.current_sections(content));
        let mut left: Vec<Unit> = groups
            .into_iter()
            .filter(|group| {
                let inside =
                    *group == moved.test_part || moved.current_sections(content).contains(group);
                moved.has_left_part() || !inside
            })
            .map(Unit::Group)
            .collect();
        left.push(Unit::Item(self.position));
        left.extend((moved.phase == Phase::Closed).then_some(Unit::Test));
        self.require_minimum(content, at, &left)
    }

    /// Rejects leaving `units` at `at` while the minimum time of one of them
    /// has not passed, with the time until each has: the times of the units
    /// that hold the candidate run together.
    pub(super) fn require_minimum(
        &self,
        content: &TestContent,
        at: Timestamp,
        units: &[Unit],
    ) -> Result<(), TestInputError> {
        let wait = units
            .iter()
            .filter_map(|unit| {
                let minimum = self.limits(content, unit)?.minimum?;
                let spent = match unit {
                    Unit::Item(_) => self.time_at_item(at),
                    _ => self.spent(unit, at),
                };
                Some(minimum.saturating_sub(spent))
            })
            .max()
            .unwrap_or_default();
        if wait.is_zero() {
            Ok(())
        } else {
            Err(TestInputError::MinimumTime(wait))
        }
    }

    /// The time the candidate has been at the current item by `at`, since its
    /// first attempt began. Its session's duration, which its maximum time
    /// limits, grows no more once the session has closed.
    fn time_at_item(&self, at: Timestamp) -> Duration {
        let instance = self.items.get(&self.position);
        let session = instance.and_then(|instance| instance.session.as_ref());
        if session.is_some_and(|session| session.num_attempts() > 0) {
            self.spent(&Unit::Test, at).saturating_sub(self.item_begun)
        } else {
            Duration::ZERO
        }
    }

    /// The QTI identifier of `unit`: the test's, the part's or the
    /// section's, or the item reference's of the item at its position.
    fn unit_identifier(&self, content: &TestContent, unit: &Unit) -> Option<Identifier> {
        match unit {
            Unit::Test => Some(content.test().identifier.clone()),
            Unit::Group(group) => Some(group.clone()),
            Unit::Item(position) => self.key_at(*position).map(|key| key.reference.clone()),
            Unit::Opening => None,
        }
    }

    /// Ends `unit` at `moment`: an item's session closes, and outcome
    /// processing runs; a section, a part, or the test ends as no rule ends
    /// it. The opening of a scheduled test part enters it.
    fn end_unit(&mut self, content: &TestContent, moment: Timestamp, unit: &Unit) {
        match unit {
            Unit::Opening => self.open(content, moment),
            Unit::Test => self.cut_test(content, moment),
            Unit::Item(position) => {
                self.close_items(content, moment, |at, _| at == *position);
                self.process_outcomes(content);
            }
            Unit::Group(group) if *group == self.test_part => self.cut_part(content, moment),
            Unit::Group(section) => self.cut_section(content, moment, section),
        }
    }

    /// Closes at `moment` the session of each item held whose position and
    /// place `chosen` accepts, as the end of the unit that holds them closes
    /// it; the session of an item that holds none is derived closed from the
    /// unit's end on ([`TestSession::derived_session`]).
    pub(super) fn close_items(
        &mut self,
        content: &TestContent,
        moment: Timestamp,
        chosen: impl Fn(usize, &Place) -> bool,
    ) {
        let plan = &self.plan;
        for (&position, instance) in &mut self.items {
            let place = plan
                .key_at(position)
                .and_then(|key| content.place(&key.reference))
                .filter(|(fixed, _)| !content.fixes_plan() || *fixed == position);
            if let (Some((_, place)), Some(session)) = (place, &mut instance.session)
                && chosen(position, place)
            {
                session.close(&place.item, moment);
            }
        }
    }

    /// Extends the maximum time of the test, the test part, the section, or
    /// the item reference whose identifier is `scope` by `time`, on top of
    /// the additional testing time the session was created with. Where the
    /// test bears the identifier of one of the others, both take the time,
    /// as they do the time added at the start, but for one that rejects it.
    /// Time granted to the test also moves the close of the scheduled test
    /// part the candidate is in.
    ///
    /// # Errors
    ///
    /// Rejects the input once the test has ended, for a `scope` that names
    /// none of these, for a unit to which no maximum time applies, and for
    /// one the candidate has no time in any more
    /// ([`TestInputError::UnitEnded`]). Of the items of an item reference,
    /// only one restored is known to be closed.
    pub fn grant_time(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        scope: &Identifier,
        time: Duration,
    ) -> Result<(), TestInputError> {
        self.timed(content, at, |session| {
            if session.phase == Phase::Closed {
                return Err(TestInputError::Closed);
            }
            session.add_time(content, scope, time)
        })
    }

    /// Extends the maximum time of the test, the test part, the section, or
    /// the item reference whose identifier is `scope` by `time`, or of the
    /// test and the other where both have it.
    fn add_time(
        &mut self,
        content: &TestContent,
        scope: &Identifier,
        time: Duration,
    ) -> Result<(), TestInputError> {
        let test = (*scope == content.test().identifier).then_some(None);
        let mut holders: Vec<Option<&Identifier>> = test
            .into_iter()
            .chain(content.unit(scope).map(Some))
            .collect();
        if holders.is_empty() {
            return Err(TestInputError::UnknownScope(scope.clone()));
        }
        holders.retain(|holder| self.maximum_of(content, *holder).is_some());
        if holders.is_empty() {
            return Err(TestInputError::NoMaximum(scope.clone()));
        }
        holders.retain(|holder| holder.is_none_or(|holder| self.holds_time(content, holder)));
        if holders.is_empty() {
            return Err(TestInputError::UnitEnded(scope.clone()));
        }
        for holder in &holders {
            let granted = match holder {
                None => &mut self.test_granted,
                Some(holder) => self.granted.entry((*holder).clone()).or_default(),
            };
            *granted = granted.saturating_add(time);
        }
        if holders
            .iter()
            .any(|holder| holder.is_none_or(|holder| *holder == self.test_part))
        {
            self.closes_in = self.closes_in.map(|left| left.saturating_add(time));
        }
        Ok(())
    }

    /// Whether the candidate is in the test part, section, or item reference
    /// `holder`, or may still come to it: it holds an item that lies neither
    /// in a unit that has ended nor before the candidate where they cannot go
    /// back, and is not closed where `holder` names it, or an adaptive
    /// section that may present another.
    fn holds_time(&self, content: &TestContent, holder: &Identifier) -> bool {
        let awaits_items = self.adaptive.iter().any(|adaptive| {
            !adaptive.ended
                && !self.parts_ended.contains(&adaptive.test_part)
                && (adaptive.section == *holder || adaptive.test_part == *holder)
        });
        let goes_back = !self.has_left_part() && !content.linear(&self.test_part);
        let next = self.opening.as_ref().map(|(position, _)| *position);
        let next = next.unwrap_or(self.position);
        awaits_items
            || (0..self.plan.len()).any(|position| {
                self.place_at(content, position).is_some_and(|place| {
                    let holds = place.test_part == *holder
                        || place.sections.contains(holder)
                        || self.is_open_instance(position, holder);
                    let reachable =
                        position >= next || goes_back && place.test_part == self.test_part;
                    holds && reachable && !self.has_ended(content, place)
                })
            })
    }

    /// Whether the item at `position` is one of the item reference
    /// `reference` that is not known to be closed.
    fn is_open_instance(&self, position: usize, reference: &Identifier) -> bool {
        self.key_at(position)
            .is_some_and(|key| key.reference == *reference)
            && self
                .items
                .get(&position)
                .and_then(|instance| instance.session.as_ref())
                .is_none_or(|session| session.state() != ItemState::Closed)
    }
}

impl<P: Plan> TestSession<P> {
    /// The latest moment by which the time limits of the test and of its test
    /// parts have ended the session, were its time to run on from `at` without
    /// a stop: when the maximum time of the test elapses, or once those of the
    /// part the candidate is in and of every part after it have, each entered
    /// as the one before it ends or, where it is scheduled, as it opens. `None`
    /// where a part and the test have no maximum time, or one that allows late
    /// submission.
    ///
    /// ```
    /// # use provatia_qti_runtime::TestSession;
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let session = TestSession::new(&content, start, 7);
    /// assert_eq!(session.latest_end(&content, start), None, "nothing limits it");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn latest_end(&self, content: &TestContent, at: Timestamp) -> Option<Timestamp> {
        let ending = |unit: &Unit| {
            self.limits(content, unit)
                .filter(|limits| !limits.late_submission)?
                .maximum
        };
        let test = ending(&Unit::Test)
            .map(|maximum| at.after(maximum.saturating_sub(self.spent(&Unit::Test, at))));
        let awaited = self.opening.as_ref().map(|(_, part)| part);
        let next = awaited.unwrap_or(&self.test_part);
        let mut parts = content
            .test()
            .test_parts
            .iter()
            .map(|part| &part.identifier)
            .skip_while(|part| *part != next);
        let parts = parts.try_fold(at, |entered, part| {
            let unit = Unit::Group(part.clone());
            let (declared, open) = if awaited.is_none() && *part == self.test_part {
                let spent = self.spent(&unit, at);
                (
                    ending(&unit).map(|maximum| maximum.saturating_sub(spent)),
                    self.closes_in
                        .map(|left| left.saturating_sub(self.since_clock(at))),
                )
            } else {
                (ending(&unit), self.open_time(content, part))
            };
            let window = self.schedule.get(part);
            let entered = window.map_or(entered, |window| entered.max(window.opens));
            Some(entered.after(declared.into_iter().chain(open).min()?))
        });
        test.into_iter().chain(parts).min()
    }

    /// The next moment at which time alone changes the session: at which the
    /// maximum time of a timed unit elapses, as its additional and granted
    /// time extend it, the test's, the current test part's, or a section's
    /// while the session's clock runs, or an item's while its attempt is
    /// open; at which a scheduled test part closes; or at which the one the
    /// session awaits opens. `None` where there is none, as while the
    /// session is suspended. A unit that allows late submission stays open
    /// when its maximum elapses, and is left out. A moment earlier than an
    /// input's has passed, and the input, or [`TestSession::end_elapsed`],
    /// makes the change.
    #[must_use]
    pub fn next_expiry(&self, content: &TestContent) -> Option<Timestamp> {
        if self.phase == Phase::Closed {
            return None;
        }
        self.next_expiry_of(content).map(|(moment, _)| moment)
    }

    /// Applies `input` at `at` once every maximum time that has elapsed by
    /// then has ended its unit; that ending stands whether `input` is
    /// accepted or rejected. Every input checks what it needs before it
    /// changes the session, so a rejected input leaves the session as the
    /// ending left it, the time counted up to `at` taken back.
    pub(super) fn timed<T>(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        input: impl FnOnce(&mut Self) -> Result<T, TestInputError>,
    ) -> Result<T, TestInputError> {
        // The units ended are the caller's to report, through
        // `end_elapsed`, which runs first.
        let _ended = P::end_elapsed_units(self, content, at)?;
        let counted = (
            self.clock,
            self.closes_in,
            self.test_duration,
            self.durations.clone(),
        );
        self.settle(content, at);
        input(self).inspect_err(|_| {
            (
                self.clock,
                self.closes_in,
                self.test_duration,
                self.durations,
            ) = counted;
        })
    }

    /// The timed units the candidate is in, each with the time left at `at`
    /// before its maximum time elapses: the test, the current test part,
    /// the sections that hold the current item, outermost first, and its
    /// reference. The time of a test part or a section counts while the
    /// candidate is in it, and that of an item reference is the duration of
    /// its item session (interpretation INT-036).
    ///
    /// ```
    /// # use provatia_qti_runtime::TestSession;
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let session = TestSession::new(&content, start, 7);
    /// let units = session.timed_units(&content, start);
    /// let named: Vec<(&str, Option<&str>)> = units
    ///     .iter()
    ///     .map(|unit| (unit.identifier.as_str(), unit.title))
    ///     .collect();
    /// assert_eq!(
    ///     named,
    ///     [
    ///         ("scored-planets", Some("Planets")),
    ///         ("P", None),
    ///         ("S", Some("Planets")),
    ///         ("I1", Some("Red planet")),
    ///     ]
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn timed_units<'c>(&self, content: &'c TestContent, at: Timestamp) -> Vec<TimedUnit<'c>> {
        let timed = |(kind, unit): (TimedUnitKind, Unit),
                     identifier: Identifier,
                     title: Option<&'c str>,
                     visible: bool| {
            let limits = self.limits(content, &unit);
            let declared = limits
                .and_then(|limits| limits.maximum)
                .map(|maximum| maximum.saturating_sub(self.spent(&unit, at)));
            let closes = self
                .closes_in
                .filter(|_| kind == TimedUnitKind::TestPart)
                .map(|left| left.saturating_sub(self.since_clock(at)));
            let remaining = declared.into_iter().chain(closes).min();
            TimedUnit {
                kind,
                identifier,
                title,
                visible,
                remaining,
            }
        };
        let test = content.test();
        let mut units = vec![timed(
            (TimedUnitKind::Test, Unit::Test),
            test.identifier.clone(),
            Some(&test.title),
            true,
        )];
        if self.has_left_part() {
            return units;
        }
        let part_title = test
            .test_parts
            .iter()
            .find(|part| part.identifier == self.test_part)
            .and_then(|part| part.title.as_deref());
        units.push(timed(
            (TimedUnitKind::TestPart, Unit::Group(self.test_part.clone())),
            self.test_part.clone(),
            part_title,
            true,
        ));
        let mut sections = self.current_sections(content);
        sections.retain(|section| !self.has_closed_early(content, section));
        for section in sections {
            let heading = content.heading(&section);
            units.push(timed(
                (TimedUnitKind::Section, Unit::Group(section.clone())),
                section,
                heading.map(|heading| heading.title.as_str()),
                heading.is_none_or(|heading| heading.visible),
            ));
        }
        if let Some(key) = self
            .key_at(self.position)
            .filter(|_| self.phase.awaiting().is_none())
        {
            let title = content
                .item(&key.reference)
                .map(|item| item.item().title.as_str());
            units.push(timed(
                (TimedUnitKind::Item, Unit::Item(self.position)),
                key.reference.clone(),
                title,
                true,
            ));
        }
        units
    }

    /// Adds the time from the clock to `at` to the test, the current part,
    /// and the sections that hold the current item, and sets the clock to
    /// `at`, or stops it once the test has ended. While the session awaits a
    /// stage, only the close of a scheduled test part comes nearer.
    pub(super) fn settle(&mut self, content: &TestContent, at: Timestamp) {
        let Some(clock) = self.clock else {
            return;
        };
        let passed = at.since(clock);
        self.closes_in = self.closes_in.map(|left| left.saturating_sub(passed));
        if self.phase.awaiting().is_some() {
            self.clock = Some(at);
            return;
        }
        self.test_duration = self.test_duration.saturating_add(passed);
        if self.phase != Phase::Closed {
            let mut groups = vec![self.test_part.clone()];
            groups.extend(self.current_sections(content));
            for group in groups {
                let spent = self.durations.entry(group).or_default();
                *spent = spent.saturating_add(passed);
            }
        }
        self.clock = (self.phase != Phase::Closed).then_some(at);
    }

    /// The first of the moments of [`next_expiry_of`](Self::next_expiry_of),
    /// if it is by `at`.
    pub(super) fn first_expiry(
        &self,
        content: &TestContent,
        at: Timestamp,
    ) -> Option<(Timestamp, Unit)> {
        self.next_expiry_of(content)
            .filter(|(moment, _)| *moment <= at)
    }

    /// The first moment at which the maximum time of a timed unit the
    /// session runs elapses, or its scheduled test part closes, with that
    /// unit, or at which the scheduled test part it awaits opens: the test,
    /// the current part and the sections that hold the current item while
    /// the clock runs, and every item whose attempt is open; a unit that
    /// allows late submission stays open when its maximum elapses, and is
    /// left out.
    fn next_expiry_of(&self, content: &TestContent) -> Option<(Timestamp, Unit)> {
        let elapses = |since: Timestamp, unit: Unit| {
            let limits = self.limits(content, &unit)?;
            let maximum = limits.maximum.filter(|_| !limits.late_submission)?;
            let left = maximum.saturating_sub(self.spent(&unit, since));
            Some((since.after(left), unit))
        };
        let part = || Unit::Group(self.test_part.clone());
        let mut ends = Vec::new();
        if let Some(clock) = self.clock {
            let closes = self.closes_in.map(|left| (clock.after(left), part()));
            if self.phase.awaiting().is_some() {
                ends.extend(closes);
            } else {
                ends.extend(elapses(clock, Unit::Test));
                ends.extend(closes);
                ends.extend(elapses(clock, part()));
                let sections = self.current_sections(content).into_iter();
                ends.extend(
                    sections
                        .filter(|section| !self.ended.contains(section))
                        .filter(|section| !self.has_closed_early(content, section))
                        .filter_map(|section| elapses(clock, Unit::Group(section))),
                );
            }
        }
        for (&position, instance) in &self.items {
            let session = instance.session.as_ref();
            let since = session.and_then(ItemSession::interacting_since);
            ends.extend(since.and_then(|since| elapses(since, Unit::Item(position))));
        }
        ends.extend(self.opening_moment().map(|opens| (opens, Unit::Opening)));
        ends.into_iter().min_by_key(|(moment, _)| *moment)
    }

    pub(super) fn limits(&self, content: &TestContent, unit: &Unit) -> Option<Limits> {
        match unit {
            Unit::Test => self.limits_of(content, None),
            Unit::Group(group) => self.limits_of(content, Some(group)),
            Unit::Item(position) => {
                let key = self.key_at(*position)?;
                self.limits_of(content, Some(&key.reference))
            }
            Unit::Opening => None,
        }
    }

    /// The time limits the test part, section, or item reference `holder`
    /// declares, or the test where it is `None`, their maximum extended by
    /// the time added and granted to the unit.
    fn limits_of(&self, content: &TestContent, holder: Option<&Identifier>) -> Option<Limits> {
        let mut limits = match holder {
            None => content.test_time_limits(),
            Some(holder) => content.time_limits(holder),
        }?;
        limits.maximum = limits
            .maximum
            .and_then(|maximum| self.extended(content, holder, maximum));
        Some(limits)
    }

    /// `time`, the maximum time of the test part, section, or item reference
    /// `holder`, or of the test where it is `None`, extended by the time
    /// added to the unit, or else by the session's additional testing time,
    /// and by the time granted to it. `None` where the session's additional
    /// time is unlimited.
    pub(super) fn extended(
        &self,
        content: &TestContent,
        holder: Option<&Identifier>,
        time: Duration,
    ) -> Option<Duration> {
        let unit = holder.unwrap_or(&content.test().identifier);
        let adjusted = match (self.unit_additional_time.get(unit), self.additional_time) {
            (Some(added), _) => time.saturating_add(*added),
            (None, Some(additional)) => additional.adjust(time)?,
            (None, None) => time,
        };
        let granted = match holder {
            None => self.test_granted,
            Some(holder) => self.granted.get(holder).copied().unwrap_or_default(),
        };
        Some(adjusted.saturating_add(granted))
    }

    /// The time from the clock to `at`, none while the clock stands.
    fn since_clock(&self, at: Timestamp) -> Duration {
        self.clock.map_or(Duration::ZERO, |clock| at.since(clock))
    }

    /// The time spent in `unit`, which holds the candidate, by `at`: an
    /// item's duration, and the time the clock has run with the candidate in
    /// the test, a test part, or a section, which is not spent while the
    /// session awaits a stage.
    fn spent(&self, unit: &Unit, at: Timestamp) -> Duration {
        let counted = match unit {
            Unit::Test => self.test_duration,
            Unit::Group(group) => self.durations.get(group).copied().unwrap_or_default(),
            Unit::Item(position) => {
                let session = self.items.get(position);
                let session = session.and_then(|instance| instance.session.as_ref());
                return session.map_or(Duration::ZERO, |session| session.elapsed(at));
            }
            Unit::Opening => return Duration::ZERO,
        };
        if self.phase.awaiting().is_some() {
            return counted;
        }
        counted.saturating_add(self.since_clock(at))
    }
}
