//! Moving through a test session: the checks a move makes before it changes
//! anything; to the target of a branch rule that holds, past the items and
//! sections of a linear test part whose pre-conditions are false, out of a
//! test part at its end, and into the next test part whose pre-conditions
//! hold (QTI 3.0.1 information model, section 2.8.3); and into an adaptive
//! section, to wait for its stage. The pre-conditions and branch rules of
//! the items of an adaptive section are not evaluated, and the content holds
//! no branch rule that targets one of them.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{Identifier, Single, VariableValue};

use super::content::BranchTarget;
use super::scope::RunningVariables;
use super::timing::Unit;
use super::{ItemKey, Move, Phase, Place, Plan, TestContent, TestInputError, TestSession};
use crate::expression::Work;
use crate::random::Random;
use crate::time::Timestamp;

/// The items an input needs restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemsNeeded {
    /// The items at these positions of the plan.
    Positions(Vec<usize>),
    /// Every item of the plan.
    Every,
}

/// Where a move the checks accept leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Destination {
    /// To the item at this position of the current test part, which is
    /// navigated in nonlinear mode.
    Item(usize),
    /// Forward from the current item of a test part navigated in linear
    /// mode, where its branch rules and pre-conditions lead.
    Forward,
    /// Into the adaptive section of the current test part, navigated in
    /// nonlinear mode, that waits at this position for a stage
    /// (interpretation INT-059).
    Stage(usize),
}

impl TestSession {
    /// Checks the move `to` at `at` without making it, and returns where it
    /// leads. In a part navigated in linear mode, a move is to the next item
    /// only, after a response to an item that may not be skipped, and once
    /// the minimum time of each timed unit it leaves has passed; it needs
    /// the current item restored, and every item where
    /// [`TestSession::items_needed`] says so, though the minimum time of the
    /// current item holds it without them. In one navigated in nonlinear
    /// mode, it is to an item of the part, and needs the items it leaves and
    /// reaches restored, or, to the next item, into an adaptive section that
    /// waits there for a stage, and needs every item, whose results the
    /// request for it reports.
    pub(super) fn check_move(
        &self,
        content: &TestContent,
        at: Timestamp,
        to: Move,
    ) -> Result<Destination, TestInputError> {
        self.accept(content)?;
        if !content.linear(&self.test_part) {
            if to == Move::Next
                && let Some(slot) = self.stage_next()
            {
                self.require_all_restored(content)?;
                return Ok(Destination::Stage(slot));
            }
            let target = self
                .nonlinear_target(content, &to)
                .ok_or(TestInputError::Move(to))?;
            self.require_restored(content, self.position)?;
            self.require_restored(content, target)?;
            return Ok(Destination::Item(target));
        }
        if to != Move::Next {
            return Err(TestInputError::Move(to));
        }
        // allow-skipping "is only applicable when the item is in a test-part
        // with individual submission mode" (QTI 3.0.1 information model,
        // section 7.19.6).
        if !content.simultaneous(&self.test_part) {
            self.require_responded(content, self.position)?;
        }
        let item = self.require_minimum(content, at, &[Unit::Item(self.position)]);
        let restored = if self.forward_needs_every_item(content) {
            self.require_all_restored(content)
        } else {
            Ok(())
        };
        // Which of the sections, the part, and the test the move leaves
        // depends on where its branch rules and pre-conditions lead, so a
        // minimum time that holds one of them is checked by making the move
        // on a copy.
        let mut groups = vec![Unit::Test, Unit::Group(self.test_part.clone())];
        groups.extend(self.current_sections(content).into_iter().map(Unit::Group));
        if restored.is_ok() && self.require_minimum(content, at, &groups).is_err() {
            let mut moved = self.clone();
            moved.forward(content, at)?;
            self.require_minimums(content, at, &moved)?;
        }
        item.and(restored)?;
        Ok(Destination::Forward)
    }

    /// The items the move `to` needs restored, found from the plan, the
    /// content, and the test-level state alone, so that a caller restores them
    /// before the move: in a part navigated in linear mode, every item for a
    /// move to the next item that submits the item left, as one does in a part
    /// with individual submission, unless the test's outcome processing may
    /// wait ([`TestContent::outcomes_wait`]), that can end the test part or
    /// ask for a stage, as one can wherever a pre-condition or a branch rule
    /// may decide where it leads, or that reaches an item whose template
    /// defaults may read any item, and the current item for another; in one
    /// navigated in nonlinear mode, every item for a move to the next item
    /// that asks for a stage, and the current item and the one the move
    /// reaches for another.
    #[must_use]
    pub fn items_needed(&self, content: &TestContent, to: &Move) -> ItemsNeeded {
        if !content.linear(&self.test_part) {
            if *to == Move::Next && self.stage_next().is_some() {
                return ItemsNeeded::Every;
            }
            let mut positions = vec![self.position];
            positions.extend(
                self.nonlinear_target(content, to)
                    .filter(|target| *target != self.position),
            );
            return ItemsNeeded::Positions(positions);
        }
        if *to == Move::Next && self.forward_needs_every_item(content) {
            ItemsNeeded::Every
        } else {
            ItemsNeeded::Positions(vec![self.position])
        }
    }

    /// The items a submission of the item of `key` needs restored: the
    /// current item and that one where the test's outcome processing may
    /// wait ([`TestContent::outcomes_wait`]), and every item otherwise.
    ///
    /// ```
    /// # use provatia_qti_runtime::{ItemsNeeded, TestSession};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let session = TestSession::new(&content, start, 7);
    /// assert_eq!(
    ///     session.items_needed_to_submit(&content, &i2),
    ///     ItemsNeeded::Positions(vec![0, 1])
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn items_needed_to_submit(&self, content: &TestContent, key: &ItemKey) -> ItemsNeeded {
        if !content.outcomes_wait() {
            return ItemsNeeded::Every;
        }
        let mut positions = vec![self.position];
        positions.extend(
            self.position_of(key)
                .filter(|position| *position != self.position),
        );
        ItemsNeeded::Positions(positions)
    }

    /// The position after the current item, in a test part navigated in
    /// nonlinear mode, where an adaptive section of the part that has not
    /// ended waits for a stage, which a move to the next item asks for
    /// (interpretation INT-059).
    fn stage_next(&self) -> Option<usize> {
        let next = self.position.saturating_add(1);
        self.waiting_at(next, &self.test_part).map(|_| next)
    }

    /// The position the move `to` reaches in the current test part, which
    /// is navigated in nonlinear mode, or `None` when it leads outside it.
    fn nonlinear_target(&self, content: &TestContent, to: &Move) -> Option<usize> {
        let in_part = |target: usize| self.in_current_part(content, target);
        match to {
            Move::Next => self
                .position
                .checked_add(1)
                .filter(|target| in_part(*target)),
            Move::Previous => self
                .position
                .checked_sub(1)
                .filter(|target| in_part(*target)),
            Move::To(key) => self.position_of(key).filter(|target| in_part(*target)),
        }
    }

    /// Checks that the candidate may end the current test part at `at`: no
    /// minimum time holds the part, or, in a part navigated in linear mode,
    /// its current sections and item, nor the test where ending the part
    /// ends the test; and every item was restored.
    pub(super) fn check_end_part(
        &self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        self.accept(content)?;
        let mut left = vec![Unit::Group(self.test_part.clone())];
        if content.linear(&self.test_part) {
            left.extend(self.current_sections(content).into_iter().map(Unit::Group));
            left.push(Unit::Item(self.position));
        }
        self.require_minimum(content, at, &left)?;
        self.require_all_restored(content)?;
        if let Err(held) = self.require_minimum(content, at, &[Unit::Test]) {
            let mut ended = self.clone();
            ended.end_part(content, at);
            if ended.phase == Phase::Closed {
                return Err(held);
            }
        }
        Ok(())
    }

    /// Checks that the candidate may end the test at `at`: no minimum time
    /// holds the test or the current part, or, in a part navigated in linear
    /// mode, its current sections and item; and every item was restored.
    pub(super) fn check_end_test(
        &self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        self.accept(content)?;
        let mut left = vec![Unit::Test, Unit::Group(self.test_part.clone())];
        if content.linear(&self.test_part) {
            left.extend(self.current_sections(content).into_iter().map(Unit::Group));
            left.push(Unit::Item(self.position));
        }
        self.require_minimum(content, at, &left)?;
        self.require_all_restored(content)
    }

    /// Moves forward from the current item of a test part navigated in
    /// linear mode, which the candidate leaves, as [`Destination::Forward`]
    /// leads. In a part with individual submission, the move first submits
    /// the item left, and ends each timed unit holding it whose maximum
    /// time had elapsed and whose time limits allow late submission; where
    /// that ends a section, the part, or the test, the move goes no further.
    pub(super) fn forward(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        let left = self.position;
        if content.simultaneous(&self.test_part) {
            self.leave_item(content, at, left)?;
        } else {
            self.submit_left_item(content, at, left)?;
            self.end_late(content, at, left);
            if self.has_left_part() || self.position != left {
                return Ok(());
            }
        }
        self.step_forward(content, at);
        Ok(())
    }

    /// Whether a move forward from the current item of a test part
    /// navigated in linear mode needs every item: in a part with individual
    /// submission, it runs outcome processing, which reads them all, unless
    /// that may wait; a pre-condition or a branch rule may decide where it
    /// leads; the template defaults of the item it reaches may read any
    /// item; it ends the part when no item of the part follows the current
    /// item; and it asks for a stage, reporting the results of the
    /// section's items, when an adaptive section of the part that still
    /// waits for one stands next.
    fn forward_needs_every_item(&self, content: &TestContent) -> bool {
        let next = self.position.saturating_add(1);
        (!content.simultaneous(&self.test_part) && !content.outcomes_wait())
            || content.has_conditions()
            || content.has_template_defaults()
            || self.waiting_at(next, &self.test_part).is_some()
            || !self.in_current_part(content, next)
    }

    /// Moves on from the current item of the current test part, which is
    /// navigated in linear mode: to the target of the first branch rule of
    /// the item that holds, or else to the next item, as
    /// [`TestSession::move_from`] goes on from there.
    pub(super) fn step_forward(&mut self, content: &TestContent, at: Timestamp) {
        let mut inside = self.sections_at(content, self.position);
        let next = self.position.saturating_add(1);
        // The branch rules of the items of an adaptive section are ignored.
        let rule = self
            .place_at(content, self.position)
            .filter(|place| !content.in_adaptive(place))
            .map(|place| place.key.reference.clone())
            .and_then(|item| self.branch(content, &item, next));
        let from = match rule {
            Some(target) => self.follow(content, at, next, &mut inside, target),
            None => Some(next),
        };
        if let Some(from) = from {
            self.move_from(content, at, from, inside);
        }
    }

    /// The position from `from` on of the first item of the current test
    /// part outside the section `section`, or the end of the part.
    fn after_section(&self, content: &TestContent, from: usize, section: &Identifier) -> usize {
        self.first_in_part(content, from, |place| !place.sections.contains(section))
            .unwrap_or_else(|| self.part_end(content))
    }

    /// Takes the branch to `target` of a rule that holds, of an item or a
    /// section left before `from`, `inside` the sections that hold what the
    /// rule belongs to: returns where the session goes on from, or `None`
    /// once the branch ended the part or the test. `inside` then holds the
    /// sections whose end the session comes to there, or goes on in: a jump
    /// to a target leaves out those it leads out of, whose rules are not
    /// evaluated (interpretation INT-125).
    fn follow(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        from: usize,
        inside: &mut Vec<Identifier>,
        target: BranchTarget,
    ) -> Option<usize> {
        match target {
            BranchTarget::To(target) => {
                let position = self
                    .ahead(content, from, &target)
                    .unwrap_or_else(|| self.part_end(content));
                self.pass_adaptive_before(position, &target);
                let entered = self.sections_entered(content, position);
                inside.truncate(self.shared((self.position, inside), (position, &entered)));
                Some(position)
            }
            // The section that holds what the rule belongs to
            // (interpretation INT-057).
            BranchTarget::ExitSection => Some(match inside.last() {
                Some(exited) => {
                    let after = self.after_section(content, from, exited);
                    // The section, or one around it, may be drawn again.
                    let mut draws = self.draws.range(from..after);
                    let again = draws.find(|(_, within)| **within < inside.len());
                    again.map_or(after, |(first, _)| *first)
                }
                None => from,
            }),
            BranchTarget::ExitTestPart => {
                self.end_part(content, at);
                None
            }
            BranchTarget::ExitTest => {
                self.finish(content, at);
                None
            }
        }
    }

    /// The position from `from` on at which the current test part presents
    /// `target`, an item, a section, or an adaptive section, which stands
    /// where its first stage will go; `None` when the session presents
    /// nothing of it there.
    fn ahead(&self, content: &TestContent, from: usize, target: &Identifier) -> Option<usize> {
        match self.adaptive_section(target) {
            Some(adaptive) => (!adaptive.ended).then_some(adaptive.position),
            None => self.first_in_part(content, from, |place| {
                place.key.reference == *target || place.sections.contains(target)
            }),
        }
    }

    /// The sections that hold what the session presents at `position` of the
    /// current test part, outermost first: the adaptive section that waits
    /// there for a stage, or those of the item; none at the end of the part.
    fn sections_entered(&self, content: &TestContent, position: usize) -> Vec<Identifier> {
        match self.waiting_at(position, &self.test_part) {
            Some(adaptive) => vec![adaptive.section.clone()],
            None if self.in_current_part(content, position) => self.sections_at(content, position),
            None => Vec::new(),
        }
    }

    /// Moves to the first item of the current part from `from` on that the
    /// pre-conditions of the sections it enters and its own allow, or into
    /// an adaptive section of the part that stands before it, to wait for its
    /// stage; the part ends when neither is left. On the way it leaves
    /// sections of `inside`, those the candidate is in, outermost first, and
    /// follows the first branch rule of each that holds, innermost first.
    pub(super) fn move_from(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        from: usize,
        mut inside: Vec<Identifier>,
    ) {
        let test_part = self.test_part.clone();
        let mut evaluated = BTreeMap::new();
        let mut position = from;
        // The position up to which the sections of `inside` go on.
        let mut reached = self.position;
        loop {
            let entered = self.sections_entered(content, position);
            if inside.len() > self.shared((reached, &inside), (position, &entered))
                && let Some(section) = inside.pop()
            {
                if let Some(target) = self.branch(content, &section, position) {
                    match self.follow(content, at, position, &mut inside, target) {
                        Some(landing) => position = landing,
                        None => return,
                    }
                }
                continue;
            }
            reached = position;
            if let Some(section) = self.adaptive_at(content, position, &test_part) {
                return self.await_stage(at, position, &test_part, section);
            }
            if !self.in_current_part(content, position) {
                return self.end_part(content, at);
            }
            if self.allows(content, position, inside.len(), &mut evaluated) {
                self.position = position;
                self.give_reached(content);
                self.evaluate_template_defaults(content, vec![position], false);
                return;
            }
            position = position.saturating_add(1);
        }
    }

    /// Ends the section `section` where its time ends it, and no rule: its
    /// item sessions close, and outcome processing runs. A candidate who is in
    /// it, in a part navigated in linear mode, moves past it, as
    /// [`TestSession::move_from`] goes on from the first item after it, and the
    /// items it had left count as given.
    pub(super) fn cut_section(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        section: &Identifier,
    ) {
        let mut inside = self.current_sections(content);
        let depth = inside.iter().position(|holder| holder == section);
        // The sections inside it end with it, before their own end.
        inside.truncate(depth.map_or(0, |depth| depth + 1));
        let moves = depth.is_some() && content.linear(&self.test_part);
        let after = self.after_section(content, self.position, section);
        if moves {
            self.give_kept_back(content, at, after);
        }
        self.ended.insert(section.clone());
        self.leave_adaptive(|adaptive| adaptive.section == *section);
        self.close_items(content, at, |_, place| place.sections.contains(section));
        self.process_outcomes(content);
        if moves {
            self.move_from(content, at, after, inside);
        }
    }

    /// Ends the current test part where the candidate or its time ends it,
    /// and no rule: the items it had left count as given.
    pub(super) fn cut_part(&mut self, content: &TestContent, at: Timestamp) {
        self.give_kept_back(content, at, self.part_end(content));
        self.stop_waiting(at);
        self.end_part(content, at);
    }

    /// Ends the test where the candidate, its time, or the delivery system
    /// ends it, and no rule: the items it had left count as given.
    pub(super) fn cut_test(&mut self, content: &TestContent, at: Timestamp) {
        self.give_kept_back(content, at, self.plan.len());
        self.finish(content, at);
    }

    /// Ends the current test part: its item sessions close as those of an
    /// ended test do, outcome processing runs, and the session enters the
    /// next test part its pre-conditions allow, or the test ends as
    /// [`TestSession::finish`] ends it.
    pub(super) fn end_part(&mut self, content: &TestContent, at: Timestamp) {
        let test_part = self.test_part.clone();
        self.close_items(content, at, |_, place| place.test_part == test_part);
        let after = self.part_end(content);
        self.parts_ended.insert(test_part.clone());
        self.leave_adaptive(|adaptive| adaptive.test_part == test_part);
        self.process_outcomes(content);
        let from = match self.branch(content, &test_part, after) {
            // The part has ended, so a rule that exits it, or a section of
            // it, leads where no rule would (interpretation INT-057).
            None | Some(BranchTarget::ExitTestPart | BranchTarget::ExitSection) => Some(after),
            Some(BranchTarget::To(target)) => {
                let passed = self.adaptive.partition_point(|adaptive| {
                    content.part_index(&adaptive.test_part) < content.part_index(&target)
                });
                self.pass_adaptive(passed);
                self.part_ahead(content, after, &target)
            }
            Some(BranchTarget::ExitTest) => None,
        };
        self.advance(content, at, from, false);
    }

    /// The position from `from` on where the test part `test_part` starts;
    /// `None` when the session presents nothing of it there.
    fn part_ahead(
        &self,
        content: &TestContent,
        from: usize,
        test_part: &Identifier,
    ) -> Option<usize> {
        (from..=self.plan.len()).find(|position| {
            self.test_part_at(content, *position) == Some(test_part)
                || self.waiting_at(*position, test_part).is_some()
        })
    }

    /// The first position from `from` on in the current test part whose
    /// place `wanted` accepts.
    pub(super) fn first_in_part(
        &self,
        content: &TestContent,
        from: usize,
        wanted: impl Fn(&Place) -> bool,
    ) -> Option<usize> {
        (from..self.plan.len())
            .map_while(|position| {
                self.place_at(content, position)
                    .filter(|place| place.test_part == self.test_part)
                    .map(|place| (position, place))
            })
            .find_map(|(position, place)| wanted(place).then_some(position))
    }

    /// The target of the first branch rule of the test part, section, or
    /// item reference `holder` that is true, but for the rules whose target
    /// the session does not present from `from` on (interpretation INT-126).
    fn branch(
        &mut self,
        content: &TestContent,
        holder: &Identifier,
        from: usize,
    ) -> Option<BranchTarget> {
        let rules = content.branch_rules(holder);
        if rules.is_empty() {
            return None;
        }
        let of_part = *holder == self.test_part;
        self.evaluate(content, |variables| {
            let session = variables.session;
            rules.iter().find_map(|(target, condition)| {
                let leads = match target {
                    BranchTarget::To(part) if of_part => {
                        session.part_ahead(content, from, part).is_some()
                    }
                    BranchTarget::To(target) => session.ahead(content, from, target).is_some(),
                    _ => true,
                };
                (leads
                    && condition.evaluate(variables)
                        == VariableValue::Single(Single::Boolean(true)))
                .then(|| target.clone())
            })
        })
    }

    /// Ends the test: every item session closes, the responses of attempts
    /// still open are processed, items never attempted are processed with
    /// no response, and outcome processing runs.
    pub(super) fn finish(&mut self, content: &TestContent, at: Timestamp) {
        self.close_items(content, at, |_, _| true);
        self.parts_ended.insert(self.test_part.clone());
        self.leave_adaptive(|_| true);
        // No section is entered again.
        self.draws.clear();
        // Outcome processing reads the items never attempted as closed.
        self.phase = Phase::Closed;
        self.clock = None;
        self.closes_in = None;
        self.opening = None;
        self.process_outcomes(content);
    }

    /// The positions whose template defaults are evaluated when the session
    /// enters the current test part, as the QTI 3.0.1 information model,
    /// templateDefault, times them: in one navigated in linear mode, the
    /// current item, "immediately prior to the start of the first attempt";
    /// in one navigated in nonlinear mode, every item of the part, "at the
    /// start of the testPart".
    pub(super) fn entered(&self, content: &TestContent) -> Vec<usize> {
        if !content.linear(&self.test_part) {
            (0..self.plan.len())
                .filter(|position| self.in_current_part(content, *position))
                .collect()
        } else if self.phase.awaiting().is_some() {
            // The item at the session's position follows the stage.
            Vec::new()
        } else {
            vec![self.position]
        }
    }

    /// Evaluates the template defaults of the items at `positions`, which the
    /// session has just entered, with its variables as they are; a default
    /// whose value is NULL or not one of its variable's cardinality and base
    /// type leaves the declared default (interpretation INT-082). When the
    /// session is being created (`created`), the values are kept in the item's
    /// instance, which no input changes after; later, they create the item's
    /// session, which holds them from then on, beside the outcomes that a CAT
    /// engine returned for the item before.
    pub(super) fn evaluate_template_defaults(
        &mut self,
        content: &TestContent,
        positions: Vec<usize>,
        created: bool,
    ) {
        let evaluated = self.evaluate(content, |variables| {
            let mut evaluated = Vec::new();
            for position in positions {
                let Some(place) = variables.session.place_at(content, position) else {
                    continue;
                };
                let defaults = content.template_defaults(&place.key.reference);
                if defaults.is_empty() {
                    continue;
                }
                let values: BTreeMap<Identifier, VariableValue> = defaults
                    .iter()
                    .filter_map(|(template, expression)| {
                        let declared = place.item.template_declaration(template)?;
                        let value = expression
                            .evaluate(variables)
                            .fitted(declared.cardinality, declared.base_type);
                        (!value.is_null()).then(|| (template.clone(), value))
                    })
                    .collect();
                evaluated.push((position, values));
            }
            evaluated
        });
        for (position, values) in evaluated {
            let Some(place) = self.place_at(content, position) else {
                continue;
            };
            let session_context = self.context.as_ref();
            let Some(instance) = self.items.get_mut(&position) else {
                continue;
            };
            if created {
                instance.template_defaults = values;
            } else {
                let mut session = instance.session_with(content, place, session_context, values);
                if let Some(staged) = &instance.session {
                    let returned = staged.engine_outcomes();
                    session.merge_engine_outcomes(
                        returned
                            .map(|(it, value)| (it.clone(), value.clone()))
                            .collect(),
                    );
                }
                instance.session = Some(session);
            }
        }
    }

    /// Whether the pre-conditions of the test part or section `holder` hold.
    /// One move evaluates them once, of a section at each draw, and keeps what
    /// it found in `evaluated`, for a condition that draws a random number may
    /// differ the next time.
    pub(super) fn holds_once(
        &mut self,
        content: &TestContent,
        holder: &Identifier,
        evaluated: &mut BTreeMap<Identifier, bool>,
    ) -> bool {
        if let Some(holds) = evaluated.get(holder) {
            return *holds;
        }
        let holds = self.holds(content, holder);
        evaluated.insert(holder.clone(), holds);
        holds
    }

    /// Whether the item at `position` of a linear part may be presented where
    /// the session is in the `shared` outermost of its sections already: the
    /// pre-conditions of each section it enters, outermost first, and its own
    /// hold.
    pub(super) fn allows(
        &mut self,
        content: &TestContent,
        position: usize,
        shared: usize,
        evaluated: &mut BTreeMap<Identifier, bool>,
    ) -> bool {
        let sections = self.sections_at(content, position);
        if let Some(within) = self.draws.get(&position) {
            for section in sections.iter().skip(*within) {
                evaluated.remove(section);
            }
        }
        let Some(key) = self.key_at(position).cloned() else {
            return false;
        };
        // An adaptive section's pre-conditions are evaluated when the
        // session enters it, and those of its items not at all.
        let adaptive = sections.iter().any(|section| content.is_adaptive(section));
        sections
            .get(shared..)
            .unwrap_or_default()
            .iter()
            .filter(|section| !content.is_adaptive(section))
            .all(|section| self.holds_once(content, section, evaluated))
            && (adaptive || self.holds(content, &key.reference))
    }

    /// Whether no pre-condition of the test part, section, or item
    /// reference `holder` is false; a pre-condition that is NULL or not a
    /// boolean does not skip it.
    pub(super) fn holds(&mut self, content: &TestContent, holder: &Identifier) -> bool {
        let conditions = content.pre_conditions(holder);
        if conditions.is_empty() {
            return true;
        }
        self.evaluate(content, |variables| {
            conditions.iter().all(|condition| {
                let value = condition.evaluate(variables);
                value != VariableValue::Single(Single::Boolean(false))
            })
        })
    }

    /// What `read` finds with the variables of the session as they are, the
    /// random source moved on by what it draws.
    fn evaluate<T>(
        &mut self,
        content: &TestContent,
        read: impl FnOnce(&RunningVariables<'_>) -> T,
    ) -> T {
        let random = Random::new(self.random);
        let value = read(&RunningVariables {
            session: self,
            content,
            random: &random,
            work: &Work::new(),
            outcome_processing: false,
            unsettled: &BTreeSet::new(),
            reads_unsettled: &Cell::new(false),
            derived: RefCell::default(),
        });
        self.random = random.state();
        value
    }

    /// The identifier of the test part of the item at `position`.
    pub(super) fn test_part_at<'c>(
        &self,
        content: &'c TestContent,
        position: usize,
    ) -> Option<&'c Identifier> {
        self.place_at(content, position)
            .map(|place| &place.test_part)
    }
}

impl<P: Plan> TestSession<P> {
    /// The sections the candidate is in, outermost first: the adaptive
    /// section whose stage the session awaits, or those that hold the
    /// current item.
    pub(super) fn current_sections(&self, content: &TestContent) -> Vec<Identifier> {
        match self.phase.awaiting() {
            Some(section) => vec![section.clone()],
            None => self.sections_at(content, self.position),
        }
    }

    /// The sections that hold the item at `position`, outermost first.
    pub(super) fn sections_at(&self, content: &TestContent, position: usize) -> Vec<Identifier> {
        self.place_at(content, position)
            .map_or_else(Vec::new, |place| place.sections.clone())
    }

    /// How many of the sections `inside`, which hold the item at `left`, from
    /// the outermost, go on up to `position`, whose sections are `entered`: a
    /// section drawn again in between is another one.
    pub(super) fn shared(
        &self,
        (left, inside): (usize, &[Identifier]),
        (position, entered): (usize, &[Identifier]),
    ) -> usize {
        let same = inside.iter().zip(entered);
        let same = same.take_while(|(left, entered)| left == entered).count();
        let draws = self.draws.range(..=position).rev();
        draws
            .take_while(|(first, _)| **first > left)
            .fold(same, |shared, (_, within)| shared.min(*within))
    }
}
