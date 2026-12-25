//! The current time in the form of JSON Web Token claims.

use std::time::{SystemTime, UNIX_EPOCH};

/// The current time in whole seconds since the Unix epoch, the form of the
/// `iat` and `exp` claims (RFC 7519, section 2).
///
/// # Panics
///
/// Panics if the system clock is before the epoch.
#[must_use]
pub fn seconds_since_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("a time after the epoch")
        .as_secs()
}
