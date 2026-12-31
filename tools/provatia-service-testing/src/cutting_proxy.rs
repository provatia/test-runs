//! A connection to PostgreSQL that is lost in the middle of a transaction.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::proxy::Proxy;

/// A TCP proxy that forwards both ways and, once told to, loses the
/// connection of a transaction at one of the writes the transaction makes.
/// The transactions are those whose opening statement holds a text the test
/// gives, but for those it spares, so that no other work of the client is cut.
///
/// It is dropped before the database it leads to, as [`crate::LocalServer`]
/// is.
#[derive(Debug)]
pub struct CuttingProxy {
    // Held for as long as it forwards.
    _proxy: Proxy,
    cut: Arc<Mutex<Option<Cut>>>,
}

/// Where a connection is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// Before the server receives this write of the transaction, counted
    /// from 1, its commit being the last. A statement is known as a write by
    /// its text, so the client keeps none prepared.
    Before(usize),
    /// Once the server has committed, before its answer arrives.
    AfterCommit,
}

impl CuttingProxy {
    /// A proxy to the server of the database at `url`, which cuts the
    /// transactions whose opening holds `opening`, but for one whose first
    /// write holds `spared`, and the URL of the database through it, by which
    /// sqlx sends the text of each statement each time.
    ///
    /// # Panics
    ///
    /// Panics when `url` names no host, or no local port is free.
    pub async fn before(
        url: &str,
        opening: &'static str,
        spared: Option<&'static str>,
    ) -> (Self, String) {
        let cut = Arc::new(Mutex::new(None));
        let made = Arc::clone(&cut);
        let accept = move |listener, target| accept(listener, target, (opening, spared), made);
        let (proxy, through) = Proxy::before(url, accept).await;
        let through = format!("{through}?statement-cache-capacity=0");
        (Self { _proxy: proxy, cut }, through)
    }

    /// Makes `cut` once, in the transactions from now on, whose writes are
    /// counted together.
    pub fn cut(&self, cut: Cut) {
        *locked(&self.cut) = Some(cut);
    }

    /// Makes no cut from now on, and returns whether the one asked for was
    /// made.
    #[must_use]
    pub fn stop(&self) -> bool {
        locked(&self.cut).take().is_none()
    }
}

fn locked(cut: &Mutex<Option<Cut>>) -> MutexGuard<'_, Option<Cut>> {
    cut.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn accept(
    listener: TcpListener,
    target: (String, u16),
    transactions: (&'static str, Option<&'static str>),
    cut: Arc<Mutex<Option<Cut>>>,
) {
    while let Ok((client, _)) = listener.accept().await {
        let server = TcpStream::connect(&target)
            .await
            .expect("the proxy reaches its target");
        tokio::spawn(forward(client, server, transactions, Arc::clone(&cut)));
    }
}

/// Forwards between `client` and `server` until either closes its connection
/// or `cut` is due, and then closes both.
async fn forward(
    mut client: TcpStream,
    mut server: TcpStream,
    (opening, spared): (&str, Option<&str>),
    cut: Arc<Mutex<Option<Cut>>>,
) {
    let (mut sent, mut answered) = ([0; 8192], [0; 8192]);
    let mut within = false;
    loop {
        tokio::select! {
            read = client.read(&mut sent) => {
                let Ok(read @ 1..) = read else { return };
                let message = &sent[..read];
                within |= holds(message, opening);
                within &= !spared.is_some_and(|spared| holds(message, spared));
                // PostgreSQL's simple query message begins with `Q`.
                let query = message.starts_with(b"Q");
                let commits = query && holds(message, "COMMIT");
                let due = if within && (commits || writes(message)) { take_due(&cut, commits) } else { None };
                if let Some(Cut::Before(_)) = due {
                    return;
                }
                if commits || (query && holds(message, "ROLLBACK")) {
                    within = false;
                }
                if server.write_all(message).await.is_err() {
                    return;
                }
                if due.is_some() {
                    // Its answer shows that the server has committed.
                    let _ = server.read(&mut answered).await;
                    return;
                }
            }
            read = server.read(&mut answered) => {
                let Ok(read @ 1..) = read else { return };
                if client.write_all(&answered[..read]).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// Counts a write, which `commits` or not, towards `cut`, and returns it,
/// and makes it no more, when it is due at this write.
fn take_due(cut: &Mutex<Option<Cut>>, commits: bool) -> Option<Cut> {
    let mut cut = locked(cut);
    let due = match cut.as_mut()? {
        Cut::Before(left) => {
            *left -= 1;
            *left == 0
        }
        Cut::AfterCommit => commits,
    };
    if due { cut.take() } else { None }
}

/// Whether `message` holds the text of a statement that changes a row.
fn writes(message: &[u8]) -> bool {
    holds(message, "INSERT INTO ")
        || holds(message, "DELETE FROM ")
        || (holds(message, "UPDATE ") && holds(message, " SET "))
}

fn holds(message: &[u8], text: &str) -> bool {
    message
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}
