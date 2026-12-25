//! The engine, the client it has registered, and what it has received.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use provatia_service_testing::LocalServer;
use reqwest::Url;
use serde_json::Value;
use time::OffsetDateTime;
use tokio::net::TcpListener;
use tokio::sync::{Notify, Semaphore};

use crate::endpoints;
use crate::settings::SectionSettings;

/// The client identifier the engine has registered: the kernel's.
pub const CLIENT_ID: &str = "test-cat-client";

/// The secret of the registered client. Its `+` and `/` are written as
/// `%2B` and `%2F` in the HTTP Basic credentials of a client that encodes
/// them as RFC 6749, section 2.3.1, requires, so that one which does not
/// is refused.
pub const CLIENT_SECRET: &str = "s3cr3t+key/9";

/// How long an access token is valid unless a test sets another lifetime:
/// the 3600 s the CAT 1.0 REST binding, section 4.2, recommends.
const ACCESS_TOKEN_LIFETIME: Duration = Duration::from_hours(1);

/// How long [`TestCatEngine::received_until`] waits at most for the
/// requests it expects.
const MAX_RECEIVED_WAIT: Duration = Duration::from_secs(30);

/// A request the engine answers: the token endpoint's, or an operation of
/// the CAT 1.0 REST binding, section 2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    /// An access token request, RFC 6749, section 4.4.2.
    Token,
    /// `createSection`.
    CreateSection,
    /// `getSection`.
    GetSection,
    /// `createSession`.
    CreateSession,
    /// `submitResults`.
    SubmitResults,
    /// `endSession`.
    EndSession,
    /// `endSection`.
    EndSection,
}

impl Operation {
    /// The operation whose identifier in the binding, as its Table 2.1
    /// names it, is `id`, such as `createSession`; the token endpoint has
    /// none.
    #[must_use]
    pub(crate) fn from_binding_id(id: &str) -> Option<Self> {
        match id {
            "createSection" => Some(Operation::CreateSection),
            "getSection" => Some(Operation::GetSection),
            "createSession" => Some(Operation::CreateSession),
            "submitResults" => Some(Operation::SubmitResults),
            "endSession" => Some(Operation::EndSession),
            "endSection" => Some(Operation::EndSection),
            _ => None,
        }
    }
}

/// What the engine does with a request in the place of its scripted
/// answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Injection {
    /// Answers with this error status, and with the error response of RFC
    /// 6749, section 5.2, to an access token request, or else the binding's
    /// `imsx_StatusInfo`, changing nothing.
    Status(StatusCode),
    /// Answers with this JSON body and the status of the operation's
    /// success, changing nothing: an answer a client cannot accept, such as
    /// a stage that names an item outside the pool.
    Answer(Value),
    /// Does what the request asks, and answers with this error status in the
    /// place of the answer, which is lost on its way, as behind a gateway.
    Lost(StatusCode),
}

/// A request the engine received, with the status it answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    /// What the request asked for.
    pub operation: Operation,
    /// The section its path names, for an operation on a section.
    pub section: Option<String>,
    /// The session its path names, for an operation on a session.
    pub session: Option<String>,
    /// Its body: a JSON body as sent, the form parameters of an access token
    /// request as a JSON object of strings, or `Value::Null` for no body or
    /// one that is not JSON.
    pub body: Value,
    /// When the engine received it, by the system's clock.
    pub received_at: OffsetDateTime,
    /// The status of the answer the engine decided, which it sends at once,
    /// or once a release lets it go when the engine holds it.
    pub status: StatusCode,
}

/// A CAT engine on a local port of the test's process, which stops serving
/// when dropped. It serves the binding's endpoints under its base URL
/// followed by `/ims/cat/v1p0`, and its token endpoint at `token`.
#[derive(Debug)]
pub struct TestCatEngine {
    server: LocalServer,
    ledger: Arc<Mutex<Ledger>>,
}

impl TestCatEngine {
    /// An engine on a port of `127.0.0.1` that the system chooses, which has
    /// registered the client [`CLIENT_ID`] with the secret
    /// [`CLIENT_SECRET`].
    ///
    /// # Panics
    ///
    /// Panics if no local port can be bound or the server cannot start.
    pub async fn start() -> Self {
        let ledger = Arc::new(Mutex::new(Ledger::new()));
        let app = endpoints::router(Arc::clone(&ledger));
        Self {
            server: LocalServer::start(future::ready(app)).await,
            ledger,
        }
    }

    /// The engine's base URL, the prefix a test's `qti-adaptive-engine-ref`
    /// names: `http://`, its address, and the path `/`.
    #[must_use]
    pub fn url(&self) -> &Url {
        self.server.url()
    }

    /// The URL of the engine's token endpoint.
    ///
    /// # Panics
    ///
    /// Panics if the base URL cannot be joined with a path, which an
    /// `http` URL always can.
    #[must_use]
    pub fn token_url(&self) -> Url {
        self.url().join("token").expect("a path joins the base URL")
    }

    /// Registers the client with the secret `secret` in place of its
    /// earlier one, as when the secret is replaced.
    pub fn set_client_secret(&self, secret: &str) {
        secret.clone_into(&mut lock(&self.ledger).client_secret);
    }

    /// Forgets every access token the engine issued, as an engine that keeps
    /// them in its memory does when it is started again.
    pub fn forget_access_tokens(&self) {
        lock(&self.ledger).access_tokens.clear();
    }

    /// Makes the access tokens the engine issues from now on valid for
    /// `lifetime`, in whole seconds, as their `expires_in` states.
    pub fn set_token_lifetime(&self, lifetime: Duration) {
        lock(&self.ledger).token_lifetime = lifetime;
    }

    /// Applies `injections`, in order, one each to the next requests for
    /// `operation`, after those injected before.
    pub fn inject(&self, operation: Operation, injections: impl IntoIterator<Item = Injection>) {
        lock(&self.ledger).queue(operation, injections);
    }

    /// Applies `injection` to every request for `operation` that no
    /// injection queued by [`Self::inject`] is left for, until
    /// [`Self::clear`].
    pub fn inject_always(&self, operation: Operation, injection: Injection) {
        lock(&self.ledger)
            .injections
            .entry(operation)
            .or_default()
            .standing = Some(injection);
    }

    /// Removes every injection for `operation`, which the engine then
    /// answers as scripted, and holds the answers to it no more, but for
    /// those it holds already, which a [`Self::release`] still lets go.
    pub fn clear(&self, operation: Operation) {
        let mut ledger = lock(&self.ledger);
        ledger.injections.remove(&operation);
        ledger.held.remove(&operation);
    }

    /// Makes the engine hold its answer to each request for `operation`
    /// from now on, once it has decided it and acted on it, until a
    /// [`Self::release`] lets it go.
    pub fn hold(&self, operation: Operation) {
        lock(&self.ledger).held.insert(operation);
    }

    /// Lets go of one answer held for `operation`: the first held, or else
    /// the next to be held.
    pub fn release(&self, operation: Operation) {
        lock(&self.ledger).releases(operation).add_permits(1);
    }

    /// The identifiers of the sessions created and not ended, in the order
    /// of their sections and then of their identifiers.
    #[must_use]
    pub fn running_sessions(&self) -> Vec<String> {
        lock(&self.ledger)
            .sections
            .values()
            .flat_map(|section| &section.sessions)
            .filter(|(_, session)| session.state.is_some())
            .map(|(identifier, _)| identifier.clone())
            .collect()
    }

    /// Every request the engine has received, in the order it decided
    /// their answers.
    #[must_use]
    pub fn received(&self) -> Vec<Received> {
        lock(&self.ledger).received.clone()
    }

    /// The requests for `operation` the engine has received, in the order
    /// it decided their answers.
    #[must_use]
    pub fn received_for(&self, operation: Operation) -> Vec<Received> {
        lock(&self.ledger)
            .received
            .iter()
            .filter(|received| received.operation == operation)
            .cloned()
            .collect()
    }

    /// The requests for `operation` the engine has received, once it has
    /// received `count` of them, or those it has received after 30 s.
    pub async fn received_until(&self, operation: Operation, count: usize) -> Vec<Received> {
        let arrival = Arc::clone(&lock(&self.ledger).arrival);
        let enough = async {
            loop {
                // Made before the requests are read, so that a request
                // recorded in between wakes it.
                let next = arrival.notified();
                let received = self.received_for(operation);
                if received.len() >= count {
                    return received;
                }
                next.await;
            }
        };
        tokio::time::timeout(MAX_RECEIVED_WAIT, enough)
            .await
            .unwrap_or_else(|_| self.received_for(operation))
    }
}

/// Serves an engine on `listener`, as [`TestCatEngine::start`] does but
/// with no injection, until the server fails.
///
/// # Errors
///
/// Returns the error that stopped the server.
pub async fn serve(listener: TcpListener) -> std::io::Result<()> {
    let ledger = Arc::new(Mutex::new(Ledger::new()));
    axum::serve(listener, endpoints::router(ledger)).await
}

/// What the engine keeps: the access tokens it issued, its sections and
/// their sessions, the requests it received, and the answers it holds.
#[derive(Debug)]
pub(crate) struct Ledger {
    /// The secret of the client registered.
    pub(crate) client_secret: String,
    /// When each access token issued expires, `None` for a lifetime past
    /// the clock's range.
    pub(crate) access_tokens: HashMap<String, Option<Instant>>,
    /// How long an access token issued from now on is valid.
    pub(crate) token_lifetime: Duration,
    /// The sections created, by identifier.
    pub(crate) sections: BTreeMap<String, Section>,
    /// How many sections and sessions have been created, which numbers the
    /// next one's identifier.
    created: u64,
    /// The injections for each operation.
    injections: HashMap<Operation, Injections>,
    /// The requests received, in the order their answers were decided.
    received: Vec<Received>,
    /// What wakes those waiting for a request to be received.
    arrival: Arc<Notify>,
    /// The operations whose answers the engine holds.
    held: HashSet<Operation>,
    /// The releases of the answers held for each operation, as permits.
    releases: HashMap<Operation, Arc<Semaphore>>,
}

impl Ledger {
    /// A ledger with nothing issued, created, or received.
    fn new() -> Self {
        Self {
            client_secret: CLIENT_SECRET.to_owned(),
            access_tokens: HashMap::new(),
            token_lifetime: ACCESS_TOKEN_LIFETIME,
            sections: BTreeMap::new(),
            created: 0,
            injections: HashMap::new(),
            received: Vec::new(),
            arrival: Arc::new(Notify::new()),
            held: HashSet::new(),
            releases: HashMap::new(),
        }
    }

    /// The releases of the answers to `operation` a request waits for, if
    /// the engine holds them: for every request for an operation
    /// [`TestCatEngine::hold`] named, and for Create Session and Submit
    /// Results of the section `section` when its settings hold its stages.
    pub(crate) fn hold_for(
        &mut self,
        operation: Operation,
        section: Option<&str>,
    ) -> Option<Arc<Semaphore>> {
        let stage = matches!(
            operation,
            Operation::CreateSession | Operation::SubmitResults
        );
        let held_stages = section
            .and_then(|section| self.sections.get(section))
            .is_some_and(|found| found.settings.held);
        (self.held.contains(&operation) || (stage && held_stages)).then(|| self.releases(operation))
    }

    /// Records `received`, and wakes those waiting for a request.
    pub(crate) fn record(&mut self, received: Received) {
        self.received.push(received);
        self.arrival.notify_waiters();
    }

    /// The releases of the answers held for `operation`.
    pub(crate) fn releases(&mut self, operation: Operation) -> Arc<Semaphore> {
        Arc::clone(
            self.releases
                .entry(operation)
                .or_insert_with(|| Arc::new(Semaphore::new(0))),
        )
    }

    /// Applies `injections`, in order, one each to the next requests for
    /// `operation`, after those queued before.
    pub(crate) fn queue(
        &mut self,
        operation: Operation,
        injections: impl IntoIterator<Item = Injection>,
    ) {
        self.injections
            .entry(operation)
            .or_default()
            .queued
            .extend(injections);
    }

    /// The injection to apply to the next request for `operation`, if any:
    /// the first one queued, or else the standing one.
    pub(crate) fn injected(&mut self, operation: Operation) -> Option<Injection> {
        let injections = self.injections.get_mut(&operation)?;
        injections
            .queued
            .pop_front()
            .or_else(|| injections.standing.clone())
    }

    /// A new identifier, an `NCName` as the binding's LUID is (section 5.2.2),
    /// that begins with `kind`.
    pub(crate) fn identifier(&mut self, kind: &str) -> String {
        self.created += 1;
        format!("{kind}-{}", self.created)
    }
}

/// The injections for one operation.
#[derive(Debug, Default)]
struct Injections {
    /// Those for the next requests, one each, in order.
    queued: VecDeque<Injection>,
    /// The one for every request once none is queued.
    standing: Option<Injection>,
}

/// A section created on the engine.
#[derive(Debug)]
pub(crate) struct Section {
    /// The body of the Create Section request that created it, which Get
    /// Section returns.
    pub(crate) data: Value,
    /// Its configuration, read from the request's `sectionConfiguration`.
    pub(crate) settings: SectionSettings,
    /// Its sessions, by identifier.
    pub(crate) sessions: BTreeMap<String, Session>,
    /// Whether End Section ended it.
    pub(crate) ended: bool,
}

/// A candidate session of a section.
#[derive(Debug)]
pub(crate) struct Session {
    /// The index, in the section's stages, of the stage last answered.
    pub(crate) stage: usize,
    /// The session state last answered, which the next Submit Results must
    /// carry; `None` once the session has ended.
    pub(crate) state: Option<String>,
    /// The session state the last Submit Results carried, and the body it
    /// was answered with, which answers a Submit Results that carries that
    /// state again; `None` before the first and once End Session or End
    /// Section ended the session.
    pub(crate) answered: Option<(String, Value)>,
}

/// The value `mutex` guards, even when a thread panicked holding it: no
/// handler leaves the ledger half changed.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
