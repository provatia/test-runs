//! Waking requests that wait for a change committed on a database.
//!
//! A service names what a request waits for by a [`Subject`], which a
//! notification on one of its channels names with a payload. The service
//! collects the subjects of its committed changes in an [`Outbox`], which
//! sends them in one statement every few milliseconds on a connection of its
//! own: PostgreSQL serialises the commits of transactions that notify, so
//! notifying in each change's own transaction would make every change wait for
//! the others' commits.
//!
//! Each instance [listens](listen) on the database, on a connection outside
//! the pool the requests use, and wakes the requests waiting for the subjects
//! notified; a waiting request holds no database connection. It serves only
//! once that connection listens, and when the connection is lost, or stops
//! answering, it wakes every waiting request once a new one listens: a change
//! notified in between was missed, and each request reads its state again. The
//! tables stay the source of truth: a notification lost before it is sent
//! delays a response until its wait elapses, and loses nothing.

use std::collections::{BTreeSet, HashMap};
use std::convert::Infallible;
use std::fmt;
use std::hash::Hash;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use serde_json::json;
use sqlx::postgres::{PgConnectOptions, PgListener};
use sqlx::{Connection, PgConnection, PgPool};
use tokio::sync::futures::Notified;
use tokio::sync::{Notify, mpsc, oneshot};

use crate::database::{DATABASE_CONNECT_TIMEOUT, pool_options, within};
use crate::{Background, log};

/// How long an outbox gathers notifications before it sends them.
const BATCH_GATHERING: Duration = Duration::from_millis(5);

/// How long the statement that sends a batch may take. A peer that vanished
/// without closing the outbox's connection answers nothing, as it does a
/// listener's probe, so the statement is bounded as a probe is, and the batch
/// is sent once more on a new connection. Since each batch takes every commit
/// received meanwhile, the commits waiting in an outbox are those of at most
/// twice this time and of opening a connection, each 10 s.
const SENDING_ANSWER: Duration = DATABASE_CONNECT_TIMEOUT;

/// How long a listener waits to connect again after its connection failed.
const RECONNECTION_DELAY: Duration = Duration::from_secs(1);

/// How a listener checks that its connection answers. A peer that vanishes
/// without closing the connection sends no error, and sqlx sets no TCP
/// keepalive on its sockets (`sqlx-core` 0.9.1, `src/net/socket/mod.rs`,
/// which sets only `TCP_NODELAY`), so only a statement finds it: one every
/// 15 s without a notification finds such a connection within 25 s, less
/// than a waiting request's wait of up to 55 s, so that a missed change
/// wakes it before its wait elapses. The statement may take as long as
/// opening a connection, since the probe of a lost connection opens a new
/// one.
const PROBING: Probing = Probing {
    idle: Duration::from_secs(15),
    answer: DATABASE_CONNECT_TIMEOUT,
};

/// What a waiting request waits for a change to, and a notification names:
/// a subject is notified on its channel, with a payload that names it there.
pub trait Subject: Copy + Ord + Hash + fmt::Debug + Send + Sync + 'static {
    /// The channel a change to the subject is notified on.
    fn channel(self) -> &'static str;

    /// The payload that names the subject on its channel.
    fn payload(self) -> String;

    /// The subject a notification on `channel` with `payload` names, if it
    /// names one.
    fn from_notification(channel: &str, payload: &str) -> Option<Self>;
}

/// The requests waiting for changes committed on one database, by subject,
/// and whether the instance has stopped their waits.
#[derive(Debug)]
pub struct Waiting<S> {
    subjects: Mutex<HashMap<S, Weak<Notify>>>,
    stopped: AtomicBool,
}

impl<S: Subject> Waiting<S> {
    /// A waiter for changes to `subject`. A change notified after this call
    /// completes the futures [`Waiter::next_change`] returns.
    pub fn wait_for(&self, subject: S) -> Waiter<'_, S> {
        let mut waiting = self.subjects.lock().unwrap_or_else(PoisonError::into_inner);
        let notify = waiting
            .get(&subject)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                let notify = Arc::new(Notify::new());
                waiting.insert(subject, Arc::downgrade(&notify));
                notify
            });
        Waiter {
            waiting: self,
            subject,
            notify,
        }
    }

    /// Stops every wait, as when the instance stops serving: each waiter
    /// is woken, and from then on [`Waiter::stopped`] says that it is to
    /// return what it reads instead of waiting.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake_all();
    }

    fn wake(&self, subject: S) {
        let waiting = self.subjects.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(notify) = waiting.get(&subject).and_then(Weak::upgrade) {
            notify.notify_waiters();
        }
    }

    /// Wakes the waiters of every subject, so that each reads its state
    /// again.
    fn wake_all(&self) {
        let waiting = self.subjects.lock().unwrap_or_else(PoisonError::into_inner);
        for notify in waiting.values().filter_map(Weak::upgrade) {
            notify.notify_waiters();
        }
    }
}

impl<S> Default for Waiting<S> {
    fn default() -> Self {
        Self {
            subjects: Mutex::new(HashMap::new()),
            stopped: AtomicBool::new(false),
        }
    }
}

/// A request's interest in changes to one subject. Its entry is removed
/// when its last waiter is dropped.
#[derive(Debug)]
pub struct Waiter<'w, S: Subject> {
    waiting: &'w Waiting<S>,
    subject: S,
    notify: Arc<Notify>,
}

impl<S: Subject> Waiter<'_, S> {
    /// A future that completes at the first change to the subject notified
    /// after this call, whether or not it is polled before the change. A
    /// request calls it before reading the state it waits on, so a change
    /// committed between the read and the wait still wakes it.
    pub fn next_change(&self) -> Pin<Box<Notified<'_>>> {
        let mut change = Box::pin(self.notify.notified());
        change.as_mut().enable();
        change
    }

    /// Whether the instance has stopped every wait, after which a request
    /// returns the state it reads, as when its wait elapses. A request
    /// asks after taking [`Waiter::next_change`] and reading its state, so
    /// that a stop between the two wakes it.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.waiting.stopped.load(Ordering::SeqCst)
    }
}

impl<S: Subject> Drop for Waiter<'_, S> {
    fn drop(&mut self) {
        let mut waiting = self
            .waiting
            .subjects
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Given up under the lock, so that of two dropped at once the second
        // finds none left.
        drop(std::mem::take(&mut self.notify));
        if waiting
            .get(&self.subject)
            .is_some_and(|notify| notify.strong_count() == 0)
        {
            waiting.remove(&self.subject);
        }
    }
}

/// Listens on `channels` of `pool`'s database, waking the waiters of
/// `waiting`, and returns once its connection listens, so that every change
/// notified after it returns wakes its waiters.
///
/// # Errors
///
/// Returns the database's error when the listening connection cannot be
/// opened or cannot listen.
pub async fn listen<S: Subject>(
    pool: &PgPool,
    channels: &'static [&'static str],
    waiting: Arc<Waiting<S>>,
) -> Result<Background, sqlx::Error> {
    let connection = open_listener(pool, channels).await?;
    let listening = keep_listening(pool.clone(), channels, connection, waiting);
    Ok(Background::start(listening))
}

/// The notifications of the changes committed on one database, sent in
/// batches by a task that holds a connection of its own, so that sending
/// waits for no connection of the pool the requests use.
#[derive(Debug)]
pub struct Outbox<S>(mpsc::UnboundedSender<Message<S>>);

impl<S: Subject> Outbox<S> {
    /// Connects to `pool`'s database and starts the task that sends the
    /// outbox's notifications, which ends when the last copy of the outbox
    /// is dropped.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the connection cannot be opened.
    pub async fn open(pool: &PgPool) -> Result<Self, sqlx::Error> {
        let options = PgConnectOptions::clone(&pool.connect_options());
        let connection = connect_alone(&options).await?;
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(send_batches(options, connection, receiver));
        Ok(Self(sender))
    }

    /// Notifies a change to each of `subjects`, the subjects of one commit,
    /// in the same batch.
    pub fn send(&self, subjects: Vec<S>) {
        if !subjects.is_empty() {
            // The task receives for as long as an outbox exists; it ends
            // earlier only with the runtime, and the waiting requests with it.
            let _ = self.0.send(Message::Commit(subjects));
        }
    }

    /// Waits until the notifications of every commit sent to the outbox
    /// before have been sent, or have failed, which is logged; a process
    /// that ends once it has committed, as a command does, sends them all.
    pub async fn flushed(&self) {
        let (sender, receiver) = oneshot::channel();
        // As in `send`; a task that has ended sends nothing more anyway.
        if self.0.send(Message::Flush(sender)).is_ok() {
            let _ = receiver.await;
        }
    }
}

impl<S> Clone for Outbox<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// What an outbox's task receives.
#[derive(Debug)]
enum Message<S> {
    /// The subjects of one commit, to notify.
    Commit(Vec<S>),
    /// A sender to answer once what was received before has been sent.
    Flush(oneshot::Sender<()>),
}

/// When a listener checks that its connection answers: after `idle` without
/// a notification, with a statement that must answer within `answer`.
#[derive(Debug, Clone, Copy)]
struct Probing {
    idle: Duration,
    answer: Duration,
}

/// A connection to `pool`'s database that listens on `channels`.
///
/// The connection is held for as long as it listens, so it comes from a
/// pool of one connection of its own, as `PgListener::connect` does, and
/// every connection of `pool` stays free for requests. A lost connection is
/// replaced by the statement that follows its loss, as [`wake_waiters`]
/// describes, so that the time a replacement takes is bounded.
async fn open_listener(
    pool: &PgPool,
    channels: &'static [&'static str],
) -> Result<PgListener, sqlx::Error> {
    let own = pool_options()
        .max_connections(1)
        .connect_with(PgConnectOptions::clone(&pool.connect_options()))
        .await?;
    let mut connection = PgListener::connect_with(&own).await?;
    connection.eager_reconnect(false);
    begin_listening(&mut connection, channels, PROBING.answer).await?;
    Ok(connection)
}

/// Has `connection` listen on `channels`, which the server must answer within
/// `answer`, as it must a probe.
async fn begin_listening(
    connection: &mut PgListener,
    channels: &[&str],
    answer: Duration,
) -> Result<(), sqlx::Error> {
    // Kept on the heap, or the start of a service would hold it twice.
    let listening = Box::pin(connection.listen_all(channels.iter().copied()));
    within(answer, listening).await
}

/// Wakes the waiters of each subject notified on `connection` until
/// aborted. When listening fails, the failure is logged and a new
/// connection opened after `RECONNECTION_DELAY`, again after each failure;
/// every waiter is woken once one listens, since a change notified in
/// between was missed.
async fn keep_listening<S: Subject>(
    pool: PgPool,
    channels: &'static [&'static str],
    mut connection: PgListener,
    waiting: Arc<Waiting<S>>,
) {
    loop {
        let Err(error) = wake_waiters(&mut connection, &waiting, PROBING).await;
        log_listening_failure(&error);
        connection = loop {
            tokio::time::sleep(RECONNECTION_DELAY).await;
            match open_listener(&pool, channels).await {
                Ok(replacement) => break replacement,
                Err(error) => log_listening_failure(&error),
            }
        };
        waiting.wake_all();
    }
}

/// Wakes the waiters of each subject notified on `connection`, until
/// listening fails, probing the connection as `probing` says.
///
/// With eager reconnection off, [`PgListener::try_recv`] returns `None`
/// when the connection is lost, and opens no new one. The probe that
/// follows opens one and listens on it, as a statement on a `PgListener`
/// does when it has no connection, and every waiter is then woken, since a
/// change notified in between was missed. A timeout that ends the wait for
/// a notification loses none: `try_recv` takes a message from the socket's
/// buffer only once the whole message has arrived (`sqlx-postgres` 0.9.1,
/// `src/connection/stream.rs`, `recv_unchecked`).
async fn wake_waiters<S: Subject>(
    connection: &mut PgListener,
    waiting: &Waiting<S>,
    probing: Probing,
) -> Result<Infallible, sqlx::Error> {
    loop {
        let Ok(received) = tokio::time::timeout(probing.idle, connection.try_recv()).await else {
            probe(connection, probing.answer).await?;
            continue;
        };
        let Some(notification) = received? else {
            probe(connection, probing.answer).await?;
            waiting.wake_all();
            continue;
        };
        if let Some(subject) = S::from_notification(notification.channel(), notification.payload())
        {
            waiting.wake(subject);
        }
    }
}

/// Runs a statement that changes nothing on `connection`, which must
/// answer within `answer`.
async fn probe(connection: &mut PgListener, answer: Duration) -> Result<(), sqlx::Error> {
    within(answer, sqlx::query("SELECT 1").execute(&mut *connection))
        .await
        .map(drop)
}

/// Logs that listening on a database failed, and why.
fn log_listening_failure(error: &sqlx::Error) {
    log::error(
        "listening for notifications failed",
        [("error", json!(log::chain(error)))],
    );
}

/// Sends each batch of [`next_batch`] in one statement. A batch that cannot
/// be sent is logged and dropped.
async fn send_batches<S: Subject>(
    options: PgConnectOptions,
    connection: PgConnection,
    mut receiver: mpsc::UnboundedReceiver<Message<S>>,
) {
    let mut connection = Some(connection);
    while let Some((batch, flushes)) = next_batch(&mut receiver).await {
        if !batch.is_empty() {
            connection = send_batch(&options, connection, batch, SENDING_ANSWER).await;
        }
        for flush in flushes {
            // A sender that stopped waiting needs no answer.
            let _ = flush.send(());
        }
    }
}

/// Sends `batch` on `kept`, the connection of the batch before, or on a new
/// one when that is `None` or fails, in a statement that must answer within
/// `answer`, and returns the connection to send the next batch on, `None`
/// once a new one failed. Only a statement finds that the server, or what
/// lies between, has ended a connection that was idle, and the listeners
/// have connected again by then: were the batch dropped, the requests that
/// wait for it would learn of their change once their wait elapses.
async fn send_batch<S: Subject>(
    options: &PgConnectOptions,
    kept: Option<PgConnection>,
    batch: BTreeSet<S>,
    answer: Duration,
) -> Option<PgConnection> {
    let (channels, payloads): (Vec<&str>, Vec<String>) = batch
        .into_iter()
        .map(|subject| (subject.channel(), subject.payload()))
        .unzip();
    let notify = async |mut open: PgConnection| {
        let notifying = sqlx::query(
            "SELECT pg_notify(channel, payload)
             FROM unnest($1::text[], $2::text[]) AS notification (channel, payload)",
        )
        .bind(&channels)
        .bind(&payloads)
        .execute(&mut open);
        within(answer, notifying).await.map(|_| open)
    };
    if let Some(kept) = kept
        && let Ok(kept) = notify(kept).await
    {
        return Some(kept);
    }
    let sent = async { notify(connect_alone(options).await?).await };
    sent.await
        .inspect_err(|error| log_unsent(payloads.len(), error))
        .ok()
}

/// The subjects of the commits `receiver` delivers within `BATCH_GATHERING`
/// of the first message, each once, with the flushes it delivers meanwhile,
/// or `None` once every outbox is dropped.
async fn next_batch<S: Subject>(
    receiver: &mut mpsc::UnboundedReceiver<Message<S>>,
) -> Option<(BTreeSet<S>, Vec<oneshot::Sender<()>>)> {
    let mut batch = BTreeSet::new();
    let mut flushes = Vec::new();
    let mut gather = |message| match message {
        Message::Commit(subjects) => batch.extend(subjects),
        Message::Flush(flush) => flushes.push(flush),
    };
    gather(receiver.recv().await?);
    tokio::time::sleep(BATCH_GATHERING).await;
    while let Ok(message) = receiver.try_recv() {
        gather(message);
    }
    Some((batch, flushes))
}

/// Logs that `count` notifications were not sent, and why.
fn log_unsent(count: usize, error: &sqlx::Error) {
    log::error(
        "notifications cannot be sent",
        [
            ("count", json!(count)),
            ("error", json!(log::chain(&error))),
        ],
    );
}

/// Opens a connection of its own to the database of `options`, within
/// [`DATABASE_CONNECT_TIMEOUT`].
///
/// # Errors
///
/// Returns the database's error, or a timeout as an I/O error.
async fn connect_alone(options: &PgConnectOptions) -> Result<PgConnection, sqlx::Error> {
    within(
        DATABASE_CONNECT_TIMEOUT,
        PgConnection::connect_with(options),
    )
    .await
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Instant;

    use provatia_service_testing::{FreezingProxy, TestDatabase, server_url};

    use super::*;
    use crate::connect_options;

    /// What the tests wait for: a record of a number, or a log, the one
    /// subject of its channel.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    enum Change {
        Record(u32),
        Log,
    }

    const RECORD: &str = "provatia_test_record";
    const LOG: &str = "provatia_test_log";
    const CHANNELS: &[&str] = &[RECORD, LOG];

    impl Subject for Change {
        fn channel(self) -> &'static str {
            match self {
                Self::Record(_) => RECORD,
                Self::Log => LOG,
            }
        }

        fn payload(self) -> String {
            match self {
                Self::Record(number) => number.to_string(),
                Self::Log => String::new(),
            }
        }

        fn from_notification(channel: &str, payload: &str) -> Option<Self> {
            match channel {
                RECORD => payload.parse().ok().map(Self::Record),
                LOG => Some(Self::Log),
                _ => None,
            }
        }
    }

    /// Probing that finds a connection that stops answering in well under a
    /// second.
    const QUICK_PROBING: Probing = Probing {
        idle: Duration::from_millis(100),
        answer: Duration::from_millis(500),
    };

    /// The longest a test waits for the listener to probe or to fail.
    const DEADLINE: Duration = Duration::from_secs(10);

    fn options(url: &str) -> PgConnectOptions {
        connect_options(url).expect("a PostgreSQL URL")
    }

    fn record(number: u32) -> Change {
        Change::Record(number)
    }

    /// The clock is paused, so it advances only when every task waits for
    /// it, and each commit arrives at the time it states.
    #[tokio::test(start_paused = true)]
    async fn the_commits_within_the_gathering_of_a_batch_are_sent_together() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let outbox = Outbox(sender);
        let log = Change::Log;
        outbox.send(vec![record(1), log]);
        let (first, ()) = tokio::join!(next_batch(&mut receiver), async {
            tokio::time::sleep(BATCH_GATHERING / 2).await;
            outbox.send(vec![record(2), log]);
            outbox.send(vec![record(3)]);
            tokio::time::sleep(BATCH_GATHERING).await;
            outbox.send(vec![record(4)]);
        });
        assert_eq!(
            first.map(|(batch, _)| batch),
            Some(BTreeSet::from([record(1), record(2), record(3), log]))
        );
        assert_eq!(
            next_batch(&mut receiver).await.map(|(batch, _)| batch),
            Some(BTreeSet::from([record(4)]))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_flush_is_answered_with_the_batch_of_the_commits_before_it() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let outbox = Outbox(sender);
        outbox.send(vec![record(1)]);
        let answered = outbox.flushed();
        tokio::pin!(answered);
        let (batch, flushes) = tokio::select! {
            () = &mut answered => panic!("the flush is answered before its batch"),
            batch = next_batch(&mut receiver) => batch.expect("a batch"),
        };
        assert_eq!(batch, BTreeSet::from([record(1)]));
        assert!(
            tokio::time::timeout(BATCH_GATHERING, &mut answered)
                .await
                .is_err(),
            "the flush waits until its batch is sent"
        );
        for flush in flushes {
            flush.send(()).expect("the flush is awaited");
        }
        tokio::time::timeout(BATCH_GATHERING, answered)
            .await
            .expect("the flush is answered once its batch is sent");
    }

    #[tokio::test]
    async fn a_listening_connection_that_stops_answering_fails_its_probe() {
        let (proxy, url) = FreezingProxy::before(&server_url()).await;
        let pool = pool_options().connect_lazy_with(options(&url));
        let mut connection = open_listener(&pool, CHANNELS)
            .await
            .expect("the connection listens through the proxy");
        proxy.freeze();
        let started = Instant::now();
        let Err(error) = tokio::time::timeout(
            DEADLINE,
            wake_waiters(
                &mut connection,
                &Waiting::<Change>::default(),
                QUICK_PROBING,
            ),
        )
        .await
        .expect("listening fails before the deadline");
        assert!(
            matches!(&error, sqlx::Error::Io(io) if io.kind() == io::ErrorKind::TimedOut),
            "the probe timed out: {error}"
        );
        assert!(started.elapsed() >= QUICK_PROBING.idle + QUICK_PROBING.answer);
    }

    #[tokio::test]
    async fn a_connection_whose_server_goes_before_it_listens_is_given_up() {
        let (proxy, url) = FreezingProxy::before(&server_url()).await;
        let pool = pool_options().connect_lazy_with(options(&url));
        let mut connection = PgListener::connect_with(&pool)
            .await
            .expect("the connection opens through the proxy");
        proxy.freeze();
        let begun = begin_listening(&mut connection, CHANNELS, QUICK_PROBING.answer);
        let error = tokio::time::timeout(DEADLINE, begun)
            .await
            .expect("it fails before the deadline")
            .expect_err("nobody answers");
        assert!(
            matches!(&error, sqlx::Error::Io(io) if io.kind() == io::ErrorKind::TimedOut),
            "the statement timed out: {error}"
        );
    }

    /// A connection the server ended while it was idle, as a restart ends it,
    /// and one whose server is gone without closing it.
    #[tokio::test]
    async fn a_batch_is_sent_though_the_connection_of_the_one_before_is_lost() {
        let (proxy, through) = FreezingProxy::before(&server_url()).await;
        let server = options(&server_url());
        let open = async |options: &PgConnectOptions| {
            connect_alone(options).await.expect("the connection opens")
        };
        let vanished = open(&options(&through)).await;
        proxy.freeze();
        let mut ended = open(&server).await;
        let process: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut ended)
            .await
            .expect("the connection answers");
        let pool = pool_options().connect_lazy_with(server.clone());
        sqlx::query("SELECT pg_terminate_backend($1, 10000)")
            .bind(process)
            .execute(&pool)
            .await
            .expect("the server ends the connection");
        let mut listening = open_listener(&pool, CHANNELS)
            .await
            .expect("the connection listens");
        // The tests share the server's channels, so the records are this
        // test's own.
        for (lost, subject) in [(ended, record(71)), (vanished, record(72))] {
            let batch = BTreeSet::from([subject]);
            let answer = QUICK_PROBING.answer;
            let kept = send_batch(&server, Some(lost), batch, answer).await;
            assert!(kept.is_some(), "the next batch goes on the new connection");
            let notified = async {
                while listening.recv().await.expect("a notification").payload() != subject.payload()
                {
                }
            };
            tokio::time::timeout(DEADLINE, notified)
                .await
                .expect("the batch is notified");
        }
    }

    #[tokio::test]
    async fn a_listening_connection_that_answers_its_probe_keeps_waking_waiters() {
        let name = format!("provatia-test-{}", uuid::Uuid::new_v4());
        let options = options(&server_url()).application_name(&name);
        let pool = pool_options().connect_lazy_with(options);
        let mut connection = open_listener(&pool, CHANNELS)
            .await
            .expect("the connection listens");
        let waiting = Waiting::default();
        let subject = record(1);
        let waiter = waiting.wait_for(subject);
        let change = waiter.next_change();
        let notified = async {
            let deadline = Instant::now() + DEADLINE;
            loop {
                let probed: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT FROM pg_stat_activity
                     WHERE application_name = $1 AND query = 'SELECT 1')",
                )
                .bind(&name)
                .fetch_one(&pool)
                .await
                .expect("the server's activity is read");
                if probed {
                    break;
                }
                assert!(Instant::now() < deadline, "the idle connection is probed");
                tokio::time::sleep(QUICK_PROBING.idle / 2).await;
            }
            sqlx::query("SELECT pg_notify($1, $2)")
                .bind(subject.channel())
                .bind(subject.payload())
                .execute(&pool)
                .await
                .expect("the change is notified");
            tokio::time::timeout(DEADLINE, change)
                .await
                .expect("the notification after the probe wakes the waiter");
        };
        tokio::select! {
            () = notified => {}
            Err(error) = wake_waiters(&mut connection, &waiting, QUICK_PROBING) => {
                panic!("listening failed: {error}")
            }
        }
    }

    /// Woken before, a waiter would read what it waits on, and miss a change
    /// notified while nobody listens.
    #[tokio::test]
    async fn waiters_are_woken_once_another_connection_listens_after_one_was_lost() {
        let gone = TestDatabase::create().await;
        let lost = pool_options().connect_lazy_with(options(gone.url()));
        let connection = open_listener(&lost, CHANNELS)
            .await
            .expect("the connection listens");
        let pool = pool_options().connect_lazy_with(options(&server_url()));
        let waiting = Arc::new(Waiting::default());
        let missed = waiting.wait_for(record(91));
        let woken = missed.next_change();
        let listening = tokio::spawn(keep_listening(
            pool.clone(),
            CHANNELS,
            connection,
            Arc::clone(&waiting),
        ));
        gone.allow_connections(false).await;
        tokio::time::timeout(DEADLINE, woken)
            .await
            .expect("the waiter is woken");

        let subject = record(92);
        let next = waiting.wait_for(subject);
        let notified = next.next_change();
        sqlx::query("SELECT pg_notify($1, $2)")
            .bind(subject.channel())
            .bind(subject.payload())
            .execute(&pool)
            .await
            .expect("the change is notified");
        tokio::time::timeout(DEADLINE, notified)
            .await
            .expect("the other connection hears of the change");
        listening.abort();
    }

    #[tokio::test]
    async fn a_commit_without_notifications_opens_no_batch() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let outbox = Outbox::<Change>(sender);
        outbox.send(Vec::new());
        drop(outbox);
        assert!(next_batch(&mut receiver).await.is_none());
    }
}
