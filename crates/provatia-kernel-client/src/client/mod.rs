//! The client, and how it sends a request and reads its answer. The requests
//! and the representations they exchange stand in the modules, by what they
//! are about. A representation holds the members this client reads, and
//! ignores the others, so a later kernel may add some.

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

pub use self::attempts::{
    Attempt, AttemptQuery, AttemptState, Break, CandidateSessionToken, EarlierTokens, Erasure,
    RemainingTime, StartAttempt, StartedAttempt, SuspensionReason, TrailActor, TrailEntry,
    TrailKind,
};
pub use self::content::{
    AdaptiveSectionDescription, BaseType, Cardinality, ContentDescription, ContentKind,
    ContentObject, ContentOrder, ContentQuery, ContentSummary, ContextVariableDescription,
    ExportContent, ExportedItem, ExternalScored, Import, ItemToPlace, ListQuery,
    MisfitRuleDescription, NavigationMode, OutcomeDescription, PartStructure, PinnedItem,
    PlacedItem, PlacedSection, ReferringContent, Root, SectionStructure, SectionToPlace,
    SubmissionMode, TestQuery, TestStructure, TestSummary, TimeLimits, Topic,
    VendorExtensionDescription,
};
pub use self::credential::{RequestCredential, Scope};
pub use self::deliveries::{
    CatEngineCredentials, CreateDelivery, Delivery, DeliveryEnd, DeliveryQuery, DeliveryState,
    ItemVersion, RescoringProgress, ReviewPolicy, SafeExamBrowserKeys, ScheduledPart,
    UpdateDelivery,
};
pub use self::events::{
    Event, EventActor, EventPage, EventQuery, EventResource, EventState, EventType, EventWait,
};
use self::repeats::Repeats;
pub use self::results::{
    AttemptResult, ItemAnswer, ItemProcessing, ItemScores, LeftOut, LeftOutReason, OutcomeScore,
    PresentedStimulus, QtiValue, RecordedItem, ResultItem, ResultQuery, ResultStatus,
    RevisionChange, RevisionReason, RoleView, ScoredItem, ScoredOutcome, SupplyScores,
};
use crate::connection::{ApiCredential, KernelUrl};
use crate::error::{Problem, RequestError};

/// Maximum response body the client reads, in bytes, for an answer no
/// other bound below covers: a page of 100 events of under a kibibyte each
/// stays well within it, and a kernel answering without end cannot exhaust
/// the client's memory.
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Maximum page of attempts or deliveries the client reads, in bytes, chosen:
/// 100 attempts, each with the time left in its timed units, or 100
/// deliveries, each with the item versions its rescorings put in place. An
/// attempt read alone holds its PNP document of up to 64 KiB too.
const MAX_ATTEMPT_PAGE_BYTES: usize = 8 * 1024 * 1024;

/// Maximum answer the client reads as it arrives and passes over in part, in
/// bytes, chosen: more than an item of the 100 MB a file of a package may
/// have, which JSON writes in at most twice its bytes, with its stimuli and
/// the 4 MiB of responses the kernel records, so that a kernel answering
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
        .build()
});

/// The HTTP client a [`Client`] sends its requests through, with a connect
/// timeout and a request timeout. Clients of several API credentials, and
/// requests to other services, may share one and its connections. It follows
/// no redirect, which would send a request where nobody configured, or turn
/// a `POST` into a `GET` that is answered in its place.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::{ApiCredential, Client, HttpClient, KernelUrl};
/// use reqwest::Url;
///
/// let http = HttpClient::new();
/// let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
/// let client = Client::with_http_client(
///     http.clone(),
///     KernelUrl::new(Url::parse("http://127.0.0.1:8080")?)?,
///     ApiCredential::new(secret)?,
/// );
/// let learning_platform = http.reqwest().get("https://platform.example/jwks");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct HttpClient {
    requests: reqwest::Client,
    /// The client of downloads, whose timeout is of each part.
    downloads: reqwest::Client,
    /// What is left of [`MAX_HELD_BYTES`].
    room: Arc<Semaphore>,
    /// Whether a request answered with 503 is sent again, as
    /// [`HttpClient::repeating`] says.
    repeats: bool,
}

impl HttpClient {
    /// The connect timeout of a request.
    pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

    /// The timeout of a request, from sending it to reading its response.
    /// A waiting read of the event log adds its wait.
    /// A [`Download`] has it for its head, and again for each part of its
    /// body, since whoever receives it sets how long the whole takes.
    pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

    /// An HTTP client with [`HttpClient::CONNECT_TIMEOUT`] and
    /// [`HttpClient::REQUEST_TIMEOUT`].
    ///
    /// # Panics
    ///
    /// Panics if the TLS backend cannot be initialised.
    ///
    /// # Examples
    ///
    /// ```
    /// let http = provatia_kernel_client::HttpClient::new();
    /// ```
    #[must_use]
    pub fn new() -> Self {
        let client = |timeouts: reqwest::ClientBuilder| {
            timeouts
                .connect_timeout(Self::CONNECT_TIMEOUT)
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

    /// This HTTP client, with which a [`Client`] sends a request again that
    /// the kernel, or a proxy before it, answered with 503 Service
    /// Unavailable, as when it is overloaded: one whose repeat has the effect
    /// of one request, that is a read, a request with an `Idempotency-Key`,
    /// the start of an attempt, or the issue of a candidate session token
    /// that revokes the earlier ones. It waits the time of the answer's
    /// `Retry-After`, in seconds or until its date, and then a pause drawn
    /// from above half a ceiling up to it, from 1 s doubling to 8 s, so that
    /// clients told the same time send apart; and it sends the request again
    /// only while that begins within [`HttpClient::REQUEST_TIMEOUT`] of the
    /// first send.
    ///
    /// # Examples
    ///
    /// ```
    /// let http = provatia_kernel_client::HttpClient::new().repeating();
    /// ```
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
///
/// # Examples
///
/// ```no_run
/// use provatia_kernel_client::{
///     ApiCredential, CandidateId, Client, DeliveryId, KernelUrl, StartAttempt,
/// };
/// use reqwest::Url;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let client = Client::new(
///     KernelUrl::new(Url::parse("https://kernel.example")?)?,
///     ApiCredential::new(std::env::var("PROVATIA_CREDENTIAL")?)?,
/// );
/// let delivery = DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned());
/// let candidate = CandidateId::from("candidate-7f3a".to_owned());
/// let started = client.start_attempt(&delivery, &StartAttempt::of(&candidate)).await?;
/// println!("attempt {}", started.attempt.id);
/// # Ok(())
/// # }
/// ```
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
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{ApiCredential, Client, KernelUrl};
    /// use reqwest::Url;
    ///
    /// let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
    /// let client = Client::new(
    ///     KernelUrl::new(Url::parse("http://127.0.0.1:8080")?)?,
    ///     ApiCredential::new(secret)?,
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn new(base: KernelUrl, credential: ApiCredential) -> Self {
        Self::with_http_client(HttpClient::new(), base, credential)
    }

    /// A client like [`Client::new`] that sends its requests through
    /// `http`, whose connections it shares with other users of `http`.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{ApiCredential, Client, HttpClient, KernelUrl};
    /// use reqwest::Url;
    ///
    /// let http = HttpClient::new();
    /// let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
    /// let client = Client::with_http_client(
    ///     http,
    ///     KernelUrl::new(Url::parse("http://127.0.0.1:8080")?)?,
    ///     ApiCredential::new(secret)?,
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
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
        let value = answer.read()?;
        let tag = answer.tag.ok_or_else(|| RequestError::UnexpectedResponse {
            status: answer.status,
            excerpt: "an answer without the ETag the API describes".to_owned(),
        })?;
        Ok(Tagged { value, tag })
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
        Self::counted(async {
            let mut response = self.respond(request, false).await?;
            let status = response.status();
            if length(&response).is_some_and(|length| length > limit) {
                return Err(RequestError::OversizedBody { status });
            }
            let (sender, chunks) = mpsc::channel(1);
            let reading = tokio::task::spawn_blocking(move || {
                let chunk = Bytes::new();
                serde_json::from_reader(BufReader::new(Arriving { chunks, chunk }))
            });
            let mut read = 0;
            while let Some(chunk) = response.chunk().await.map_err(RequestError::Transport)? {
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
                Ok(read) => read.map_err(|error| RequestError::MalformedBody { status, error }),
                // The task is aborted by no one, so its error is a panic.
                Err(error) => resume_unwind(error.into_panic()),
            }
        })
        .await
    }

    /// Sends `request`, one of [`HttpClient`]'s downloads, authenticated, and
    /// returns a successful answer, whose body follows.
    async fn download(&self, request: RequestBuilder) -> Result<Download, RequestError> {
        let response = Self::counted(self.respond(self.authorized(request), false)).await?;
        Ok(Download {
            media_type: media_type(&response)
                .unwrap_or("application/octet-stream")
                .to_owned(),
            body: response.into(),
        })
    }

    /// Sends `request` and returns a successful answer with a body of at
    /// most `limit` bytes; `repeatable` as [`Client::respond`] takes it.
    async fn exchange(
        &self,
        request: RequestBuilder,
        limit: usize,
        repeatable: bool,
    ) -> Result<Answer, RequestError> {
        Self::counted(async {
            let mut response = self.respond(request, repeatable).await?;
            let room = self.http.room_for(length(&response).unwrap_or(limit)).await;
            let tag = response
                .headers()
                .get(ETAG)
                .and_then(|tag| tag.to_str().ok())
                .map(str::to_owned);
            Ok(Answer {
                status: response.status(),
                tag,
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
    /// propagator of the OpenTelemetry API writes it, and returns a successful
    /// answer, its body not read. Where [`HttpClient::repeating`]
    /// says, a request answered with 503 is sent again when it is
    /// idempotent, or `repeatable`: a `POST` the kernel's description says
    /// has the effect of one request when it is sent again.
    async fn respond(
        &self,
        request: RequestBuilder,
        repeatable: bool,
    ) -> Result<Response, RequestError> {
        let mut trace = HeaderMap::new();
        global::get_text_map_propagator(|propagator| {
            propagator.inject(&mut HeaderInjector(&mut trace));
        });
        let (client, request) = request.headers(trace).build_split();
        let mut request = request.map_err(RequestError::Transport)?;
        let repeats = self.http.repeats && (repeatable || repeats::is_idempotent(&request));
        let mut repeated = Repeats::new();
        let mut response = loop {
            // `None` for a body that is sent as it is read, which is not repeated.
            let again = repeats.then(|| request.try_clone()).flatten();
            let response = client
                .execute(request)
                .await
                .map_err(RequestError::Transport)?;
            match again.zip(repeated.pause(&response)) {
                Some((again, pause)) => {
                    tokio::time::sleep(pause).await;
                    request = again;
                }
                None => break response,
            }
        };
        let status = response.status();
        if status.is_success() {
            return Ok(response);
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

/// The length of the body of `response`, if it is declared.
fn length(response: &Response) -> Option<usize> {
    usize::try_from(response.content_length()?).ok()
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
    while let Some(chunk) = response.chunk().await.map_err(RequestError::Transport)? {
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
