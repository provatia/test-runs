//! The questions a session has given its candidate, and their numbers: an
//! item is numbered after those given before it, and keeps its number. An
//! item that a pre-condition or a branch rule passes over is not given,
//! while one that an end no rule asks for keeps from the candidate is
//! (interpretation INT-124).

use std::ops::RangeInclusive;

use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};

use super::navigation::shared_length;
use super::{ItemKey, Phase, TestContent, TestSession};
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
    /// gone on without another answer.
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
        let left = entered
            .checked_sub(1)
            .and_then(|left| self.place_at(content, left));
        let Some((left, entered)) = left.zip(self.place_at(content, entered)) else {
            return false;
        };
        let branches = |holder: &Identifier| !content.branch_rules(holder).is_empty();
        let conditions = |holder: &Identifier| !content.pre_conditions(holder).is_empty();
        let shared = shared_length(&left.sections, &entered.sections);
        left.sections.iter().skip(shared).any(branches)
            || entered.sections.iter().skip(shared).any(conditions)
            || branches(&left.key.reference)
            || conditions(&entered.key.reference)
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
        if (self.position..end).all(|position| self.given.holds(position)) {
            return;
        }
        let mut onward = self.clone();
        if let Phase::Suspended { begun, awaiting } = &self.phase {
            onward.phase = match awaiting.clone() {
                Some(section) => Phase::Awaiting {
                    section,
                    begun: *begun,
                },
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

    /// The items before `end` the session gives once it has gone on that far,
    /// the candidate answering nothing more, no stage coming, and each test
    /// part open.
    fn given_before(mut self, content: &TestContent, at: Timestamp, end: usize) -> Given {
        self.schedule.clear();
        while self.phase != Phase::Closed && self.position < end {
            if self.opening.is_some() {
                self.open(content, at);
            } else if let Some(section) = self.phase.awaiting().cloned() {
                self.stop_awaiting();
                if content.linear(&self.test_part) {
                    self.move_from(content, at, self.position, vec![section]);
                } else {
                    self.give_reached(content);
                    self.end_part(content, at);
                }
            } else if content.linear(&self.test_part) && !self.rest_is_certain(content) {
                if !content.simultaneous(&self.test_part) {
                    let left = self.position;
                    self.close_items(content, at, |position, _| position == left);
                    self.process_outcomes(content);
                }
                self.step_forward(content, at);
            } else {
                let after = self.part_end(content);
                (self.position..after).for_each(|position| self.given.give(position));
                if after >= end {
                    break;
                }
                self.end_part(content, at);
            }
        }
        self.given.before(end)
    }
}
