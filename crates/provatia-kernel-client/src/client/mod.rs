//! The client, and how it sends a request and reads its answer. The requests
//! stand in the modules, by what they are about.

#![expect(
    clippy::missing_errors_doc,
    reason = "every request fails alike, as `Client` says, and one that a kernel refuses for a \
              cause of its own names it"
)]

mod attempts;
mod content;
mod credential;
mod deliveries;
mod events;
mod repeats;
mod results;

use std::fmt::Display;
use std::io::{self, BufReader, Read};
use std::panic::resume_unwind;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bytes::{Buf, Bytes};
use opentelemetry::metrics::Counter;
use opentelemetry::{KeyValue, global};
use opentelemetry_http::HeaderInjector;
use reqwest::header::{CONTENT_TYPE, ETAG, HeaderMap};
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde::Serializer;
use serde::de::DeserializeOwned;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

pub use self::attempts::{AttemptQuery, EarlierTokens};
pub use self::content::{ContentQuery, ImportQuery, TestQuery};
pub use self::deliveries::DeliveryQuery;
pub use self::events::{
    AttemptEnd, Event, EventPage, EventQuery, EventResource, EventState, EventWait, Silence,
};
use self::repeats::Repeats;
pub use self::results::{Choice, ChosenItem, HeldFile, QtiValue, ResultQuery};
use crate::connection::{ApiCredential, KernelUrl};
use crate::error::{Problem, RequestError};
use crate::messages::ProblemCode;

/// Maximum response body the client reads, in bytes, for an answer that no
/// other bound covers, so that a kernel answering without end cannot exhaust
/// the client's memory.
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Maximum page of attempts or deliveries the client reads, in bytes, chosen:
/// 100 attempts, each with the time left in its timed units, or 100
/// deliveries, each with the item versions its rescorings put in place. An
/// attempt read alone holds its PNP document of up to 64 KiB too.
const MAX_ATTEMPT_PAGE_BYTES: usize = 8 * 1024 * 1024;

/// Maximum answer the client reads as it arrives and passes over in part, in
/// bytes, chosen: far more than the kernel answers with, whose page of results
/// ends at 8 MiB or holds one result of more, so that a kernel answering
/// without end is stopped by more than the time of a request.
const MAX_PASSED_OVER_BYTES: usize = 1024 * 1024 * 1024;

/// The bytes of answers longer than [`MAX_BODY_BYTES`] that an [`HttpClient`]
/// holds at once, one of the greatest length: however many results of long
/// essays are read together, each waits until those before it leave it room.
const MAX_HELD_BYTES: usize = results::MAX_RESULT_BYTES;

/// The bytes of an unexpected response's body that its error keeps, enough
/// to recognise what answered in place of the kernel.
const EXCERPT_BYTES: usize = 1024;

/// The header that makes a repeated request create nothing, which
/// `docs/kernel-api/conventions.md` describes.
const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

/// The media type of a problem details document (RFC 9457).
const PROBLEM_MEDIA_TYPE: &str = "application/problem+json";

/// The requests a client sends the kernel, by outcome: `answered`,
/// `refused` with a problem of a 4xx status, or `failed`, for no answer or
/// one of the kernel's own failures. A process that installs no meter
/// provider counts through the no-op one of the OpenTelemetry API.
static REQUESTS: LazyLock<Counter<u64>> = LazyLock::new(|| {
    global::meter("provatia")
        .u64_counter("provatia.kernel.requests")
        .with_description("Requests to the kernel, by outcome")
        .with_unit("{request}")
        .build()
});

/// The HTTP client a [`Client`] sends its requests through, with a connect
/// timeout and a request timeout. Clients of several API credentials, and
/// requests to other services, may share one and its connections. It follows
/// no redirect, which would send a request where nobody configured, or turn
/// a `POST` into a `GET` that is answered in its place.
#[derive(Debug, Clone)]
pub struct HttpClient {
    requests: reqwest::Client,
    /// The client of downloads, whose timeout is of each part.
    downloads: reqwest::Client,
    /// What is left of [`MAX_HELD_BYTES`].
    room: Arc<Semaphore>,
    /// Whether a request is sent again, as [`HttpClient::repeating`] says.
    repeats: bool,
}

impl HttpClient {
    /// The timeout of a request, from sending it to reading its response.
    /// A waiting read of the event log adds its wait.
    /// A [`Download`] has it for its head, and again for each part of its
    /// body, since whoever receives it sets how long the whole takes.
    pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

    /// The timeout of a request that carries a package or a file,
    /// [`Client::import_package`] and [`Client::create_asset`]: the 10 minutes
    /// that the kernel gives either to arrive (`docs/kernel.md`, "Limits").
    /// 100 MB take 80 seconds of a line of 10 Mbit/s, and the kernel answers
    /// once its object store holds them. That no kernel is there is known
    /// within the time to connect.
    pub const UPLOAD_TIMEOUT: Duration = Duration::from_mins(10);

    /// An HTTP client with [`HttpClient::REQUEST_TIMEOUT`], of which a
    /// request takes 10 seconds at most to connect.
    ///
    /// # Panics
    ///
    /// Panics if the TLS backend cannot be initialised.
    #[must_use]
    pub fn new() -> Self {
        let client = |timeouts: reqwest::ClientBuilder| {
            timeouts
                .connect_timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("the TLS backend initialises")
        };
        Self {
            requests: client(reqwest::Client::builder().timeout(Self::REQUEST_TIMEOUT)),
            downloads: client(reqwest::Client::builder().read_timeout(Self::REQUEST_TIMEOUT)),
            room: Arc::new(Semaphore::new(MAX_HELD_BYTES)),
            repeats: false,
        }
    }

    /// This HTTP client, with which a [`Client`] sends a request again whose
    /// repeat has the effect of one request: a read, a deletion, a change of
    /// a delivery or an attempt's review policy, a request with an
    /// `Idempotency-Key`, the start of an attempt, or the issue of a
    /// candidate session token that revokes the earlier ones. It does so when
    /// the kernel, or a proxy before it, answers with 503 Service
    /// Unavailable, as when it is overloaded; and once when the answer is
    /// lost: the connection breaks before it has come whole, or a proxy
    /// answers with 502 or 504 in its place. It waits the seconds of the
    /// answer's `Retry-After`, and then a pause drawn from above half a
    /// ceiling up to it, from 1 s doubling to 8 s, so that clients told the
    /// same time send apart; and it sends the request again only while that
    /// begins within [`HttpClient::REQUEST_TIMEOUT`] of the first send. A
    /// request for which no connection comes about is not sent again.
    #[must_use]
    pub fn repeating(mut self) -> Self {
        self.repeats = true;
        self
    }

    /// The `reqwest` client, for requests to other services with the same
    /// timeouts and connections.
    #[must_use]
    pub fn reqwest(&self) -> &reqwest::Client {
        &self.requests
    }

    /// The room of an answer of `length` bytes, once those being read leave
    /// it, or `None` for a short one, which waits for no other. Each of them
    /// ends within [`Self::REQUEST_TIMEOUT`], and the wait with it.
    async fn room_for(&self, length: usize) -> Option<OwnedSemaphorePermit> {
        if length <= MAX_BODY_BYTES {
            return None;
        }
        let permits = u32::try_from(length.min(MAX_HELD_BYTES)).ok()?;
        // The semaphore is never closed.
        Arc::clone(&self.room)
            .acquire_many_owned(permits)
            .await
            .ok()
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

/// A client of the kernel's management endpoints, authenticated with an
/// API credential. Each of its requests returns the kernel's refusal, or the
/// failure of the request.
#[derive(Debug)]
pub struct Client {
    http: HttpClient,
    base: KernelUrl,
    credential: ApiCredential,
}

impl Client {
    /// A client of the kernel at `base` that authenticates with
    /// `credential`, through an [`HttpClient`] of its own.
    ///
    /// # Panics
    ///
    /// Panics if the TLS backend cannot be initialised.
    #[must_use]
    pub fn new(base: KernelUrl, credential: ApiCredential) -> Self {
        Self::with_http_client(HttpClient::new(), base, credential)
    }

    /// A client like [`Client::new`] that sends its requests through
    /// `http`, whose connections it shares with other users of `http`.
    #[must_use]
    pub fn with_http_client(http: HttpClient, base: KernelUrl, credential: ApiCredential) -> Self {
        Self {
            http,
            base,
            credential,
        }
    }

    /// The URL of `/v1/<segments>` on the kernel.
    fn url(&self, segments: &[&str]) -> Url {
        let mut url = self.base.as_url().clone();
        url.path_segments_mut()
            .expect("a kernel's URL is an http:// or https:// URL, which has a path")
            .pop_if_empty()
            .push("v1")
            .extend(segments);
        url
    }

    /// A GET of `/v1/<segments>`, authenticated.
    fn get(&self, segments: &[&str]) -> RequestBuilder {
        self.authorized(self.http.requests.get(self.url(segments)))
    }

    /// A POST to `/v1/<segments>`, authenticated.
    fn post(&self, segments: &[&str]) -> RequestBuilder {
        self.authorized(self.http.requests.post(self.url(segments)))
    }

    /// [`Client::post`] with the key that makes a repeated request change
    /// nothing.
    fn post_once(&self, segments: &[&str], idempotency_key: &str) -> RequestBuilder {
        self.post(segments).header(IDEMPOTENCY_KEY, idempotency_key)
    }

    /// Sends a DELETE of `/v1/<segments>`, whose answer has no content.
    async fn delete(&self, segments: &[&str]) -> Result<(), RequestError> {
        let request = self.authorized(self.http.requests.delete(self.url(segments)));
        self.exchange(request, MAX_BODY_BYTES, false)
            .await
            .map(drop)
    }

    /// `request`, authenticated with the client's API credential.
    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        request.bearer_auth(self.credential.secret())
    }

    /// Sends `request` and reads a successful answer of at most
    /// [`MAX_BODY_BYTES`] as `T`, or a refusal as its problem details
    /// document.
    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, RequestError> {
        self.send_within(request, MAX_BODY_BYTES).await
    }

    /// [`Client::send`] of a `POST` that has the effect of one request when
    /// it is sent again, as the kernel's description of its endpoint says,
    /// though it carries no `Idempotency-Key`.
    async fn send_repeatable<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RequestError> {
        self.exchange(request, MAX_BODY_BYTES, true).await?.read()
    }

    /// [`Client::send`], reading an answer of at most `limit` bytes.
    async fn send_within<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<T, RequestError> {
        self.exchange(request, limit, false).await?.read()
    }

    /// [`Client::send`] of a request whose answer carries the `ETag` of the
    /// resource it holds.
    async fn send_tagged<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<Tagged<T>, RequestError> {
        let answer = self.exchange(request, MAX_BODY_BYTES, false).await?;
        Tagged::of(answer.read()?, answer.status, answer.tag)
    }

    /// [`Client::send_passing_over`] of a request whose answer carries the
    /// `ETag` of the resource it holds.
    async fn send_tagged_passing_over<T: DeserializeOwned + Send + 'static>(
        &self,
        request: RequestBuilder,
    ) -> Result<Tagged<T>, RequestError> {
        let (value, status, tag) = self
            .exchange_passing_over(request, MAX_PASSED_OVER_BYTES)
            .await?;
        Tagged::of(value, status, tag)
    }

    /// Sends `request` and reads a successful answer of at most
    /// [`MAX_PASSED_OVER_BYTES`] as `T` while it arrives: what of it `T`
    /// does not hold is passed over.
    async fn send_passing_over<T: DeserializeOwned + Send + 'static>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RequestError> {
        self.send_passing_over_within(request, MAX_PASSED_OVER_BYTES)
            .await
    }

    /// [`Client::send_passing_over`], reading an answer of at most `limit`
    /// bytes, for a `T` that holds it whole.
    async fn send_passing_over_within<T: DeserializeOwned + Send + 'static>(
        &self,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<T, RequestError> {
        let (value, ..) = self.exchange_passing_over(request, limit).await?;
        Ok(value)
    }

    /// What [`Client::send_passing_over_within`] returns, with the status of
    /// the answer and its `ETag`, if any.
    async fn exchange_passing_over<T: DeserializeOwned + Send + 'static>(
        &self,
        request: RequestBuilder,
        limit: usize,
    ) -> Result<(T, StatusCode, Option<String>), RequestError> {
        self.respond(request, false, async move |mut response| {
            let status = response.status();
            let tag = entity_tag(&response);
            if length(&response).is_some_and(|length| length > limit) {
                return Err(RequestError::OversizedBody { status });
            }
            let (sender, chunks) = mpsc::channel(1);
            let reading = tokio::task::spawn_blocking(move || {
                let chunk = Bytes::new();
                serde_json::from_reader(BufReader::new(Arriving { chunks, chunk }))
            });
            let mut read = 0;
            while let Some(chunk) = response.chunk().await.map_err(transport)? {
                read += chunk.len();
                if read > limit {
                    return Err(RequestError::OversizedBody { status });
                }
                // The reading ends early at what is no `T`.
                if sender.send(chunk).await.is_err() {
                    break;
                }
            }
            drop(sender);
            match reading.await {
                Ok(read) => read
                    .map(|value| (value, status, tag))
                    .map_err(|error| RequestError::MalformedBody { status, error }),
                // The task is aborted by no one, so its error is a panic.
                Err(error) => resume_unwind(error.into_panic()),
            }
        })
        .await
    }

    /// Sends `request`, one of [`HttpClient`]'s downloads, authenticated, and
    /// returns a successful answer, whose body follows.
    async fn download(&self, request: RequestBuilder) -> Result<Download, RequestError> {
        self.respond(self.authorized(request), false, async |response| {
            Ok(Download {
                media_type: media_type(&response)
                    .unwrap_or("application/octet-stream")
                    .to_owned(),
                body: response.into(),
            })
        })
        .await
    }

    /// Sends `request` and returns a successful answer with a body of at
    /// most `limit` bytes; `repeatable` as [`Client::respond`] takes it.
    async fn exchange(
        &self,
        request: RequestBuilder,
        limit: usize,
        repeatable: bool,
    ) -> Result<Answer, RequestError> {
        let http = self.http.clone();
        self.respond(request, repeatable, async move |mut response| {
            let room = http.room_for(length(&response).unwrap_or(limit)).await;
            Ok(Answer {
                status: response.status(),
                tag: entity_tag(&response),
                body: read_whole(&mut response, limit).await?,
                _room: room,
            })
        })
        .await
    }

    /// What `request` was answered with, counted in [`REQUESTS`] by its
    /// outcome.
    async fn counted<T>(
        request: impl Future<Output = Result<T, RequestError>>,
    ) -> Result<T, RequestError> {
        let answered = request.await;
        let outcome = match &answered {
            Ok(_) => "answered",
            Err(error) => match error {
                RequestError::Problem(problem) if problem.status.is_client_error() => "refused",
                _ => "failed",
            },
        };
        REQUESTS.add(1, &[KeyValue::new("outcome", outcome)]);
        answered
    }

    /// Sends `request`, with the current trace context, as the global
    /// propagator of the OpenTelemetry API writes it, and returns what `read`
    /// makes of a successful answer, whose body it reads. As
    /// [`HttpClient::repeating`] says, the request is sent again when it is
    /// idempotent, or `repeatable`: one that has the effect of one request
    /// when it is sent again, though neither its method nor a header says so.
    /// `read` holds no reference: with one, the compiler would not see that the
    /// future is [`Send`] (rust-lang/rust, issue 110338).
    async fn respond<T>(
        &self,
        request: RequestBuilder,
        repeatable: bool,
        read: impl AsyncFn(Response) -> Result<T, RequestError>,
    ) -> Result<T, RequestError> {
        let mut trace = HeaderMap::new();
        global::get_text_map_propagator(|propagator| {
            propagator.inject(&mut HeaderInjector(&mut trace));
        });
        let (client, request) = request.headers(trace).build_split();
        // Boxed, or every future that waits for the kernel would hold its state.
        Self::counted(Box::pin(async {
            let mut request = request.map_err(transport)?;
            let repeats = self.http.repeats && (repeatable || repeats::is_idempotent(&request));
            let mut repeated = Repeats::new();
            let mut earlier: Option<RequestError> = None;
            loop {
                // `None` for a body that is sent as it is read, which is not repeated.
                let again = repeats.then(|| request.try_clone()).flatten();
                let (answered, busy) = match client.execute(request).await {
                    Ok(response) => {
                        let busy = repeated.after_busy(&response);
                        (Self::receive(response, &read).await, busy)
                    }
                    Err(error) => (Err(transport(error)), None),
                };
                let error = match answered {
                    Ok(answer) => return Ok(answer),
                    Err(error) => error,
                };
                let pause = busy.or_else(|| repeated.after_loss(&error));
                let Some((again, pause)) = again.zip(pause) else {
                    // What was sent before may have been carried out. A repeat
                    // that finds no connection does not say so, nor does one
                    // refused by a kernel that does not know it for a repeat:
                    // what the first did may be the reason. After a failed
                    // precondition the caller reads again, and sees.
                    let changed = error.is_refused_with(&ProblemCode::PreconditionFailed);
                    let stands = |earlier: &RequestError| {
                        error.is_unsent() || (repeatable && earlier.is_lost() && !changed)
                    };
                    return Err(earlier.filter(stands).unwrap_or(error));
                };
                tokio::time::sleep(pause).await;
                earlier = earlier.filter(RequestError::is_lost).or(Some(error));
                request = again;
            }
        }))
        .await
    }

    /// What `read` makes of `response` when it is a success, or the failure
    /// that it states.
    async fn receive<T>(
        mut response: Response,
        read: &impl AsyncFn(Response) -> Result<T, RequestError>,
    ) -> Result<T, RequestError> {
        let status = response.status();
        if status.is_success() {
            return read(response).await;
        }
        if !media_type(&response).is_some_and(|value| is_media_type(value, PROBLEM_MEDIA_TYPE)) {
            let (excerpt, cut) = read_body(&mut response, EXCERPT_BYTES).await?;
            let mut excerpt = String::from_utf8_lossy(&excerpt).into_owned();
            if cut {
                excerpt.push('…');
            }
            return Err(RequestError::UnexpectedResponse { status, excerpt });
        }
        let body = read_whole(&mut response, MAX_BODY_BYTES).await?;
        let problem: Problem = serde_json::from_slice(&body)
            .map_err(|error| RequestError::MalformedBody { status, error })?;
        Err(RequestError::Problem(problem))
    }
}

/// A file or a package as the kernel sends it, to pass on as it arrives.
#[derive(Debug)]
pub struct Download {
    /// Its media type, `application/octet-stream` when the kernel names none
    /// (RFC 9110, section 8.3).
    pub media_type: String,
    /// Its bytes, of which no more is held than is received at once. It
    /// fails when [`HttpClient::REQUEST_TIMEOUT`] passes between two parts,
    /// whether the kernel is late or whoever receives them.
    pub body: reqwest::Body,
}

/// The `If-Match` of a change made on the resource whatever it holds now
/// (RFC 9110, section 13.1.1), by a client that sets what it alone
/// decides.
pub const ANY_TAG: &str = "*";

/// A resource as the kernel answered it, with its entity tag, which a change
/// of it as read sends back as `If-Match`.
#[derive(Debug, Clone)]
pub struct Tagged<T> {
    /// The resource.
    pub value: T,
    /// Its `ETag`, quoted, as the header holds it.
    pub tag: String,
}

impl<T> Tagged<T> {
    /// `value`, as an answer of the status `status` held it, with the `tag`
    /// that the API describes beside it.
    fn of(value: T, status: StatusCode, tag: Option<String>) -> Result<Self, RequestError> {
        let tag = tag.ok_or_else(|| RequestError::UnexpectedResponse {
            status,
            excerpt: "an answer without the ETag the API describes".to_owned(),
        })?;
        Ok(Self { value, tag })
    }
}

/// The body of an answer, read on a blocking thread as its chunks arrive. It
/// ends with them, or once whoever sends them has gone.
struct Arriving {
    chunks: mpsc::Receiver<Bytes>,
    /// What is left of the chunk that came last.
    chunk: Bytes,
}

impl Read for Arriving {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.chunk.is_empty() {
            match self.chunks.blocking_recv() {
                Some(chunk) => self.chunk = chunk,
                None => return Ok(0),
            }
        }
        let length = buffer.len().min(self.chunk.len());
        self.chunk.copy_to_slice(&mut buffer[..length]);
        Ok(length)
    }
}

/// The media type of a JSON merge patch (RFC 7396), the body of a change.
const MERGE_PATCH_MEDIA_TYPE: &str = "application/merge-patch+json";

/// Writes `values` as one query parameter, separated by commas.
fn joined<T: Display, S: Serializer>(values: &&[T], serializer: S) -> Result<S::Ok, S::Error> {
    let values: Vec<String> = values.iter().map(ToString::to_string).collect();
    serializer.serialize_str(&values.join(","))
}

/// A successful answer of the kernel.
struct Answer {
    status: StatusCode,
    /// The `ETag` it carries, if any.
    tag: Option<String>,
    body: Vec<u8>,
    /// The room of the body, while it is held.
    _room: Option<OwnedSemaphorePermit>,
}

impl Answer {
    /// The `T` its body holds.
    fn read<T: DeserializeOwned>(&self) -> Result<T, RequestError> {
        serde_json::from_slice(&self.body).map_err(|error| RequestError::MalformedBody {
            status: self.status,
            error,
        })
    }
}

/// The failure `error`, whose URL loses its query: that of a list of attempts
/// names a candidate, and a caller logs what it is returned.
fn transport(mut error: reqwest::Error) -> RequestError {
    if let Some(url) = error.url_mut() {
        url.set_query(None);
    }
    RequestError::Transport(error)
}

/// The length of the body of `response`, if it is declared.
fn length(response: &Response) -> Option<usize> {
    usize::try_from(response.content_length()?).ok()
}

/// The value of the `ETag` header of `response`, if it has one.
fn entity_tag(response: &Response) -> Option<String> {
    let tag = response.headers().get(ETAG)?;
    tag.to_str().ok().map(str::to_owned)
}

/// The value of the `Content-Type` header of `response`, if it has one.
fn media_type(response: &Response) -> Option<&str> {
    response.headers().get(CONTENT_TYPE)?.to_str().ok()
}

/// Whether the `Content-Type` value `value` names `media_type`: its type and
/// subtype compared without regard to case, and its parameters ignored (RFC
/// 9110, section 8.3.1).
fn is_media_type(value: &str, media_type: &str) -> bool {
    value
        .split(';')
        .next()
        .is_some_and(|named| named.trim().eq_ignore_ascii_case(media_type))
}

/// The body of `response`, of at most `limit` bytes.
async fn read_whole(response: &mut Response, limit: usize) -> Result<Vec<u8>, RequestError> {
    let (body, cut) = read_body(response, limit).await?;
    if cut {
        return Err(RequestError::OversizedBody {
            status: response.status(),
        });
    }
    Ok(body)
}

/// Reads at most `limit` bytes of `response`'s body, and returns them with
/// whether more followed; what followed is left unread.
async fn read_body(response: &mut Response, limit: usize) -> Result<(Vec<u8>, bool), RequestError> {
    let mut body = Vec::with_capacity(length(response).unwrap_or(0).min(limit));
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        let room = limit - body.len();
        if chunk.len() > room {
            body.extend_from_slice(&chunk[..room]);
            return Ok((body, true));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((body, false))
}

#[cfg(test)]
mod tests {
    use serde::de::IgnoredAny;
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn a_media_type_is_compared_without_case_or_parameters() {
        for value in [
            "application/problem+json",
            "Application/Problem+JSON",
            "application/problem+json; charset=utf-8",
        ] {
            assert!(is_media_type(value, PROBLEM_MEDIA_TYPE), "{value}");
        }
        assert!(!is_media_type("application/json", PROBLEM_MEDIA_TYPE));
    }

    /// The kernel declares no length and answers without end, so that only
    /// the bytes that have arrived tell that they are too many.
    #[tokio::test]
    async fn an_answer_read_as_it_arrives_is_refused_past_its_limit() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = listener.local_addr().expect("an address");
        tokio::spawn(async move {
            let (mut answering, _) = listener.accept().await.expect("a request");
            answering
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n{")
                .await
                .expect("a head");
            while answering.write_all(&[b' '; 1024]).await.is_ok() {}
        });
        let client = Client::new(
            KernelUrl::new(Url::parse(&format!("http://{address}")).expect("a URL"))
                .expect("a kernel's URL"),
            ApiCredential::new(format!(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
                "0f".repeat(32)
            ))
            .expect("an API credential"),
        );
        let read = client
            .send_passing_over_within::<IgnoredAny>(client.get(&["content"]), 64 * 1024)
            .await;
        assert!(
            matches!(
                read,
                Err(RequestError::OversizedBody {
                    status: StatusCode::OK
                })
            ),
            "{read:?}"
        );
    }
}
