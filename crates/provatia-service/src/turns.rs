//! The turns of those who wait for a connection of a pool.
//!
//! The driver's pool keeps an order of its own, but ends by one limit the
//! wait and what follows it, the answer of the connection or the opening of
//! another. Asked for more than it can give, it hands each connection to
//! somebody whose limit ends a moment later, and closes it then: it opens one
//! after another and serves nobody. Here everybody waits for a turn first, and
//! the pool has a connection for each turn.

use std::collections::BTreeMap;
use std::ptr;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout};

/// How long a request waits for its first connection once somebody has waited
/// at every moment for as long as anyone may. The instance is then asked for
/// more than it serves, and would serve no more by a longer wait, but each
/// later. Chosen, not measured.
const BRIEF_WAIT: Duration = Duration::from_millis(250);

/// The turns of each pool of which somebody holds or awaits one, by the
/// address of the pool's options, which its clones share.
static OF_EACH_POOL: Mutex<BTreeMap<usize, Weak<Turns>>> = Mutex::new(BTreeMap::new());

/// The turns of a pool, one for each of its connections.
#[derive(Debug)]
pub(crate) struct Turns {
    free: Semaphore,
    line: Mutex<Line>,
    /// The longest wait for one.
    limit: Duration,
}

/// How many wait, and since when somebody has at every moment.
#[derive(Debug, Default)]
struct Line {
    waiting: usize,
    since: Option<Instant>,
}

/// A turn, until it is dropped. One word, since every request holds it.
#[derive(Debug)]
pub(crate) struct Turn(Arc<Turns>);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.free.add_permits(1);
    }
}

impl Turns {
    /// Those of `pool`, each of which waits at most the pool's own limit.
    pub(crate) fn of(pool: &PgPool) -> Arc<Self> {
        let options = pool.options();
        let address = ptr::from_ref(options).addr();
        let mut of_each = OF_EACH_POOL.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(turns) = of_each.get(&address).and_then(Weak::upgrade) {
            return turns;
        }
        of_each.retain(|_, turns| turns.strong_count() > 0);
        let count = usize::try_from(options.get_max_connections()).unwrap_or(usize::MAX);
        let turns = Arc::new(Self::new(count, options.get_acquire_timeout()));
        of_each.insert(address, Arc::downgrade(&turns));
        turns
    }

    fn new(count: usize, limit: Duration) -> Self {
        Self {
            free: Semaphore::new(count.min(Semaphore::MAX_PERMITS)),
            line: Mutex::default(),
            limit,
        }
    }

    /// Waits for a turn until the limit, or, where `brief`, for
    /// [`BRIEF_WAIT`] alone once the line has stood for as long as the limit.
    ///
    /// # Errors
    ///
    /// Returns [`sqlx::Error::PoolTimedOut`] when none has come by then.
    pub(crate) async fn take(self: &Arc<Self>, brief: bool) -> Result<Turn, sqlx::Error> {
        let free = if let Ok(free) = self.free.try_acquire() {
            free
        } else {
            let waiting = Waiting::in_line(&self.line);
            let limit = if brief && waiting.since.elapsed() >= self.limit {
                BRIEF_WAIT.min(self.limit)
            } else {
                self.limit
            };
            timeout(limit, self.free.acquire())
                .await
                .map_err(|_| sqlx::Error::PoolTimedOut)?
                // The semaphore is never closed.
                .map_err(|_| sqlx::Error::PoolClosed)?
        };
        free.forget();
        Ok(Turn(Arc::clone(self)))
    }
}

/// Somebody who waits for a turn, until this is dropped.
struct Waiting<'a> {
    line: &'a Mutex<Line>,
    /// Since when somebody has waited at every moment.
    since: Instant,
}

impl<'a> Waiting<'a> {
    fn in_line(line: &'a Mutex<Line>) -> Self {
        let mut held = line.lock().unwrap_or_else(PoisonError::into_inner);
        held.waiting += 1;
        let since = *held.since.get_or_insert_with(Instant::now);
        drop(held);
        Self { line, since }
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.waiting -= 1;
        if line.waiting == 0 {
            line.since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::iter::repeat_n;

    use tokio::task::JoinSet;
    use tokio::time::{sleep, sleep_until};

    use super::*;
    use crate::DATABASE_CONNECT_TIMEOUT;

    /// How long a request holds its connection.
    const HELD: Duration = Duration::from_millis(20);

    /// What came of a request.
    struct Request {
        /// When it was sent, since the first.
        sent: Duration,
        waited: Duration,
        served: bool,
    }

    /// What comes of requests sent at `times`, since the first, to an instance
    /// of one connection.
    async fn send(times: impl Iterator<Item = Duration>) -> Vec<Request> {
        let turns = Arc::new(Turns::new(1, DATABASE_CONNECT_TIMEOUT));
        let began = Instant::now();
        let requests: JoinSet<Request> = times
            .map(|time| {
                let turns = Arc::clone(&turns);
                async move {
                    let sent = began + time;
                    sleep_until(sent).await;
                    let turn = turns.take(true).await;
                    let waited = sent.elapsed();
                    if turn.is_ok() {
                        sleep(HELD).await;
                    }
                    Request {
                        sent: time,
                        waited,
                        served: turn.is_ok(),
                    }
                }
            })
            .collect();
        requests.join_all().await
    }

    /// services/operations#Twice as many requests as an instance serves
    #[tokio::test(start_paused = true)]
    async fn of_twice_as_many_requests_as_it_serves_an_instance_serves_as_many_as_ever_and_soon() {
        let requests = send((0..6_000).map(|number| HELD / 2 * number)).await;

        let minute = Duration::from_secs(60);
        let served = requests
            .iter()
            .filter(|request| request.served && request.sent + request.waited < minute);
        assert_eq!(served.count(), 3_000, "one after another");
        let settled = requests
            .iter()
            .filter(|request| request.sent > 2 * DATABASE_CONNECT_TIMEOUT);
        let longest = settled.max_by_key(|request| request.waited);
        let longest = longest.expect("some are sent later");
        assert_eq!((longest.waited, longest.served), (BRIEF_WAIT, false));
    }

    /// services/operations#Four hundred requests at once
    #[tokio::test(start_paused = true)]
    async fn every_request_of_a_burst_is_served_in_its_turn_and_of_the_next_too() {
        let bursts = [0, 12].map(Duration::from_secs);

        let requests = send(bursts.into_iter().flat_map(|time| repeat_n(time, 400))).await;

        assert!(requests.iter().all(|request| request.served));
        let longest = requests.iter().map(|request| request.waited).max();
        assert_eq!(longest, Some(HELD * 399));
    }
}
