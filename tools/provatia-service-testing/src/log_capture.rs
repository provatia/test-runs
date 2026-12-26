//! The log records a test reads from a binary served in its process.

use std::pin::pin;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use provatia_service::log::capture::{self, Records};
use serde_json::Value;

/// How long [`LogCapture::record`] waits for a record.
const RECORD_DEADLINE: Duration = Duration::from_secs(10);

/// The log records written in the test's process while it lives. Tests run
/// side by side in one process, so a test reads the records that a field,
/// such as the issuer of its own learning platform, marks as its own.
#[derive(Debug)]
pub struct LogCapture {
    records: Arc<Records>,
}

impl LogCapture {
    /// Starts keeping the records written.
    #[must_use]
    pub fn start() -> Self {
        Self {
            records: capture::start(),
        }
    }

    /// The records kept so far that `matching` accepts, in the order they
    /// were written.
    #[must_use]
    pub fn records(&self, matching: impl Fn(&Value) -> bool) -> Vec<Value> {
        self.records
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|record| matching(record))
            .cloned()
            .collect()
    }

    /// The first record that `matching` accepts, once it is written, within
    /// 10 seconds.
    ///
    /// # Panics
    ///
    /// Panics if no such record is written by the deadline.
    pub async fn record(&self, matching: impl Fn(&Value) -> bool) -> Value {
        let written = async {
            loop {
                let mut next = pin!(self.records.written.notified());
                next.as_mut().enable();
                if let Some(record) = self.records(&matching).into_iter().next() {
                    return record;
                }
                next.await;
            }
        };
        tokio::time::timeout(RECORD_DEADLINE, written)
            .await
            .unwrap_or_else(|_| panic!("the record is written within {RECORD_DEADLINE:?}"))
    }
}
