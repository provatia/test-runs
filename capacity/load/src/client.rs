//! Requests over connections that are kept, as a proxy keeps those to the
//! instances behind it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper::client::conn::http1::{SendRequest, handshake};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use tokio::net::TcpStream;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Connection = SendRequest<Full<Bytes>>;

/// A request.
pub(crate) struct Call<'a> {
    pub(crate) method: &'a str,
    pub(crate) path: &'a str,
    pub(crate) bearer: Option<&'a str>,
    pub(crate) body: Option<&'a Value>,
}

impl<'a> Call<'a> {
    pub(crate) const fn get(path: &'a str, bearer: &'a str) -> Self {
        Self {
            method: "GET",
            path,
            bearer: Some(bearer),
            body: None,
        }
    }

    pub(crate) const fn post(path: &'a str, bearer: &'a str, body: Option<&'a Value>) -> Self {
        Self {
            method: "POST",
            path,
            bearer: Some(bearer),
            body,
        }
    }
}

/// What came of a request: a status of 0 stands for no answer.
#[derive(Default)]
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) retry_after: f64,
    body: Bytes,
}

impl Answer {
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

/// The instances of a service, which take the requests in turn.
pub(crate) struct Service {
    instances: Vec<Instance>,
    next: AtomicUsize,
    opened: AtomicU64,
    timeout: Duration,
}

struct Instance {
    address: String,
    free: Mutex<Vec<Connection>>,
}

impl Service {
    pub(crate) fn new(addresses: Vec<String>, timeout: Duration) -> Self {
        let instances = addresses.into_iter();
        Self {
            instances: instances
                .map(|address| Instance {
                    address,
                    free: Mutex::default(),
                })
                .collect(),
            next: AtomicUsize::new(0),
            opened: AtomicU64::new(0),
            timeout,
        }
    }

    pub(crate) fn opened(&self) -> u64 {
        self.opened.load(Ordering::Relaxed)
    }

    /// The answer to `call`. A waiting request is given its wait besides the
    /// timeout.
    pub(crate) async fn send(&self, call: &Call<'_>) -> Answer {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let instance = &self.instances[number % self.instances.len()];
        let waits = if call.path.contains("wait=") { 55 } else { 0 };
        let within = self.timeout + Duration::from_secs(waits);
        match tokio::time::timeout(within, self.ask(instance, call)).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) | Err(_) => Answer::default(),
        }
    }

    async fn ask(&self, instance: &Instance, call: &Call<'_>) -> Result<Answer, Error> {
        loop {
            let kept = instance.free.lock().expect("no holder panics").pop();
            let is_kept = kept.is_some();
            let mut connection = match kept {
                Some(connection) => connection,
                None => self.open(&instance.address).await?,
            };
            if connection.ready().await.is_err() {
                continue;
            }
            let mut request = Request::builder()
                .method(call.method)
                .uri(call.path)
                .header("host", &instance.address);
            if let Some(bearer) = call.bearer {
                request = request.header("authorization", format!("Bearer {bearer}"));
            }
            let body = match call.body {
                Some(body) => {
                    request = request.header("content-type", "application/json");
                    Bytes::from(serde_json::to_vec(body)?)
                }
                None => Bytes::new(),
            };
            let answered = match connection
                .send_request(request.body(Full::new(body))?)
                .await
            {
                Ok(answered) => answered,
                // The instance closed it as the request was sent.
                Err(_) if is_kept => continue,
                Err(error) => return Err(error.into()),
            };
            let status = answered.status().as_u16();
            let retry_after = answered.headers().get("retry-after");
            let retry_after = retry_after
                .and_then(|value| value.to_str().ok()?.parse().ok())
                .unwrap_or(0.0);
            let body = answered.into_body().collect().await?.to_bytes();
            instance
                .free
                .lock()
                .expect("no holder panics")
                .push(connection);
            return Ok(Answer {
                status,
                retry_after,
                body,
            });
        }
    }

    async fn open(&self, address: &str) -> Result<Connection, Error> {
        let stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let (sender, connection) = handshake(TokioIo::new(stream)).await?;
        tokio::spawn(connection);
        self.opened.fetch_add(1, Ordering::Relaxed);
        Ok(sender)
    }
}
