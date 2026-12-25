//! A server that is gone without closing a connection, as one whose host or
//! network failed, or that answers late, as one under load.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};

use crate::proxy::{Proxy, server_of};

/// A TCP proxy that forwards both ways, the end of a connection too, until it
/// is frozen, and then forwards nothing and closes no connection before it is
/// dropped. It forwards what it reads at once, or as late as
/// [`FreezingProxy::slow_down`] says.
///
/// It is dropped before the database it leads to, as [`crate::LocalServer`]
/// is.
#[derive(Debug)]
pub struct FreezingProxy {
    proxy: Proxy,
    /// How often the proxy was frozen and thawed: it is frozen while the
    /// number is odd, and forwards on the connections made at it alone.
    turns: Arc<AtomicU32>,
    /// How late each read is forwarded, in milliseconds.
    latency: Arc<AtomicU64>,
}

impl FreezingProxy {
    /// A proxy to the host and port `target`.
    ///
    /// # Panics
    ///
    /// Panics when no local port is free.
    pub async fn start(target: (String, u16)) -> Self {
        let turns = Arc::new(AtomicU32::new(0));
        let latency = Arc::new(AtomicU64::new(0));
        let (turned, late) = (Arc::clone(&turns), Arc::clone(&latency));
        Self {
            proxy: Proxy::start(|listener| accept(listener, target, turned, late)).await,
            turns,
            latency,
        }
    }

    /// A proxy to the server of the database at `url`, which a test freezes as
    /// the server's host fails, and the URL of the database through it.
    ///
    /// # Panics
    ///
    /// Panics when `url` names no host, or no local port is free.
    pub async fn before(url: &str) -> (Self, String) {
        let freezing = Self::start(server_of(url)).await;
        let through = freezing.proxy.through(url);
        (freezing, through)
    }

    /// The address the proxy listens on.
    #[must_use]
    pub fn address(&self) -> SocketAddr {
        self.proxy.address()
    }

    /// Forwards nothing from now on.
    ///
    /// # Panics
    ///
    /// Panics when the proxy is frozen already.
    pub fn freeze(&self) {
        let turns = self.turns.fetch_add(1, Ordering::Relaxed);
        assert!(turns.is_multiple_of(2), "the proxy is not frozen yet");
    }

    /// Forwards what it reads `latency` late from now on, each way, so that a
    /// round trip takes twice as long.
    pub fn slow_down(&self, latency: Duration) {
        let milliseconds = u64::try_from(latency.as_millis()).unwrap_or(u64::MAX);
        self.latency.store(milliseconds, Ordering::Relaxed);
    }

    /// Forwards on the connections made from now on, and on none made before,
    /// as when another server takes the place of the one that is gone.
    ///
    /// # Panics
    ///
    /// Panics when the proxy is not frozen.
    pub fn thaw(&self) {
        let turns = self.turns.fetch_add(1, Ordering::Relaxed);
        assert!(!turns.is_multiple_of(2), "the proxy is frozen");
    }
}

/// Forwards each connection `listener` accepts to `target`, at the turn of
/// `turned` it is made at.
async fn accept(
    listener: TcpListener,
    target: (String, u16),
    turned: Arc<AtomicU32>,
    latency: Arc<AtomicU64>,
) {
    // The connections made while the proxy was frozen, held open. A server
    // kept waiting for one to begin would let no test drop its database
    // meanwhile (PostgreSQL's `authentication_timeout`).
    let mut held = Vec::new();
    while let Ok((client, _)) = listener.accept().await {
        let made_at = turned.load(Ordering::Relaxed);
        if !made_at.is_multiple_of(2) {
            held.push(client);
            continue;
        }
        let server = TcpStream::connect(&target)
            .await
            .expect("the proxy reaches its target");
        let (from_client, to_client) = client.into_split();
        let (from_server, to_server) = server.into_split();
        for (from, to) in [(from_client, to_server), (from_server, to_client)] {
            tokio::spawn(forward(
                from,
                to,
                Arc::clone(&turned),
                made_at,
                Arc::clone(&latency),
            ));
        }
    }
}

/// Forwards what `from` reads to `to`, each read `latency` late, of a
/// connection made at the turn `made_at`, until either side ends it, or it
/// reads something at another turn, and then holds both open.
async fn forward(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    turns: Arc<AtomicU32>,
    made_at: u32,
    latency: Arc<AtomicU64>,
) {
    let mut buffer = [0; 8192];
    loop {
        let read = from.read(&mut buffer).await;
        tokio::time::sleep(Duration::from_millis(latency.load(Ordering::Relaxed))).await;
        if turns.load(Ordering::Relaxed) != made_at {
            return std::future::pending().await;
        }
        match read {
            Ok(read @ 1..) if to.write_all(&buffer[..read]).await.is_ok() => {}
            // The drop of `to` ends the connection on the other side.
            _ => return,
        }
    }
}
