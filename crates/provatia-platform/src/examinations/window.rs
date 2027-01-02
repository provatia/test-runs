//! The window of an examination: from when an access code is accepted, after
//! when no attempt starts, and when the kernel completes every attempt still
//! open.

use std::time::Duration;

use provatia_service::outages::Outage;
use serde::Serialize;
use thiserror::Error;
use time::OffsetDateTime;

/// How long after its `closes_at` the admission of a suspended examination ends,
/// which nobody resumes: a day, in which whoever moved its candidates to another
/// has pressed nothing more. `provatia_admission_end` holds it too. Chosen, not
/// measured.
const HELD: Duration = Duration::from_hours(24);

/// The times of an examination: from `opens_at` an access code is
/// accepted, after `closes_at` no attempt starts, and at `ends_at`, when
/// it has one, the kernel completes every attempt still open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::FromRow)]
#[expect(
    clippy::struct_field_names,
    reason = "each time is named as the API and the column name it"
)]
pub struct Window {
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    ends_at: Option<OffsetDateTime>,
}

impl Window {
    /// The window of the three times.
    ///
    /// # Errors
    ///
    /// Refuses a `closes_at` no later than `opens_at`, and an `ends_at`
    /// earlier than `closes_at`.
    pub fn new(
        opens_at: OffsetDateTime,
        closes_at: OffsetDateTime,
        ends_at: Option<OffsetDateTime>,
    ) -> Result<Self, WindowError> {
        if closes_at <= opens_at {
            Err(WindowError::ClosesBeforeOpening)
        } else if ends_at.is_some_and(|ends_at| ends_at < closes_at) {
            Err(WindowError::EndsBeforeClosing)
        } else {
            Ok(Self {
                opens_at,
                closes_at,
                ends_at,
            })
        }
    }

    /// The window from `opens_at` to `closes_at`, with the same end.
    pub(super) const fn with_hours(
        self,
        opens_at: OffsetDateTime,
        closes_at: OffsetDateTime,
    ) -> Self {
        Self {
            opens_at,
            closes_at,
            ..self
        }
    }

    /// The window after `outage`: where it had opened by then, the hours at
    /// which it closes and ends come later by as long as it was open during the
    /// outage, each if it falls within the outage or less than 24 hours after
    /// it, and it closes no later than it ends.
    pub(super) fn after(self, outage: Outage) -> Self {
        if self.opens_at >= outage.ended_at {
            return self;
        }
        let missed = outage.ended_at - outage.began_at.max(self.opens_at);
        let moved = |hour| {
            let near = (outage.began_at..outage.moves_before()).contains(&hour);
            if near { hour + missed } else { hour }
        };
        let ends_at = self.ends_at.map(moved);
        Self { ends_at, ..self }.closing_by_its_end(moved(self.closes_at))
    }

    /// The window after a suspension of every attempt: it closes later as after
    /// an outage of that length, and ends when it did, since a suspension moves
    /// no end.
    pub(super) fn after_suspension(self, suspension: Outage) -> Self {
        let closes_at = self.after(suspension).closes_at;
        self.closing_by_its_end(closes_at)
    }

    /// The window while every attempt is suspended since `suspended_at`: unless
    /// it had closed by then, it closes [`HELD`] later.
    pub(super) fn held_since(self, suspended_at: OffsetDateTime) -> Self {
        if self.closes_at < suspended_at {
            return self;
        }
        self.closing_by_its_end(self.closes_at + HELD)
    }

    /// The window that closes at `closes_at`, or as it ends if that is earlier.
    fn closing_by_its_end(self, closes_at: OffsetDateTime) -> Self {
        let closes_at = self
            .ends_at
            .map_or(closes_at, |ends_at| closes_at.min(ends_at));
        Self { closes_at, ..self }
    }

    /// When an access code is first accepted.
    pub(crate) const fn opens_at(self) -> OffsetDateTime {
        self.opens_at
    }

    /// When the last attempt may start.
    pub(crate) const fn closes_at(self) -> OffsetDateTime {
        self.closes_at
    }

    /// When the kernel completes every attempt still open, if ever.
    pub(crate) const fn ends_at(self) -> Option<OffsetDateTime> {
        self.ends_at
    }

    /// Whether an access code is accepted at `time`.
    pub(crate) fn is_open_at(self, time: OffsetDateTime) -> bool {
        (self.opens_at..self.closes_at).contains(&time)
    }
}

/// Times that do not make a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WindowError {
    /// `closes_at` is no later than `opens_at`.
    #[error("must be later than opens_at")]
    ClosesBeforeOpening,
    /// `ends_at` is earlier than `closes_at`.
    #[error("must be no earlier than closes_at")]
    EndsBeforeClosing,
}

impl WindowError {
    /// The member whose time is out of order.
    pub(super) const fn member(self) -> &'static str {
        match self {
            Self::ClosesBeforeOpening => "closes_at",
            Self::EndsBeforeClosing => "ends_at",
        }
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const OPENS_AT: OffsetDateTime = datetime!(2027-01-11 08:00 UTC);
    const CLOSES_AT: OffsetDateTime = datetime!(2027-01-11 12:00 UTC);

    #[test]
    fn a_window_closes_after_it_opens_and_ends_no_earlier_than_it_closes() {
        assert_eq!(
            Window::new(OPENS_AT, OPENS_AT - time::Duration::HOUR, None),
            Err(WindowError::ClosesBeforeOpening)
        );
        assert_eq!(
            Window::new(OPENS_AT, OPENS_AT, None),
            Err(WindowError::ClosesBeforeOpening)
        );
        assert_eq!(
            Window::new(
                OPENS_AT,
                CLOSES_AT,
                Some(CLOSES_AT - time::Duration::minutes(30))
            ),
            Err(WindowError::EndsBeforeClosing)
        );
        assert!(Window::new(OPENS_AT, CLOSES_AT, Some(CLOSES_AT)).is_ok());
    }

    #[test]
    fn an_outage_moves_the_hours_within_it_or_less_than_24_hours_after_it() {
        let hour = time::Duration::HOUR;
        let after = |opens_at, (closes_at, ends_at), began_at: OffsetDateTime| {
            let ended_at = began_at + 2 * hour;
            let window = Window::new(opens_at, closes_at, ends_at).expect("a window");
            let after = window.after(Outage { began_at, ended_at });
            assert_eq!(after.opens_at, opens_at);
            (
                after.closes_at - closes_at,
                after.ends_at.zip(ends_at).map(|(to, from)| to - from),
            )
        };
        let (none, second, whole) = (time::Duration::ZERO, time::Duration::SECOND, 2 * hour);
        let days_before = CLOSES_AT - 72 * hour;
        for (opens_at, began_at, by) in [
            (days_before, CLOSES_AT - 26 * hour, none),
            (days_before, CLOSES_AT - 26 * hour + second, whole),
            (days_before, CLOSES_AT - hour, whole),
            (days_before, CLOSES_AT, whole),
            (days_before, CLOSES_AT + second, none),
            // It opens as the outage ends, a second before, and an hour before.
            (OPENS_AT, OPENS_AT - 2 * hour, none),
            (OPENS_AT, OPENS_AT - 2 * hour + second, second),
            (OPENS_AT, OPENS_AT - hour, hour),
        ] {
            assert_eq!(
                after(opens_at, (CLOSES_AT, None), began_at),
                (by, None),
                "{began_at}"
            );
        }
        let ends_at = CLOSES_AT + hour;
        assert_eq!(
            after(OPENS_AT, (CLOSES_AT, Some(ends_at)), CLOSES_AT - hour),
            (whole, Some(whole))
        );
        assert_eq!(
            after(OPENS_AT, (CLOSES_AT, Some(ends_at)), ends_at),
            (none, Some(whole))
        );
        // An end that stays holds the hour at which it closes.
        let later = CLOSES_AT + 26 * hour;
        let far = Some(later + hour);
        assert_eq!(
            after(OPENS_AT, (later, far), CLOSES_AT + hour),
            (hour, Some(none))
        );
    }

    /// platform/invigilation#Suspension near the time everyone stops
    #[test]
    fn a_suspension_moves_the_end_of_admission_alone_and_holds_it_until_then() {
        let minute = time::Duration::MINUTE;
        let (soon, days) = (Some(CLOSES_AT + 30 * minute), CLOSES_AT + 72 * 60 * minute);
        for (closes_at, ends_at, began_after, held, moved) in [
            (CLOSES_AT, None, -15, 24 * 60, 35),
            // It closed as every attempt was suspended, and a minute before.
            (CLOSES_AT, None, 0, 24 * 60, 35),
            (CLOSES_AT, None, 1, 0, 0),
            (CLOSES_AT, soon, -15, 30, 30),
            (days, None, -15, 24 * 60, 0),
        ] {
            let window = Window::new(OPENS_AT, closes_at, ends_at).expect("a window");
            let began_at = CLOSES_AT + began_after * minute;
            let ended_at = began_at + 35 * minute;
            for (after, by) in [
                (window.held_since(began_at), held),
                (
                    window.after_suspension(Outage { began_at, ended_at }),
                    moved,
                ),
            ] {
                let expected = closes_at + by * minute;
                assert_eq!(
                    after,
                    Window {
                        closes_at: expected,
                        ..window
                    }
                );
            }
        }
    }
}
