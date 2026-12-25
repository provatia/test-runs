//! What every proxy between a kernel and a server it uses needs: a port, a
//! runtime and a thread of its own, and the URL that leads through it.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::thread::{self, JoinHandle};

use reqwest::Url;
use tokio::net::TcpListener;
use tokio::runtime::Builder;
use tokio::sync::oneshot;

/// A proxy that runs until it is dropped, on a runtime and a thread of its
/// own. It is dropped before the database it leads to: a connection that began
/// as the test's thread drops the database would be left half open, as
/// [`crate::LocalServer`] describes.
#[derive(Debug)]
pub(crate) struct Proxy {
    address: SocketAddr,
    /// Never sent: dropping it stops the proxy, which closes its connections.
    stop: Option<oneshot::Sender<Infallible>>,
    forwarding: Option<JoinHandle<()>>,
}

impl Proxy {
    /// A proxy whose connections `accept` takes from its listener.
    ///
    /// # Panics
    ///
    /// Panics when no local port is free.
    pub(crate) async fn start<A>(accept: impl FnOnce(TcpListener) -> A + Send + 'static) -> Self
    where
        A: Future<Output = ()> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("the proxy binds a local port");
        let address = listener.local_addr().expect("the proxy has an address");
        let listener = listener.into_std().expect("the listener is moved");
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("the proxy's runtime starts");
        let (stop, stopped) = oneshot::channel::<Infallible>();
        let forwarding = thread::spawn(move || {
            runtime.block_on(async move {
                let listener = TcpListener::from_std(listener).expect("the listener is moved");
                tokio::spawn(accept(listener));
                // It receives no value: it ends when the proxy is dropped.
                let _ = stopped.await;
            });
        });
        Self {
            address,
            stop: Some(stop),
            forwarding: Some(forwarding),
        }
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.address
    }

    /// `url`, the URL of the server the proxy leads to, through the proxy.
    pub(crate) fn through(&self, url: &str) -> String {
        let mut url = Url::parse(url).expect("a URL");
        url.set_host(Some("127.0.0.1"))
            .expect("an address is a host");
        url.set_port(Some(self.address.port()))
            .expect("a URL of a server has a port");
        url.into()
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(forwarding) = self.forwarding.take() {
            // A panic of the proxy's has printed why.
            let _ = forwarding.join();
        }
    }
}

/// The host and port of the PostgreSQL server at `url`.
///
/// # Panics
///
/// Panics when `url` names no host.
pub(crate) fn server_of(url: &str) -> (String, u16) {
    let url = Url::parse(url).expect("a URL");
    let host = url.host_str().expect("the server has a host").to_owned();
    (host, url.port().unwrap_or(5432))
}
