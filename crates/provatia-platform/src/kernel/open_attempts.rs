//! The open attempts of a delivery, read from the kernel's list a page at a
//! time, and the reading of them that the requests observing an examination
//! share: a screen of each invigilator asks every few seconds for each page
//! of the entries.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use provatia_kernel_client::{
    Attempt, AttemptId, AttemptQuery, AttemptState, Client, DeliveryId, RequestError,
};

/// How long a reading answers the requests that follow it. A screen that reads
/// again 2 seconds after it has read shows a change within the 5 seconds
/// `specs/platform/staff-interface/invigilation` "Invigilation follows the
/// examination" allows. Chosen, not measured.
const READING_LIFETIME: Duration = Duration::from_secs(2);

/// The open attempts of a delivery, by identifier.
pub type Attempts = Arc<BTreeMap<AttemptId, Attempt>>;

/// The last reading of a delivery's open attempts and when it ended, locked
/// while it is read, so that the requests that ask meanwhile wait for it.
type Reading = Arc<tokio::sync::Mutex<Option<(Instant, Attempts)>>>;

/// The readings of an instance, one for each delivery observed within the
/// last 2 seconds.
#[derive(Debug, Default)]
pub struct Readings(Mutex<BTreeMap<DeliveryId, Reading>>);

impl Readings {
    /// The open attempts of `delivery`, as the kernel held them at most 2
    /// seconds ago: those of the last reading, or read now with `client`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of a request to it.
    pub async fn read(
        &self,
        client: &Client,
        delivery: &DeliveryId,
    ) -> Result<Attempts, RequestError> {
        let reading = self.of(delivery);
        let mut last = reading.lock().await;
        if let Some((read_at, attempts)) = last.as_ref()
            && read_at.elapsed() < READING_LIFETIME
        {
            return Ok(Arc::clone(attempts));
        }
        let attempts: Attempts = Arc::new(list(client, delivery).await?);
        *last = Some((Instant::now(), Arc::clone(&attempts)));
        Ok(attempts)
    }

    /// Forgets the reading of `delivery`, an attempt of which a request of
    /// this instance has changed, so that the next request shows the change.
    /// A reading under way answers those that wait for it, and no other.
    pub fn forget(&self, delivery: &DeliveryId) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(delivery);
    }

    /// The reading of `delivery`, with those no request uses and whose time
    /// is over dropped.
    fn of(&self, delivery: &DeliveryId) -> Reading {
        let mut readings = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        readings.retain(|_, reading| {
            // One locked is being read.
            reading.try_lock().is_ok_and(|last| {
                last.as_ref()
                    .is_some_and(|(read_at, _)| read_at.elapsed() < READING_LIFETIME)
            }) || Arc::strong_count(reading) > 1
        });
        Arc::clone(readings.entry(delivery.clone()).or_default())
    }
}

/// The open attempts of `delivery`, those in progress and those suspended, by
/// identifier, read with `client`. The kernel lists the two apart, so that one
/// suspended or resumed while they are read may be missing.
async fn list(
    client: &Client,
    delivery: &DeliveryId,
) -> Result<BTreeMap<AttemptId, Attempt>, RequestError> {
    let (in_progress, suspended) = tokio::try_join!(
        list_in_state(client, delivery, AttemptState::InProgress),
        list_in_state(client, delivery, AttemptState::Suspended),
    )?;
    Ok(in_progress
        .into_iter()
        .chain(suspended)
        .map(|attempt| (attempt.id.clone(), attempt))
        .collect())
}

/// The identifiers of the open attempts of `delivery`, read with `client`,
/// for a close, which may miss none. Those suspended are read before and after
/// the others: one in progress at first, and suspended before it was listed
/// so, is among the last.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn list_to_close(
    client: &Client,
    delivery: &DeliveryId,
) -> Result<BTreeSet<AttemptId>, RequestError> {
    let mut open = BTreeSet::new();
    for state in [
        AttemptState::Suspended,
        AttemptState::InProgress,
        AttemptState::Suspended,
    ] {
        let listed = list_in_state(client, delivery, state).await?;
        open.extend(listed.into_iter().map(|attempt| attempt.id));
    }
    Ok(open)
}

/// The identifiers of the attempts of `delivery` suspended for another
/// reason than a break of their candidate, read with `client`.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub async fn list_to_resume(
    client: &Client,
    delivery: &DeliveryId,
) -> Result<BTreeSet<AttemptId>, RequestError> {
    let suspended = list_in_state(client, delivery, AttemptState::Suspended).await?;
    Ok(suspended
        .into_iter()
        .filter(|attempt| attempt.current_break.is_none())
        .map(|attempt| attempt.id)
        .collect())
}

/// The attempts of `delivery` in `state`, every page of them.
async fn list_in_state(
    client: &Client,
    delivery: &DeliveryId,
    state: AttemptState,
) -> Result<Vec<Attempt>, RequestError> {
    let mut attempts = Vec::new();
    let mut cursor = None;
    loop {
        let query = AttemptQuery {
            candidate: None,
            state: Some(state),
            cursor: cursor.as_ref(),
        };
        let page = client.list_attempts(delivery, &query).await?;
        attempts.extend(page.data);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(attempts);
        }
    }
}
