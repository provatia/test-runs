//! The turns of work that takes much of a CPU or much memory, of which an
//! instance does so many at once, however many requests ask for it, and of
//! those one organisation may take only some.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use tokio::sync::{AcquireError, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

use crate::id::OrganizationId;

/// How long a request waits for its turn, as long as for a connection to the
/// database or a lock, and then asks its client to wait. Chosen, not
/// measured.
pub(crate) const TURN_WAIT: Duration = Duration::from_secs(10);

/// One of `turns`, or none when none was free within [`TURN_WAIT`].
pub(crate) async fn turn(turns: &Arc<Semaphore>) -> Option<OwnedSemaphorePermit> {
    let taken = timeout(TURN_WAIT, Arc::clone(turns).acquire_owned()).await;
    // The semaphore is never closed.
    taken.ok()?.ok()
}

/// Turns that an instance shares out among organisations.
#[derive(Debug)]
pub(crate) struct SharedTurns {
    /// Those of the instance.
    all: Arc<Semaphore>,
    /// How many of them one organisation takes at once.
    of_one: usize,
    /// Those of each organisation that has a request at work or waiting.
    of_each: Mutex<HashMap<OrganizationId, Weak<Semaphore>>>,
}

/// A turn of [`SharedTurns`], until it is dropped.
#[derive(Debug)]
pub(crate) struct SharedTurn {
    _of_organization: OwnedSemaphorePermit,
    _of_instance: OwnedSemaphorePermit,
}

impl SharedTurns {
    /// `all` turns, of which one organisation takes `of_one` at once.
    pub(crate) fn new(all: usize, of_one: usize) -> Self {
        Self {
            all: Arc::new(Semaphore::new(all)),
            of_one,
            of_each: Mutex::default(),
        }
    }

    /// A turn of `organization`, or none when none was free within
    /// [`TURN_WAIT`]. A request waits for one of its organisation's first, so
    /// that however many an organisation sends, no more than its turns stand
    /// in the line for the instance's.
    pub(crate) async fn turn(&self, organization: OrganizationId) -> Option<SharedTurn> {
        let own = self.of(organization);
        let taken = timeout(TURN_WAIT, async {
            Ok::<_, AcquireError>(SharedTurn {
                _of_organization: own.acquire_owned().await?,
                _of_instance: Arc::clone(&self.all).acquire_owned().await?,
            })
        });
        // The semaphores are never closed.
        taken.await.ok()?.ok()
    }

    /// The turns of `organization`, which last while a request holds or
    /// awaits one.
    fn of(&self, organization: OrganizationId) -> Arc<Semaphore> {
        let mut of_each = self.of_each.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = of_each.get(&organization).and_then(Weak::upgrade) {
            return own;
        }
        of_each.retain(|_, own| own.strong_count() > 0);
        let own = Arc::new(Semaphore::new(self.of_one));
        of_each.insert(organization, Arc::downgrade(&own));
        own
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::{Instant, sleep};
    use uuid::Uuid;

    use super::*;

    fn organization(number: u128) -> OrganizationId {
        OrganizationId::from(Uuid::from_u128(number))
    }

    /// Two organisations send 100 readings each, of a second, and a third
    /// sends one once they are in line: it waits for the turn of one that
    /// works, and of one in line for each busy organisation.
    ///
    /// platform/results#A third organisation beside two busy ones
    #[tokio::test(start_paused = true)]
    async fn an_organisation_waits_behind_few_however_many_readings_others_send() {
        let turns = Arc::new(SharedTurns::new(3, 2));
        let read = |number: u128| {
            let turns = Arc::clone(&turns);
            tokio::spawn(async move {
                let turn = turns.turn(organization(number)).await;
                sleep(Duration::from_secs(1)).await;
                turn.is_some()
            })
        };
        for number in (0..200).map(|sent| sent % 2) {
            drop(read(number));
        }
        sleep(Duration::from_millis(500)).await;

        let sent = Instant::now();
        assert!(read(2).await.expect("the reading ends"));

        assert_eq!(sent.elapsed(), Duration::from_millis(1_500));
    }

    #[tokio::test(start_paused = true)]
    async fn a_turn_that_is_not_free_within_ten_seconds_is_not_waited_for_longer() {
        let turns = SharedTurns::new(3, 1);
        let held = turns.turn(organization(1)).await.expect("a turn");
        let sent = Instant::now();
        assert!(turns.turn(organization(1)).await.is_none());
        assert_eq!(sent.elapsed(), TURN_WAIT);
        drop(held);
        assert!(turns.turn(organization(1)).await.is_some());
    }

    #[tokio::test]
    async fn an_organisation_without_a_request_leaves_nothing_behind() {
        let turns = SharedTurns::new(3, 2);
        for number in 0..1_000 {
            assert!(turns.turn(organization(number)).await.is_some());
        }
        assert_eq!(turns.of_each.lock().expect("no panic").len(), 1);
    }
}
