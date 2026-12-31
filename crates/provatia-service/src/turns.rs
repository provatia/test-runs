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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::http::header::RETRY_AFTER;
use axum::middleware::Next;
use axum::response::Response;
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout};

/// How long a request waits for its first connection once somebody has waited
/// at every moment for as long as anyone may. The instance is then asked for
/// more than it serves, and would serve no more by a longer wait, but each
/// later. Chosen, not measured.
const BRIEF_WAIT: Duration = Duration::from_millis(250);

/// The seconds that one refused while a line stands is asked to wait, at least
/// and at most: thousands who come again after a second leave an instance no
/// processor to serve anybody with, and after 20 to 35 a slow one served a
/// third fewer, as measured. An attempt controller heeds no more than a minute.
const LATER: (u64, u64) = (30, 60);

/// The shortest time that one refused while a line stands is asked to wait.
pub const LEAST_LATER: Duration = Duration::from_secs(LATER.0);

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

    /// Whether somebody has waited at every moment for as long as anyone may.
    fn has_standing_line(&self) -> bool {
        let line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.since
            .is_some_and(|since| since.elapsed() >= self.limit)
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

/// The middleware of endpoints that a crowd asks: whom `next` refuses with 503
/// while a line for connections stands is asked to come again later, each a
/// second after the one before, so that they do not come back at once.
pub async fn spread_repeats(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    if response.status() == StatusCode::SERVICE_UNAVAILABLE && is_overrun() {
        response
            .headers_mut()
            .insert(RETRY_AFTER, next_later().into());
    }
    response
}

/// The seconds that the next one refused while a line stands is asked to wait.
fn next_later() -> u64 {
    static REFUSED: AtomicU64 = AtomicU64::new(0);
    let (least, most) = LATER;
    least + REFUSED.fetch_add(1, Ordering::Relaxed) % (most - least + 1)
}

/// Whether a line stands for the connections of one of the instance's pools.
fn is_overrun() -> bool {
    let of_each = OF_EACH_POOL.lock().unwrap_or_else(PoisonError::into_inner);
    of_each
        .values()
        .filter_map(Weak::upgrade)
        .any(|turns| turns.has_standing_line())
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
    use crate::outages::{LONGEST_GAP, NOTE_INTERVAL};

    /// How long a request holds its connection.
    const HELD: Duration = Duration::from_millis(20);

    /// What came of a request.
    struct Request {
        /// When it was sent, since the first.
        sent: Duration,
        waited: Duration,
        served: bool,
    }

    /// The turns of an instance of one connection.
    fn of_one_connection() -> Arc<Turns> {
        Arc::new(Turns::new(1, DATABASE_CONNECT_TIMEOUT))
    }

    /// What comes of requests sent at `times`, since the first, that wait for
    /// one of `turns`.
    async fn send(turns: &Arc<Turns>, times: impl Iterator<Item = Duration>) -> Vec<Request> {
        let began = Instant::now();
        let requests: JoinSet<Request> = times
            .map(|time| {
                let turns = Arc::clone(turns);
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
        let turns = of_one_connection();
        let requests = send(&turns, (0..6_000).map(|number| HELD / 2 * number)).await;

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

    /// kernel/outages#Instance asked for more than it serves
    #[tokio::test(start_paused = true)]
    async fn an_instance_asked_for_twice_as_much_as_it_serves_notes_in_time_that_it_serves() {
        let turns = of_one_connection();
        let mut asking = Box::pin(send(&turns, (0..6_000).map(|number| HELD / 2 * number)));
        let mut longest = Duration::ZERO;
        let mut noted = Instant::now();
        loop {
            tokio::select! {
                _ = &mut asking => break,
                () = sleep_until(noted + NOTE_INTERVAL) => {}
            }
            drop(
                turns
                    .take(false)
                    .await
                    .expect("a turn comes within the limit"),
            );
            longest = longest.max(noted.elapsed());
            noted = Instant::now();
        }
        assert!(longest < LONGEST_GAP, "{longest:?} between two notes");
    }

    /// kernel/candidate-session#Refused one after another
    #[tokio::test(start_paused = true)]
    async fn a_line_stands_once_somebody_has_waited_at_every_moment_for_as_long_as_anyone_may() {
        let turns = of_one_connection();
        let held = turns.take(true).await.expect("the turn");
        let line: JoinSet<_> = (0..2)
            .map(|number| {
                let turns = Arc::clone(&turns);
                async move {
                    sleep(DATABASE_CONNECT_TIMEOUT / 2 * number).await;
                    turns.take(false).await.is_ok()
                }
            })
            .collect();

        sleep(DATABASE_CONNECT_TIMEOUT / 2).await;
        assert!(!turns.has_standing_line(), "the line is young");
        sleep(DATABASE_CONNECT_TIMEOUT * 3 / 4).await;
        assert!(turns.has_standing_line(), "the second still waits");
        drop(held);
        line.join_all().await;
        assert!(!turns.has_standing_line(), "nobody waits");
    }

    /// kernel/candidate-session#Refused one after another
    #[test]
    fn each_one_refused_is_asked_to_come_again_at_a_second_of_its_own() {
        let mut later: Vec<u64> = (0..31).map(|_| next_later()).collect();

        later.sort_unstable();
        assert_eq!(later, Vec::from_iter(30..=60));
    }

    /// services/operations#Four hundred requests at once
    #[tokio::test(start_paused = true)]
    async fn every_request_of_a_burst_is_served_in_its_turn_and_of_the_next_too() {
        let bursts = [0, 12].map(Duration::from_secs);

        let requests = send(
            &of_one_connection(),
            bursts.into_iter().flat_map(|time| repeat_n(time, 400)),
        )
        .await;

        assert!(requests.iter().all(|request| request.served));
        let longest = requests.iter().map(|request| request.waited).max();
        assert_eq!(longest, Some(HELD * 399));
    }
}
