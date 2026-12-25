//! The schedule of a session's test parts: when each opens and closes, a
//! setting of the delivery that QTI does not declare. A session enters a
//! scheduled part no earlier than its opening, waiting with its time
//! standing still, and the part closes for the session as long after the
//! session entered it as the part is scheduled, extended by the session's
//! additional time for it and the time granted to it, or to the test while
//! the session is in it. So a suspension, a grant, and a stay in an earlier
//! part past its close move the close later, and the wait for a stage does
//! not. A session started after a part opened has the time left until its
//! close, and one started after a part closed never enters it.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};

use super::{Phase, Plan, TestContent, TestInputError, TestSession};
use crate::time::Timestamp;

/// When a test part opens and closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartWindow {
    /// The time before which no session enters the part.
    pub opens: Timestamp,
    /// The time at which the part closes for a session that entered it at
    /// its opening, without additional or granted time.
    pub closes: Timestamp,
}

impl TestSession {
    /// Ends, as never reached, each test part at the start of the session
    /// whose window closed by `at`, and returns the position from which the
    /// session enters the next.
    pub(super) fn skip_closed_parts(&mut self, content: &TestContent, at: Timestamp) -> usize {
        let mut from = 0;
        for part in &content.test().test_parts {
            let window = self.schedule.get(&part.identifier);
            if window.is_none_or(|window| window.closes > at) {
                break;
            }
            self.parts_ended.insert(part.identifier.clone());
            self.pass_adaptive_of(&part.identifier);
            while self.test_part_at(content, from) == Some(&part.identifier) {
                from += 1;
            }
        }
        self.give_closed_parts(content, at, from);
        from
    }

    /// Goes on at `at` into the first test part from the position `from` on
    /// that presents anything: to the first item, or adaptive section, that
    /// the pre-conditions of the part, and in a part navigated in linear mode
    /// those of its sections and items, allow. Before a scheduled part that
    /// its pre-conditions allow and that opens later the session waits, its
    /// time standing still, and does not evaluate them again as it opens. The
    /// test ends when nothing is left, or without `from`.
    pub(super) fn advance(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        from: Option<usize>,
        created: bool,
    ) {
        let awaited = self.opening.take().map(|(_, test_part)| test_part);
        let mut evaluated: BTreeMap<Identifier, bool> =
            awaited.into_iter().map(|part| (part, true)).collect();
        let end = self.plan.len();
        for position in from.unwrap_or(end + 1)..=end {
            for test_part in self.parts_at(content, position) {
                if !self.holds_once(content, &test_part, &mut evaluated) {
                    self.pass_adaptive_of(&test_part);
                    continue;
                }
                let opens = self.schedule.get(&test_part).map(|window| window.opens);
                if opens.is_some_and(|opens| opens > at) {
                    self.opening = Some((position, test_part));
                    self.clock = None;
                    self.closes_in = None;
                    return;
                }
                // Only a session created after the opening has missed some of it.
                let opened = opens.filter(|_| created).unwrap_or(at);
                let open_time = self.open_time(content, &test_part);
                self.closes_in = open_time.map(|time| time.saturating_sub(at.since(opened)));
                if let Some(section) = self.adaptive_at(content, position, &test_part) {
                    self.await_stage(at, position, &test_part, section);
                } else if self.test_part_at(content, position) == Some(&test_part)
                    && (!content.linear(&test_part)
                        || self.allows(content, position, &[], &mut evaluated))
                {
                    self.position = position;
                    self.test_part = test_part;
                    self.give_reached(content);
                } else {
                    continue;
                }
                let entered = self.entered(content);
                return self.evaluate_template_defaults(content, entered, created);
            }
        }
        self.finish(content, at);
    }

    /// The test parts of what stands at `position`, in document order: of
    /// the adaptive sections yet to run, which stand where their first stage
    /// goes, and of the item there.
    fn parts_at(&self, content: &TestContent, position: usize) -> Vec<Identifier> {
        let adaptive = self.adaptive.iter();
        let mut parts: Vec<Identifier> = adaptive
            .filter(|adaptive| adaptive.position == position && !adaptive.ended)
            .map(|adaptive| &adaptive.test_part)
            .chain(self.test_part_at(content, position))
            .cloned()
            .collect();
        parts.dedup();
        parts
    }

    /// Ends the adaptive sections of the test part `test_part`, which the
    /// session leaves or does not enter.
    pub(super) fn pass_adaptive_of(&mut self, test_part: &Identifier) {
        for adaptive in &mut self.adaptive {
            adaptive.ended |= adaptive.test_part == *test_part;
        }
    }

    /// Takes up at `at` the session suspended while it awaited the opening
    /// of a test part: it awaits the opening again, or enters the part when
    /// it opened meanwhile, with as much time as if it had opened then.
    /// `begun` says whether the session had accepted an input.
    pub(super) fn resume_opening(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        begun: bool,
    ) -> Result<(), TestInputError> {
        let opened = self.awaited_opening().is_some_and(|(_, opens)| opens <= at);
        if opened {
            self.require_all_restored(content)?;
        }
        self.phase = if begun {
            Phase::Interacting
        } else {
            Phase::Initial
        };
        if opened {
            self.open(content, at);
        }
        Ok(())
    }

    /// Ends the wait for a stage of the adaptive section the session awaits,
    /// as its scheduled test part closes: the section ends, and the session
    /// takes up the test as it was, to end the part.
    pub(super) fn stop_awaiting(&mut self) {
        if let Phase::Awaiting { section, begun } = self.phase.clone() {
            if let Some(adaptive) = self.adaptive_section_mut(&section) {
                adaptive.ended = true;
            }
            self.phase = if begun {
                Phase::Interacting
            } else {
                Phase::Initial
            };
        }
    }

    /// Enters at `at` the test part whose opening the session awaits.
    pub(super) fn open(&mut self, content: &TestContent, at: Timestamp) {
        if let Some(&(from, _)) = self.opening.as_ref() {
            self.clock = Some(at);
            self.advance(content, at, Some(from), false);
        }
    }
}

impl<P: Plan> TestSession<P> {
    /// Whether the candidate has left the test part that the session names
    /// its own: the test has ended, or the part has and the next has yet to
    /// open.
    pub(super) fn has_left_part(&self) -> bool {
        self.phase == Phase::Closed || self.opening.is_some()
    }

    /// The test part whose opening the session awaits, by its identifier,
    /// with the time it opens; `None` while the session awaits none.
    #[must_use]
    pub fn awaited_opening(&self) -> Option<(&Identifier, Timestamp)> {
        let (_, part) = self.opening.as_ref()?;
        Some((part, self.schedule.get(part)?.opens))
    }

    /// The moment at which the test part the session awaits opens, unless
    /// the session is suspended, when it enters the part once resumed.
    pub(super) fn opening_moment(&self) -> Option<Timestamp> {
        if matches!(self.phase, Phase::Suspended { .. } | Phase::Closed) {
            return None;
        }
        self.awaited_opening().map(|(_, opens)| opens)
    }

    /// How long the scheduled test part `part` stays open for a session that
    /// enters it: the length of its window, with the time added and granted
    /// to it. `None` for a part with no window, and where the session's
    /// additional time is unlimited.
    pub(super) fn open_time(&self, content: &TestContent, part: &Identifier) -> Option<Duration> {
        let window = self.schedule.get(part)?;
        self.extended(content, Some(part), window.closes.since(window.opens))
    }
}
