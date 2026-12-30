//! The kernel as the client of CAT engines, CAT 1.0: the HTTP client every
//! call to an engine or its token endpoint goes through, with its deadlines
//! and the addresses it refuses, and the access tokens it holds.

mod addresses;
mod binding;
pub(crate) mod calls;
mod credentials;
pub(crate) mod sections;
mod tokens;

pub(crate) use self::binding::{Stage, outcome_values};
pub(crate) use self::credentials::{CredentialKeys, CredentialsOpenError};

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use provatia_service::telemetry;
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::Notify;
use tower::{Layer, Service};

use self::addresses::{AddressCheckError, Addresses};
use self::binding::{CreatedSession, EngineIdentifier, SectionData};
use self::tokens::AccessTokens;
use crate::turns::Turns;

/// How long a call waits for its connection: time for a connection request
/// retransmitted at 1, 3, and 7 seconds (RFC 6298, sections 2.1 and 5.5),
/// as `specs/kernel/adaptive-delivery` "Bounded engine calls" states.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a call waits for its whole answer once its connection is made:
/// the longest wait between the retries of a failed call, as "Bounded
/// engine calls" states.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

/// The total timeout every request has, [`CONNECT_TIMEOUT`] and
/// [`ANSWER_TIMEOUT`] together.
const CALL_TIMEOUT: Duration = CONNECT_TIMEOUT.saturating_add(ANSWER_TIMEOUT);

/// The root path of the binding's endpoints (section 2.2), which follows
/// an engine's URL (interpretation INT-066).
const ROOT: [&str; 3] = ["ims", "cat", "v1p0"];

/// The bytes the kernel reads of an engine's answer, past which the answer
/// is refused: the item pool of a section of thousands of items, or the
/// outcome variables of a stage, fit in them.
const MAX_ANSWER_BYTES: usize = 1024 * 1024;

tokio::task_local! {
    /// Where the connection of the call the task sends reports that it is
    /// made, which starts the call's [`ANSWER_TIMEOUT`].
    static CONNECTED: Arc<Notify>;
}

/// The kernel's client of CAT engines, which an instance shares between
/// its requests and workers.
#[derive(Debug)]
pub(crate) struct CatEngines {
    http: reqwest::Client,
    addresses: Addresses,
    tokens: AccessTokens,
    /// The room for the files of the adaptive sections being created, at
    /// most [`sections::MAX_HELD_SECTION_FILE_BYTES`].
    section_files: Turns,
}

impl CatEngines {
    /// A client that refuses insecure and internal addresses unless
    /// `allow_insecure` holds, as its operator configured it.
    ///
    /// # Errors
    ///
    /// Returns the error of building the HTTP client, as when the system's
    /// root certificates cannot be loaded.
    pub(crate) fn new(allow_insecure: bool) -> Result<Self, reqwest::Error> {
        let addresses = Addresses::new(allow_insecure);
        // No proxy is used, so the addresses the client connects to are
        // the ones its resolver checked. No connection is kept for another
        // call, so each call's connection reports when it is made, which
        // starts the call's answer timeout.
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(CALL_TIMEOUT)
            .pool_max_idle_per_host(0)
            .connector_layer(ConnectionReport)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .dns_resolver(addresses.resolver())
            .build()?;
        Ok(Self {
            http,
            addresses,
            tokens: AccessTokens::default(),
            section_files: Turns::new(sections::MAX_HELD_SECTION_FILE_BYTES),
        })
    }

    /// An access token that the token endpoint of `credentials` grants, held
    /// for them from then on until it expires.
    ///
    /// # Errors
    ///
    /// Refuses a token endpoint whose address is refused, without a
    /// request, and returns why the token endpoint granted no bearer token.
    async fn grant(&self, credentials: &Credentials) -> Result<String, EngineCallError> {
        self.addresses
            .check(&credentials.token_endpoint)
            .map_err(EngineCallFailure::Refused)?;
        let requested = Instant::now();
        let granted = tokens::request(&self.http, credentials).await?;
        self.tokens
            .hold(credentials, &granted.token, (requested, granted.lifetime));
        Ok(granted.token)
    }

    /// The authorization of calls to `engine` with `credentials`: an access
    /// token for them, which the calls carry, and which is asked for when
    /// none is held.
    ///
    /// # Errors
    ///
    /// Refuses an engine or token endpoint whose address is refused,
    /// without a request, and returns why the token endpoint granted no
    /// bearer token.
    pub(crate) async fn authorize<'a>(
        &self,
        engine: &'a Url,
        credentials: &'a Credentials,
    ) -> Result<Authorized<'a>, EngineCallError> {
        let token = if let Some(token) = self.tokens.held(credentials) {
            self.addresses
                .check(engine)
                .map_err(EngineCallFailure::Refused)?;
            token
        } else {
            self.addresses
                .check_resolved(engine)
                .await
                .map_err(EngineCallFailure::Refused)?;
            self.grant(credentials)
                .await
                .map_err(|error| EngineCallError {
                    party: Party::TokenEndpoint,
                    ..error
                })?
        };
        Ok(Authorized {
            engine,
            credentials,
            token,
        })
    }

    /// Creates the section of `data` on the engine `authorized` reaches
    /// (Create Section), and returns the identifier the engine gave it.
    ///
    /// # Errors
    ///
    /// Returns why the call failed, its answer included.
    async fn create_section(
        &self,
        authorized: &Authorized<'_>,
        data: &SectionData,
    ) -> Result<EngineIdentifier, EngineCallError> {
        let body = binding::section(data);
        let (status, answer) = self
            .call(authorized, Method::POST, &["sections"], Some(&body))
            .await?;
        answer
            .as_deref()
            .and_then(binding::created_section)
            .ok_or_else(|| EngineCallFailure::Answer(status).into())
    }

    /// The identifiers of the item pool of the section `section` on the
    /// engine `authorized` reaches (Get Section).
    ///
    /// # Errors
    ///
    /// Returns why the call failed, its answer included.
    async fn get_section(
        &self,
        authorized: &Authorized<'_>,
        section: &str,
    ) -> Result<Vec<String>, EngineCallError> {
        let (status, answer) = self
            .call(
                authorized,
                Method::GET,
                &["sections", section],
                None::<&Value>,
            )
            .await?;
        answer
            .as_deref()
            .and_then(binding::section_items)
            .ok_or_else(|| EngineCallFailure::Answer(status).into())
    }

    /// Creates a candidate session of the section `section` on the engine
    /// `authorized` reaches (Create Session), sending the PNP document
    /// `pnp_document` when there is one, and returns the session with its
    /// first stage.
    ///
    /// # Errors
    ///
    /// Returns why the call failed, its answer included: an answer that
    /// names the session it created but is otherwise not of the form the
    /// call expects is [`EngineCallFailure::Session`].
    pub(crate) async fn create_session(
        &self,
        authorized: &Authorized<'_>,
        section: &str,
        pnp_document: Option<&str>,
    ) -> Result<CreatedSession, EngineCallError> {
        let body = binding::session(pnp_document);
        let (status, answer) = self
            .call(
                authorized,
                Method::POST,
                &["sections", section, "sessions"],
                Some(&body),
            )
            .await?;
        let answer = answer.ok_or(EngineCallFailure::Answer(status))?;
        binding::created_session(&answer).ok_or_else(|| {
            match binding::session_identifier(&answer) {
                Some(session) => EngineCallFailure::Session { status, session },
                None => EngineCallFailure::Answer(status),
            }
            .into()
        })
    }

    /// Submits the item results `item_results`, an array of the binding's
    /// `ItemResult`, of the session `session` of the section `section` on
    /// the engine `authorized` reaches (Submit Results), with the session
    /// state `session_state` the engine last answered, and returns the next
    /// stage.
    ///
    /// # Errors
    ///
    /// Returns why the call failed, its answer included.
    pub(crate) async fn submit_results(
        &self,
        authorized: &Authorized<'_>,
        (section, session): (&str, &str),
        item_results: &Value,
        session_state: Option<&str>,
    ) -> Result<Stage, EngineCallError> {
        let body = binding::results(item_results, session_state);
        let path = ["sections", section, "sessions", session, "results"];
        let (status, answer) = self
            .call(authorized, Method::POST, &path, Some(&body))
            .await?;
        answer
            .as_deref()
            .and_then(binding::next_stage)
            .ok_or_else(|| EngineCallFailure::Answer(status).into())
    }

    /// Ends the session `session` of the section `section` on the engine
    /// `authorized` reaches (End Session); an engine that answers that it
    /// knows no such session has ended it already (interpretation INT-070).
    ///
    /// # Errors
    ///
    /// Returns why the call failed.
    pub(crate) async fn end_session(
        &self,
        authorized: &Authorized<'_>,
        (section, session): (&str, &str),
    ) -> Result<(), EngineCallError> {
        let path = ["sections", section, "sessions", session];
        ended(
            self.call(authorized, Method::DELETE, &path, None::<&Value>)
                .await,
        )
    }

    /// Ends the section `section` on the engine `authorized` reaches (End
    /// Section); an engine that answers that it knows no such section has
    /// ended it already (interpretation INT-070).
    ///
    /// # Errors
    ///
    /// Returns why the call failed.
    pub(crate) async fn end_section(
        &self,
        authorized: &Authorized<'_>,
        section: &str,
    ) -> Result<(), EngineCallError> {
        let path = ["sections", section];
        ended(
            self.call(authorized, Method::DELETE, &path, None::<&Value>)
                .await,
        )
    }

    /// Sends `method` to the endpoint whose path in the binding is `path`
    /// of the engine `authorized` reaches, with its access token and the
    /// JSON `body`, and returns the status and body of an answer with a
    /// success status, or `None` for a body larger than
    /// [`MAX_ANSWER_BYTES`]. An answer that refuses the access token lets
    /// go of it, so that the next call asks for another.
    async fn call(
        &self,
        authorized: &Authorized<'_>,
        method: Method,
        path: &[&str],
        body: Option<&(impl Serialize + Sync)>,
    ) -> Result<(StatusCode, Option<Vec<u8>>), EngineCallError> {
        let url = endpoint(authorized.engine, path)?;
        let mut request = self
            .http
            .request(method, url)
            .bearer_auth(&authorized.token);
        if let Some(body) = body {
            request = request.json(body);
        }
        let answered = answer(request, MAX_ANSWER_BYTES).await;
        if let Err(EngineCallError {
            failure: EngineCallFailure::Status(StatusCode::UNAUTHORIZED),
            ..
        }) = answered
        {
            self.tokens.forget(authorized.credentials);
        }
        answered
    }
}

/// What calls to one CAT engine are sent with: the engine's URL, its
/// credentials, and an access token granted for them.
pub(crate) struct Authorized<'a> {
    engine: &'a Url,
    credentials: &'a Credentials,
    token: String,
}

impl fmt::Debug for Authorized<'_> {
    /// Names the engine and the credentials without the access token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Authorized")
            .field("engine", &self.engine.as_str())
            .field("credentials", &self.credentials)
            .finish_non_exhaustive()
    }
}

/// The CAT engine credentials of a delivery for one engine: an OAuth 2.0
/// client, its secret, and the token endpoint that grants access tokens to
/// it.
#[cfg_attr(test, derive(PartialEq, Eq))]
pub(crate) struct Credentials {
    /// The client identifier.
    pub(crate) client_id: String,
    /// The client's secret.
    pub(crate) client_secret: String,
    /// The token endpoint.
    pub(crate) token_endpoint: Url,
}

impl fmt::Debug for Credentials {
    /// Names the client and the token endpoint without the secret.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("client_id", &self.client_id)
            .field("token_endpoint", &self.token_endpoint.as_str())
            .finish_non_exhaustive()
    }
}

/// Whom a call that failed was to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Party {
    /// The CAT engine.
    Engine,
    /// The token endpoint of the engine's credentials, asked for an access
    /// token.
    TokenEndpoint,
}

/// A call to a CAT engine or its token endpoint that failed. No variant
/// keeps an answer's body, which may hold a token or the engine's text.
#[derive(Debug)]
pub(crate) struct EngineCallError {
    /// Whom the call was to.
    pub(crate) party: Party,
    /// Whether no request was sent, none was answered, or the answer could
    /// not be used.
    pub(crate) failure: EngineCallFailure,
}

impl EngineCallError {
    /// Whether the engine refuses the request itself, and would again: as a
    /// bad one, with 400, or of a session that it has ended, with 404 (CAT 1.0
    /// REST binding, section 2.4).
    pub(crate) fn is_refusal(&self) -> bool {
        matches!(
            self,
            Self {
                party: Party::Engine,
                failure: EngineCallFailure::Status(StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND),
            }
        )
    }
}

/// Why a call to a CAT engine or its token endpoint failed.
#[derive(Debug)]
pub(crate) enum EngineCallFailure {
    /// The URL is not one the kernel calls, so no request was sent.
    Refused(AddressCheckError),
    /// No answer came: the connection or the request failed, or timed out.
    Transport(reqwest::Error),
    /// The answer was not read within 30 seconds of the connection.
    Unanswered,
    /// The answer has an error status.
    Status(StatusCode),
    /// The answer, with this success status, is larger than the kernel
    /// reads or is not of the form the call expects.
    Answer(StatusCode),
    /// The answer to Create Session, with this success status, names the
    /// session the engine created, but is otherwise not of the form the
    /// call expects.
    Session {
        /// The status of the answer.
        status: StatusCode,
        /// The session it names.
        session: EngineIdentifier,
    },
}

impl EngineCallFailure {
    /// The failure of a request that brought no answer, which is a refused
    /// address when the resolver refused the host's addresses.
    fn from_transport(error: reqwest::Error) -> Self {
        let mut source = std::error::Error::source(&error);
        while let Some(cause) = source {
            if let Some(refusal) = cause.downcast_ref::<AddressCheckError>() {
                return EngineCallFailure::Refused(*refusal);
            }
            source = cause.source();
        }
        EngineCallFailure::Transport(error)
    }
}

impl fmt::Display for EngineCallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let call = match self.party {
            Party::Engine => "the call",
            Party::TokenEndpoint => "the access token request",
        };
        match &self.failure {
            EngineCallFailure::Refused(_) => write!(f, "{call} was not sent"),
            EngineCallFailure::Transport(_) => write!(f, "{call} brought no answer"),
            EngineCallFailure::Unanswered => write!(
                f,
                "the answer to {call} was not read within {} s of its connection",
                ANSWER_TIMEOUT.as_secs()
            ),
            EngineCallFailure::Status(status) => {
                write!(f, "{call} was answered with the status {status}")
            }
            EngineCallFailure::Answer(status) => write!(
                f,
                "the answer to {call}, with the status {status}, is not one the kernel reads"
            ),
            EngineCallFailure::Session { status, session } => write!(
                f,
                "the answer to Create Session, with the status {status}, names the session {} \
                 but is not otherwise one the kernel reads",
                session.as_str()
            ),
        }
    }
}

impl std::error::Error for EngineCallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.failure {
            EngineCallFailure::Refused(error) => Some(error),
            EngineCallFailure::Transport(error) => Some(error),
            EngineCallFailure::Unanswered
            | EngineCallFailure::Status(_)
            | EngineCallFailure::Answer(_)
            | EngineCallFailure::Session { .. } => None,
        }
    }
}

impl From<EngineCallFailure> for EngineCallError {
    /// The failure of a call to the engine; the client names the token
    /// endpoint for the failures of an access token request.
    fn from(failure: EngineCallFailure) -> Self {
        Self {
            party: Party::Engine,
            failure,
        }
    }
}

/// The layer of the HTTP client's connector that reports, to the call
/// whose task makes a connection, when the connection is made.
#[derive(Clone)]
struct ConnectionReport;

impl<S> Layer<S> for ConnectionReport {
    type Service = ReportedConnector<S>;

    fn layer(&self, connector: S) -> ReportedConnector<S> {
        ReportedConnector(connector)
    }
}

/// A connector whose connections report when they are made, as
/// [`ConnectionReport`] states.
#[derive(Clone)]
struct ReportedConnector<S>(S);

impl<S, R> Service<R> for ReportedConnector<S>
where
    S: Service<R>,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<S::Response, S::Error>> + Send>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        self.0.poll_ready(context)
    }

    fn call(&mut self, destination: R) -> Self::Future {
        // A client that keeps no connection connects within the task of the
        // call that needs the connection, which set where to report it.
        let connected = CONNECTED.try_with(Arc::clone).ok();
        let connecting = self.0.call(destination);
        Box::pin(async move {
            let connection = connecting.await?;
            if let Some(connected) = connected {
                connected.notify_one();
            }
            Ok(connection)
        })
    }
}

/// The status and body of the answer to `request`, sent with the current
/// trace context, of which no more than `limit` bytes are read, the body
/// `None` when it holds more; an answer not read within [`ANSWER_TIMEOUT`]
/// of the request's connection fails.
///
/// # Errors
///
/// Returns why no answer came, and an answer with an error status, whose
/// body, the other party's text, is not read.
async fn answer(
    request: RequestBuilder,
    limit: usize,
) -> Result<(StatusCode, Option<Vec<u8>>), EngineCallError> {
    let connected = Arc::new(Notify::new());
    let exchange = async {
        let response = request
            .headers(telemetry::trace_headers())
            .send()
            .await
            .map_err(EngineCallFailure::from_transport)?;
        let status = response.status();
        if !status.is_success() {
            return Err(EngineCallFailure::Status(status).into());
        }
        Ok((status, read_bounded(response, limit).await?))
    };
    let deadline = async {
        connected.notified().await;
        tokio::time::sleep(ANSWER_TIMEOUT).await;
    };
    CONNECTED
        .scope(Arc::clone(&connected), async {
            tokio::select! {
                answered = exchange => answered,
                () = deadline => Err(EngineCallFailure::Unanswered.into()),
            }
        })
        .await
}

/// The body of `response`, or `None` when it holds more than `limit` bytes,
/// of which no more than `limit` are read.
async fn read_bounded(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Option<Vec<u8>>, EngineCallError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(EngineCallFailure::from_transport)?
    {
        if chunk.len() > limit - body.len() {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

/// The URL of the endpoint of `engine` whose path in the binding is `path`:
/// the engine's URL without a trailing `/`, query, or fragment, which no
/// endpoint takes (section 2.3), followed by the binding's root and the
/// path, each segment percent-encoded (interpretation INT-066).
fn endpoint(engine: &Url, path: &[&str]) -> Result<Url, EngineCallError> {
    let mut url = engine.clone();
    url.set_query(None);
    url.set_fragment(None);
    url.path_segments_mut()
        // An HTTP or HTTPS URL, the only ones the addresses allow, always
        // has a path.
        .map_err(|()| EngineCallFailure::Refused(AddressCheckError::NotHttps))?
        .pop_if_empty()
        .extend(ROOT.iter().chain(path));
    Ok(url)
}

/// The outcome of an ending call whose answer was `answered`: the session
/// or section is ended once the engine accepts the call, or answers that it
/// knows no such session or section (interpretation INT-070).
fn ended(
    answered: Result<(StatusCode, Option<Vec<u8>>), EngineCallError>,
) -> Result<(), EngineCallError> {
    match answered {
        Ok(_)
        | Err(EngineCallError {
            failure: EngineCallFailure::Status(StatusCode::NOT_FOUND),
            ..
        }) => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kernel/adaptive-delivery#Engine on an internal address
    #[tokio::test]
    async fn a_call_with_a_token_held_refuses_an_engine_whose_name_leads_to_an_internal_address() {
        let engines = CatEngines::new(false).expect("the client is built");
        let url = |text: &str| Url::parse(text).expect("a URL");
        let engine = url("https://localhost/engine");
        let credentials = Credentials {
            client_id: "kernel".to_owned(),
            client_secret: "secret".to_owned(),
            token_endpoint: url("https://cat.example/token"),
        };
        let lifetime = Duration::from_hours(1);
        engines
            .tokens
            .hold(&credentials, "token", (Instant::now(), Some(lifetime)));
        let authorized = engines
            .authorize(&engine, &credentials)
            .await
            .expect("a token is held");
        let refused = engines.get_section(&authorized, "section-1").await;
        assert!(
            matches!(
                refused,
                Err(EngineCallError {
                    failure: EngineCallFailure::Refused(AddressCheckError::Internal),
                    ..
                })
            ),
            "{refused:?}"
        );
    }
}
