//! Reading the RFC 3339 timestamps of fixtures.

use provatia_qti_runtime::Timestamp;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Reads an RFC 3339 date-time with an offset, to the millisecond, which is
/// the precision of the runtime's timestamps.
#[must_use]
pub fn parse_timestamp(text: &str) -> Option<Timestamp> {
    let at = OffsetDateTime::parse(text, &Rfc3339).ok()?;
    Timestamp::from_unix_nanoseconds(at.unix_timestamp_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_offsets_and_fractions_are_read() {
        assert_eq!(
            parse_timestamp("1970-01-01T00:00:00Z"),
            Some(Timestamp::from_unix_milliseconds(0))
        );
        assert_eq!(
            parse_timestamp("2026-01-05T09:00:00Z"),
            Some(Timestamp::from_unix_milliseconds(1_767_603_600_000))
        );
        assert_eq!(
            parse_timestamp("2026-01-05T16:00:00+07:00"),
            parse_timestamp("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            parse_timestamp("2026-01-05T09:00:00.25Z"),
            Some(Timestamp::from_unix_milliseconds(1_767_603_600_250))
        );
        assert_eq!(
            parse_timestamp("2024-02-29T00:00:00Z"),
            Some(Timestamp::from_unix_milliseconds(1_709_164_800_000))
        );
    }

    #[test]
    fn dates_that_do_not_exist_are_not_read() {
        for text in [
            "2026-13-05T09:00:00Z",
            "2026-02-31T09:00:00Z",
            "2025-02-29T00:00:00Z",
            "2026-01-05T24:00:00Z",
            "2026-01-05T09:00:00",
            "yesterday",
        ] {
            assert_eq!(parse_timestamp(text), None, "{text}");
        }
    }
}
