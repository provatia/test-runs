//! Timestamps the caller supplies with every input.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// A point in time, in milliseconds since the Unix epoch, as the serialised
/// form writes it. The runtime reads no clock: every duration it computes
/// comes from the timestamps its caller supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(i64);

impl Timestamp {
    /// The time `milliseconds` after the Unix epoch.
    #[must_use]
    pub const fn from_unix_milliseconds(milliseconds: i64) -> Self {
        Self(milliseconds)
    }

    /// The time `nanoseconds` after the Unix epoch, rounded down to the
    /// millisecond, or `None` when it is outside the range of a timestamp.
    #[must_use]
    pub fn from_unix_nanoseconds(nanoseconds: i128) -> Option<Self> {
        i64::try_from(nanoseconds.div_euclid(1_000_000))
            .ok()
            .map(Self)
    }

    /// The time from `earlier` to `self`, or zero if `earlier` is later.
    ///
    /// ```
    /// use std::time::Duration;
    /// use provatia_qti_runtime::Timestamp;
    ///
    /// let start = Timestamp::from_unix_milliseconds(1_000);
    /// let end = Timestamp::from_unix_milliseconds(2_500);
    /// assert_eq!(end.since(start), Duration::from_millis(1_500));
    /// assert_eq!(start.since(end), Duration::ZERO);
    /// ```
    #[must_use]
    pub fn since(self, earlier: Timestamp) -> Duration {
        Duration::from_millis(u64::try_from(self.0.saturating_sub(earlier.0)).unwrap_or(0))
    }

    /// The time `duration` after this one, to the millisecond, or the
    /// latest time a timestamp holds when that is earlier.
    pub(crate) fn after(self, duration: Duration) -> Timestamp {
        let milliseconds = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        Self(self.0.saturating_add(milliseconds))
    }

    /// The time as an RFC 3339 date-time in UTC, with the milliseconds
    /// where there are any, or `None` for a time outside the years 0000 to
    /// 9999, which RFC 3339 writes.
    pub(crate) fn to_rfc3339(self) -> Option<String> {
        let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(self.0) * 1_000_000).ok()?;
        at.format(&Rfc3339).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_in_utc_up_to_the_year_9999() {
        let written = |at| Timestamp::from_unix_milliseconds(at).to_rfc3339();
        assert_eq!(
            written(1_767_603_600_000).as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(written(-1).as_deref(), Some("1969-12-31T23:59:59.999Z"));
        assert_eq!(written(253_402_300_800_000), None, "the year 10000");
    }

    #[test]
    fn nanoseconds_before_the_epoch_round_down_to_the_earlier_millisecond() {
        assert_eq!(
            Timestamp::from_unix_nanoseconds(-1_500_000),
            Some(Timestamp::from_unix_milliseconds(-2))
        );
    }

    #[test]
    fn nanoseconds_outside_the_range_of_a_timestamp_give_none() {
        let last = i128::from(i64::MAX) * 1_000_000;
        assert_eq!(
            Timestamp::from_unix_nanoseconds(last + 999_999),
            Some(Timestamp::from_unix_milliseconds(i64::MAX))
        );
        assert_eq!(Timestamp::from_unix_nanoseconds(last + 1_000_000), None);
        assert_eq!(
            Timestamp::from_unix_nanoseconds(i128::from(i64::MIN) * 1_000_000 - 1),
            None
        );
    }
}
