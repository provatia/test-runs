//! The two forms in which the kernel holds a time: as the database returns
//! it, and as the runtime counts it.

use provatia_qti_runtime::Timestamp;
use time::OffsetDateTime;

/// The time `at`, as the runtime counts time: milliseconds since the Unix
/// epoch.
pub(crate) fn timestamp(at: OffsetDateTime) -> Timestamp {
    Timestamp::from_unix_nanoseconds(at.unix_timestamp_nanos())
        .expect("an OffsetDateTime is within 9999 years of year 0, whose milliseconds fit an i64")
}

/// The time the runtime counts as `at`, which falls after the Unix epoch, or
/// `None` past the end of the year 9999, the latest an `OffsetDateTime`
/// holds without the `time` crate's `large-dates` feature: a moment the
/// kernel's clock never reaches.
pub(crate) fn moment(at: Timestamp) -> Option<OffsetDateTime> {
    let since_epoch = at.since(Timestamp::from_unix_milliseconds(0));
    OffsetDateTime::UNIX_EPOCH.checked_add(since_epoch.try_into().ok()?)
}
