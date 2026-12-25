//! A stand-in for another service, answering every request alike.

use std::future;
use std::io;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::http::{StatusCode, Uri, header};
use reqwest::Url;
use tokio::net::TcpListener;

use crate::LocalServer;

/// A server on a local port that answers every request with one response,
/// tagged [`StandIn::TAG`], and records the path, query, and body of each
/// request. It stops serving when dropped.
#[derive(Debug)]
pub struct StandIn {
    server: LocalServer,
    requests: Arc<Mutex<Vec<(Uri, Bytes)>>>,
}

impl StandIn {
    /// The `ETag` of every answer.
    pub const TAG: &str = "\"stand-in\"";

    /// A stand-in on a port of `127.0.0.1` that the system chooses, which
    /// answers with `status`, and with `body` as `media_type`.
    ///
    /// # Panics
    ///
    /// Panics if no local port can be bound or the server cannot start.
    pub async fn start(
        status: StatusCode,
        media_type: &'static str,
        body: impl Into<Bytes>,
    ) -> Self {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let app = answering(Arc::clone(&requests), status, media_type, body.into());
        Self {
            server: LocalServer::start(future::ready(app)).await,
            requests,
        }
    }

    /// [`StandIn::start`] on `listener`, which a caller binds itself when
    /// the stand-in must listen at a given address, such as a service's
    /// default.
    ///
    /// # Errors
    ///
    /// Returns the error [`LocalServer::serve`] returns.
    pub async fn serve(
        listener: TcpListener,
        status: StatusCode,
        media_type: &'static str,
        body: impl Into<Bytes>,
    ) -> io::Result<Self> {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let app = answering(Arc::clone(&requests), status, media_type, body.into());
        Ok(Self {
            server: LocalServer::serve(listener, future::ready(app)).await?,
            requests,
        })
    }

    /// The stand-in's base URL: `http://`, its address, and the path `/`.
    #[must_use]
    pub fn url(&self) -> &Url {
        self.server.url()
    }

    /// The path and query of each request received, in order.
    ///
    /// # Panics
    ///
    /// Panics if a thread panicked while recording a request.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .expect("no thread panics holding the requests")
            .iter()
            .map(|(uri, _)| uri.to_string())
            .collect()
    }

    /// The body of each request received at `path`, in order.
    ///
    /// # Panics
    ///
    /// Panics if a thread panicked while recording a request.
    #[must_use]
    pub fn bodies(&self, path: &str) -> Vec<Bytes> {
        self.requests
            .lock()
            .expect("no thread panics holding the requests")
            .iter()
            .filter(|(uri, _)| uri.path() == path)
            .map(|(_, body)| body.clone())
            .collect()
    }
}

/// A router that records each request in `requests` and answers it with
/// `status`, and with `body` as `media_type`.
fn answering(
    requests: Arc<Mutex<Vec<(Uri, Bytes)>>>,
    status: StatusCode,
    media_type: &'static str,
    body: Bytes,
) -> Router {
    Router::new().fallback(move |uri: Uri, received: Bytes| {
        requests
            .lock()
            .expect("no thread panics holding the requests")
            .push((uri, received));
        let body = body.clone();
        async move {
            let headers = [
                (header::CONTENT_TYPE, media_type),
                (header::ETAG, StandIn::TAG),
            ];
            (status, headers, body)
        }
    })
}
