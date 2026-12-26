//! The learning platform's clock, which a test moves forward instead of
//! waiting.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use provatia_service_testing::seconds_since_epoch;

/// The system's time plus every advance a test has made, in whole seconds
/// since the Unix epoch.
#[derive(Debug, Default)]
pub struct Clock {
    advanced_seconds: AtomicU64,
}

impl Clock {
    /// Moves the clock forward by `by`, in whole seconds.
    pub fn advance(&self, by: Duration) {
        self.advanced_seconds
            .fetch_add(by.as_secs(), Ordering::Relaxed);
    }

    /// The clock's time in whole seconds since the Unix epoch.
    ///
    /// # Panics
    ///
    /// Panics if the system clock is before the epoch.
    #[must_use]
    pub fn seconds_since_epoch(&self) -> u64 {
        seconds_since_epoch() + self.advanced_seconds.load(Ordering::Relaxed)
    }
}
