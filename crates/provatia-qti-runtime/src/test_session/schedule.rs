//! The schedule of a session's test parts: when each opens and closes, a
//! setting of the delivery that QTI does not declare. A session enters a
//! scheduled part no earlier than its opening, waiting with its time
//! standing still, and the part closes for the session as a maximum time
//! would: as long after the session entered it as the part is scheduled,
//! extended by the session's additional time for it and the time granted
//! to it, so that a suspension, a grant, and a stay in an earlier part past
//! its close move the close later. A session started after a part opened
//! has the time left until its close, and one started after a part closed
//! never enters it.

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
    /// session enters the next; a session started inside that part's window
    /// has the time left until its close.
    pub(super) fn skip_closed_parts(&mut self, content: &TestContent, at: Timestamp) -> usize {
        let mut from = 0;
        for part in &content.test().test_parts {
            let Some(window) = self.schedule.get(&part.identifier) else {
                break;
            };
            if window.closes > at {
                if window.opens < at {
                    self.started_late = Some((part.identifier.clone(), window.closes.since(at)));
                }
                break;
            }
            self.parts_ended.insert(part.identifier.clone());
            while from < self.plan.len()
                && self.test_part_at(content, from) == Some(&part.identifier)
            {
                from += 1;
            }
        }
        self.give_closed_parts(content, at, from);
        from
    }

    /// Enters the first item from `from` on at `at`, as [`TestSession::enter`]
    /// does, or waits for the opening of the test part there, of the item or
    /// of an adaptive section yet to run, when it opens later, its time
    /// standing still; ends the test when no item is left.
    pub(super) fn advance(
        &mut self,
        content: &TestContent,
        at: Timestamp,
        from: Option<usize>,
        created: bool,
    ) {
        let waited = from.and_then(|from| {
            // An adaptive section yet to run stands where its first stage
            // goes, before the item there.
            let adaptive = self.adaptive.iter().find(|adaptive| {
                adaptive.position == from
                    && !adaptive.ended
                    && !self.parts_ended.contains(&adaptive.test_part)
            });
            let part = match adaptive {
                Some(adaptive) => &adaptive.test_part,
                None => self.test_part_at(content, from)?,
            };
            let opens = self.schedule.get(part)?.opens;
            (opens > at).then(|| (from, part.clone()))
        });
        if waited.is_some() {
            self.opening = waited;
            self.clock = None;
        } else if from.is_some_and(|position| self.enter(content, at, position)) {
            let entered = self.entered(content);
            self.evaluate_template_defaults(content, entered, created);
        } else {
            self.finish(content, at);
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
        if let Some((from, _)) = self.opening.take() {
            self.clock = Some(at);
            self.advance(content, at, Some(from), false);
        }
    }
}

impl<P: Plan> TestSession<P> {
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

    /// The maximum time of the scheduled test part `part`, from when the
    /// session entered it: the length of its window, or what was left of it
    /// when the session started inside it, extended by `added`, the time
    /// added to the part, or else by what the session's additional time adds
    /// to the window's length. `None` for a part with no window, and where
    /// the session's additional time is unlimited.
    pub(super) fn scheduled_time(
        &self,
        part: &Identifier,
        added: Option<Duration>,
    ) -> Option<Duration> {
        let window = self.schedule.get(part)?;
        let length = window.closes.since(window.opens);
        let base = match &self.started_late {
            Some((late, left)) if late == part => *left,
            _ => length,
        };
        match (added, self.additional_time) {
            (Some(added), _) => Some(base.saturating_add(added)),
            (None, Some(additional)) => additional
                .adjust(length)
                .map(|adjusted| base.saturating_add(adjusted.saturating_sub(length))),
            (None, None) => Some(base),
        }
    }
}
