//! The window of an examination: from when an access code is accepted, after
//! when no attempt starts, and when the kernel completes every attempt still
//! open.

use provatia_service::outages::Outage;
use serde::Serialize;
use thiserror::Error;
use time::OffsetDateTime;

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
        let closes_at = moved(self.closes_at);
        let ends_at = self.ends_at.map(moved);
        Self {
            closes_at: ends_at.map_or(closes_at, |ends_at| closes_at.min(ends_at)),
            ends_at,
            ..self
        }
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
}
