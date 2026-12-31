//! The questions a session has given its candidate, and their numbers: an
//! item is numbered after those given before it, and keeps its number. An
//! item that a pre-condition or a branch rule passes over is not given,
//! while one that an end no rule asks for keeps from the candidate is
//! (interpretation INT-124).

use std::ops::RangeInclusive;

use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};

use super::{ItemKey, Phase, TestContent, TestInputError, TestSession};
use crate::item_session::ItemState;
use crate::time::Timestamp;

/// The positions of the items given to the candidate, in the order given, as
/// runs of positions that follow one another: the first of each, and the one
/// after its last.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Given(Vec<(usize, usize)>);

impl Given {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every item of a plan of `length` items.
    pub(super) fn all(length: usize) -> Self {
        Self(vec![(0, length)]).before(length)
    }

    /// Whether the item at `position` is given.
    pub(super) fn holds(&self, position: usize) -> bool {
        let mut runs = self.0.iter();
        runs.any(|&(first, end)| (first..end).contains(&position))
    }

    /// The positions of the items, in the order given.
    pub(super) fn positions(&self) -> impl Iterator<Item = usize> {
        self.0.iter().flat_map(|&(first, end)| first..end)
    }

    /// Whether each run is one of a plan of `length` items.
    pub(super) fn fits(&self, length: usize) -> bool {
        let mut runs = self.0.iter();
        runs.all(|&(first, end)| first < end && end <= length)
    }

    /// Gives the item at `position`, unless it is given already.
    fn give(&mut self, position: usize) {
        if self.holds(position) {
            return;
        }
        match self.0.last_mut() {
            Some((_, end)) if *end == position => *end += 1,
            _ => self.0.push((position, position + 1)),
        }
    }

    /// Those of the items that stand before `end`.
    pub(super) fn before(self, end: usize) -> Self {
        let runs = self.0.into_iter();
        let runs = runs.map(|(first, after)| (first, after.min(end)));
        Self(runs.filter(|(first, after)| first < after).collect())
    }

    /// Moves the items from `position` on by `count`, the length of a stage
    /// the plan takes in there.
    pub(super) fn make_room(&mut self, position: usize, count: usize) {
        let runs = std::mem::take(&mut self.0).into_iter();
        let split = runs.flat_map(|(first, end)| {
            let moved = (first.max(position) + count, end + count);
            [(first, end.min(position)), moved]
        });
        self.0 = split.filter(|(first, end)| first < end).collect();
    }
}

impl TestSession {
    /// The numbers of the questions of each item the session presents, by
    /// its place: those given to the candidate, counted from 1 in the order
    /// given through the questions each item stands for
    /// ([`AssessmentItem::questions`](provatia_qti::AssessmentItem::questions)),
    /// so that no number changes. `None` for an item that stands for none,
    /// for one that a pre-condition or a branch rule passed over, and for one
    /// the candidate has not reached:
    /// a test part navigated in linear mode gives its items one by one, and
    /// one navigated in nonlinear mode all at once. An end that no rule asks
    /// for gives the items the session would have presented had the candidate
    /// gone on by the shortest way, opening each item they came to and
    /// answering none.
    ///
    /// ```
    /// # use provatia_qti_runtime::{TestSession, Timestamp};
    /// # let (content, start, i1, i2, mars) =
    /// #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/scored_planets.rs"));
    /// let session = TestSession::new(&content, start, 7);
    /// assert_eq!(session.question_numbers(&content), [Some(1..=1), Some(2..=2)]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn question_numbers(&self, content: &TestContent) -> Vec<Option<RangeInclusive<usize>>> {
        let mut numbers = vec![None; self.plan.len()];
        let mut last = 0;
        for position in self.given.positions() {
            let first = last + 1;
            last += self.questions_at(content, position);
            if let Some(number) = numbers.get_mut(position) {
                *number = (first <= last).then_some(first..=last);
            }
        }
        numbers
    }

    /// The keys of the items annulled ([`crate::ItemContent::annulled`]) that
    /// the session has given the candidate, whose points they have.
    pub fn annulled_items(&self, content: &TestContent) -> impl Iterator<Item = &ItemKey> {
        self.given.positions().filter_map(|position| {
            let is_annulled = self.place_at(content, position)?.item.is_annulled();
            self.key_at(position).filter(|_| is_annulled)
        })
    }

    /// The number of the last question of the candidate's test part or, where
    /// the part asks none, of the last before it, 0 where there is none.
    /// `None` while an adaptive section of the part may present another item,
    /// while a pre-condition or a branch rule ahead in a part navigated in
    /// linear mode may pass one over, and where the session stands at no item.
    #[must_use]
    pub fn last_question_number(&self, content: &TestContent) -> Option<usize> {
        self.position(content)?;
        if !self.rest_is_certain(content) {
            return None;
        }
        let mut given = self.given.clone();
        (self.position..self.part_end(content)).for_each(|position| given.give(position));
        let questions = given.positions();
        Some(
            questions
                .map(|position| self.questions_at(content, position))
                .sum(),
        )
    }

    /// How many questions the item at `position` stands for.
    fn questions_at(&self, content: &TestContent, position: usize) -> usize {
        self.key_at(position)
            .and_then(|key| content.item(&key.reference))
            .map_or(1, |item| item.item().questions())
    }

    /// Whether the candidate's test part presents exactly the items its plan
    /// still holds from the current one on, unless an end comes first.
    fn rest_is_certain(&self, content: &TestContent) -> bool {
        !(self.part_awaits_items()
            || content.has_conditions()
                && content.linear(&self.test_part)
                && (self.position + 1..self.part_end(content))
                    .any(|entered| self.may_pass_over(content, entered)))
    }

    /// Whether a rule evaluated between the item before `entered` and the one
    /// there may pass over the latter: a branch rule of the item or a section
    /// left, or a pre-condition of the item or a section entered.
    fn may_pass_over(&self, content: &TestContent, entered: usize) -> bool {
        let Some(before) = entered.checked_sub(1) else {
            return false;
        };
        let left = self.place_at(content, before);
        let Some((left, place)) = left.zip(self.place_at(content, entered)) else {
            return false;
        };
        let branches = |holder: &Identifier| !content.branch_rules(holder).is_empty();
        let conditions = |holder: &Identifier| !content.pre_conditions(holder).is_empty();
        let shared = self.shared((before, &left.sections), (entered, &place.sections));
        left.sections.iter().skip(shared).any(branches)
            || place.sections.iter().skip(shared).any(conditions)
            || branches(&left.key.reference)
            || conditions(&place.key.reference)
    }

    /// Gives the candidate what they can open from the current position: the
    /// item there, and in a test part navigated in nonlinear mode every item
    /// of the part.
    pub(super) fn give_reached(&mut self, content: &TestContent) {
        if content.linear(&self.test_part) {
            self.given.give(self.position);
            return;
        }
        for position in 0..self.plan.len() {
            if self.in_current_part(content, position) {
                self.given.give(position);
            }
        }
    }

    /// Gives the candidate the items before `end` that an end at `at`, of the
    /// test, its part, or a section, keeps from them.
    pub(super) fn give_kept_back(&mut self, content: &TestContent, at: Timestamp, end: usize) {
        if !self.may_give(end) {
            return;
        }
        let mut onward = self.clone();
        if let Phase::Suspended { awaiting } = &self.phase {
            onward.phase = match awaiting.clone() {
                Some(section) => Phase::Awaiting { section },
                None => Phase::Interacting,
            };
        }
        self.given = onward.given_before(content, at, end);
    }

    /// Gives the candidate the items before `end`, those of the test parts
    /// that closed before the session was created at `at`.
    pub(super) fn give_closed_parts(&mut self, content: &TestContent, at: Timestamp, end: usize) {
        if end > 0 {
            let mut onward = self.clone();
            onward.schedule.clear();
            onward.advance(content, at, Some(0), true);
            self.given = onward.given_before(content, at, end);
        }
    }

    /// Whether the session may still give an item that stands before `end`.
    fn may_give(&self, end: usize) -> bool {
        self.phase != Phase::Closed
            && (self.position..end).any(|position| !self.given.holds(position))
    }

    /// The items before `end` the session gives once it has gone on that far
    /// by the shortest way: the candidate opens each item they come to and
    /// answers nothing more, no time runs out, no stage comes, and each test
    /// part is open.
    fn given_before(mut self, content: &TestContent, at: Timestamp, end: usize) -> Given {
        self.schedule.clear();
        while self.may_give(end) {
            let gone_on = if self.opening.is_some() {
                self.open(content, at);
                Ok(())
            } else if let Some(section) = self.phase.awaiting().cloned() {
                self.end_adaptive(content, at, &section, false)
            } else {
                self.leave_unanswered(content, at)
            };
            debug_assert_eq!(gone_on, Ok(()), "an end needs every item restored");
            if gone_on.is_err() {
                break;
            }
        }
        self.given.before(end)
    }

    /// Goes on from the current item with the responses it has: in a test
    /// part navigated in nonlinear mode, past the part; in one navigated in
    /// linear mode, as [`TestSession::forward`] does, whether or not the item
    /// may be left so, and in the same step from each item after it before
    /// which the session evaluates nothing and awaits no stage.
    fn leave_unanswered(
        &mut self,
        content: &TestContent,
        at: Timestamp,
    ) -> Result<(), TestInputError> {
        let linear = content.linear(&self.test_part);
        let submits = linear && !content.simultaneous(&self.test_part);
        let mut next = self.position + 1;
        while linear && self.in_current_part(content, next) && !self.evaluates_before(content, next)
        {
            next += 1;
        }
        for position in self.position..next {
            self.given.give(position);
            self.apply_to_item(content, position, |session, item| {
                if session.state() == ItemState::Initial {
                    session.begin(item, at)?;
                }
                if submits {
                    session.close(item, at);
                }
                Ok(())
            })?;
        }
        if submits {
            self.process_outcomes(content);
        }
        self.position = next - 1;
        if linear {
            self.step_forward(content, at);
        } else {
            self.end_part(content, at);
        }
        Ok(())
    }

    /// Whether the session, before it presents the item at `entered` of a
    /// test part navigated in linear mode after the one before it, evaluates
    /// a rule or a template default, or awaits a stage.
    fn evaluates_before(&self, content: &TestContent, entered: usize) -> bool {
        self.may_pass_over(content, entered)
            || self.waiting_at(entered, &self.test_part).is_some()
            || self
                .key_at(entered)
                .is_some_and(|key| !content.template_defaults(&key.reference).is_empty())
    }
}
