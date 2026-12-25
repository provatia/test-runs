//! The requests a kernel sends the S3-compatible service of the tests, read
//! by a relay between the two.

use std::sync::{Arc, Mutex, PoisonError};

use provatia_service_testing::CONNECT_TIMEOUT;
use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::AbortHandle;
use tokio::time::timeout;

use super::test_s3_endpoint;

/// A relay that passes every connection on to the S3-compatible service
/// unchanged, and keeps the first line of each request, until it is dropped.
pub(crate) struct ObjectRequests {
    endpoint: String,
    sent: Sent,
    relay: AbortHandle,
}

/// The method and path of each request the kernel sent, in order.
type Sent = Arc<Mutex<Vec<String>>>;

impl ObjectRequests {
    /// Starts the relay at a free local port.
    pub(crate) async fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("a local port is free");
        let address = listener.local_addr().expect("the relay has an address");
        let service = Url::parse(&test_s3_endpoint()).expect("the service has a URL");
        let sent = Sent::default();
        let connections = Arc::clone(&sent);
        let relay = tokio::spawn(async move {
            while let Ok((kernel, _)) = listener.accept().await {
                tokio::spawn(pass_on(kernel, service.clone(), Arc::clone(&connections)));
            }
        })
        .abort_handle();
        Self {
            endpoint: format!("http://{address}"),
            sent,
            relay,
        }
    }

    /// The base URL at which the relay stands for the service.
    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// What `operation` returns, and the method and path of each request
    /// sent while it ran.
    pub(crate) async fn of<T>(&self, operation: impl Future<Output = T>) -> (T, Vec<String>) {
        let before = self.sent().len();
        let returned = operation.await;
        (returned, self.sent().split_off(before))
    }

    /// The method and path of each request sent so far.
    fn sent(&self) -> Vec<String> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Drop for ObjectRequests {
    fn drop(&mut self) {
        self.relay.abort();
    }
}

/// Passes what `kernel` sends on to `service` and what it answers back,
/// adding each request to `sent` before the service receives it, until
/// either closes its connection.
async fn pass_on(mut kernel: TcpStream, service: Url, sent: Sent) {
    let address = (
        service.host_str().expect("the service has a host"),
        service
            .port_or_known_default()
            .expect("the service has a port"),
    );
    let mut service = timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .expect("the service accepts within the deadline")
        .expect("the service accepts a connection");
    let (mut from_kernel, mut to_kernel) = kernel.split();
    let (mut from_service, mut to_service) = service.split();
    let requests = async {
        let mut chunk = vec![0; 64 * 1024];
        // What is read of the head of the next request, and what is left of
        // the body of the last one.
        let mut head = Vec::new();
        let mut body: usize = 0;
        while let Ok(read @ 1..) = from_kernel.read(&mut chunk).await {
            let mut rest = &chunk[..read];
            while let Some((byte, after)) = rest.split_first() {
                if body > 0 {
                    let skipped = body.min(rest.len());
                    body -= skipped;
                    rest = &rest[skipped..];
                    continue;
                }
                head.push(*byte);
                rest = after;
                if head.ends_with(b"\r\n\r\n") {
                    let (request, length) = request(&head);
                    sent.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(request);
                    body = length;
                    head.clear();
                }
            }
            if to_service.write_all(&chunk[..read]).await.is_err() {
                break;
            }
        }
    };
    tokio::select! {
        () = requests => {}
        _ = tokio::io::copy(&mut from_service, &mut to_kernel) => {}
    }
}

/// The method and path of the request whose head is `head`, and the length
/// of its body.
fn request(head: &[u8]) -> (String, usize) {
    let head = std::str::from_utf8(head).expect("the kernel sends a head of text");
    let mut lines = head.lines();
    let request = lines
        .next()
        .and_then(|line| line.strip_suffix(" HTTP/1.1"))
        .expect("the kernel sends requests of HTTP/1.1");
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, length)| {
            length.trim().parse().expect("a length is a number")
        });
    (request.to_owned(), length)
}
