//! The window of an examination: from when an access code is accepted, after
//! when no attempt starts, and when the kernel completes every attempt still
//! open.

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
}
