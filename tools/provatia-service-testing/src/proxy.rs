//! What every proxy between a kernel and a server it uses needs: a port, a
//! runtime and a thread of its own, and the URL that leads through it.

use std::convert::Infallible;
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
    /// Never sent: dropping it stops the proxy, which closes its connections.
    stop: Option<oneshot::Sender<Infallible>>,
    forwarding: Option<JoinHandle<()>>,
}

impl Proxy {
    /// A proxy to the server at `url`, and the URL through it: `accept` takes
    /// its connections from the listener, and is given the server's host and
    /// port, that of PostgreSQL where neither `url` nor its scheme says one.
    ///
    /// # Panics
    ///
    /// Panics when `url` names no host, or no local port is free.
    pub(crate) async fn before<A>(
        url: &str,
        accept: impl FnOnce(TcpListener, (String, u16)) -> A + Send + 'static,
    ) -> (Self, String)
    where
        A: Future<Output = ()> + Send + 'static,
    {
        let mut url = Url::parse(url).expect("a URL");
        let host = url.host_str().expect("the server has a host").to_owned();
        let target = (host, url.port_or_known_default().unwrap_or(5432));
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
                tokio::spawn(accept(listener, target));
                // It receives no value: it ends when the proxy is dropped.
                let _ = stopped.await;
            });
        });
        url.set_host(Some("127.0.0.1"))
            .expect("an address is a host");
        url.set_port(Some(address.port()))
            .expect("a URL of a server has a port");
        let proxy = Self {
            stop: Some(stop),
            forwarding: Some(forwarding),
        };
        (proxy, url.into())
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
