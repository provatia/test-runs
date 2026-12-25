//! What the endpoints share while an instance serves, and its workers.

use std::num::NonZero;
use std::ops::Deref;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::extract::FromRef;
use axum::http::HeaderValue;
use provatia_api::MAX_PACKAGE_BYTES;
use provatia_service::notifications::{Listener, Waiting};
use provatia_service::sealing::SealingKeys;
use reqwest::Url;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::configuration::Configuration;
use crate::database::Database;
use crate::following::{Follower, Following};
use crate::kernel::Kernel;
use crate::kernel::descriptions::Descriptions;
use crate::kernel::numbering::Numberings;
use crate::kernel::open_attempts::Readings;
use crate::metrics::{Gauges, Lags};
use crate::notifications::Subject;
use crate::score_reports::document::ReportFonts;
use crate::staff::passwords::Hashing;
use crate::turns::SharedTurns;
use crate::{pictures, queue, results};

/// What the endpoints share: the database and its outbox, the requests
/// waiting for its changes and the listener that wakes them, the follower
/// of the kernel's events, the worker of the queue, the gauges, the key the
/// secrets it holds are sealed under, the assessment platform's own origin
/// and the staff interface's base URL, the kernel, and what it answered that
/// is kept: the descriptions of content, the numbers of the items of
/// tests, and the open attempts of the examinations observed; the bytes of
/// packages held at once; and the passwords hashed and the photos made at
/// once.
/// A clone shares them: the router makes several for each request.
#[derive(Debug, Clone)]
pub struct ApiState(Arc<Shared>);

/// What the clones of an [`ApiState`] share.
#[derive(Debug)]
pub struct Shared {
    pub(crate) database: Database,
    pub(crate) waiting: Arc<Waiting<Subject>>,
    _listener: Listener,
    _follower: Follower,
    _worker: queue::Worker,
    _gauges: Option<Gauges>,
    /// Set once a signal stops the instance, from when it answers unready.
    stopping: AtomicBool,
    pub(crate) secret_keys: SealingKeys,
    pub(crate) origin: HeaderValue,
    pub(crate) public_url: PublicUrl,
    pub(crate) kernel: Kernel,
    pub(crate) descriptions: Arc<Descriptions>,
    pub(crate) numberings: Arc<Numberings>,
    pub(crate) readings: Readings,
    /// The pages of score boards the instance keeps.
    pub(crate) boards: crate::score_board::Boards,
    /// The bytes of packages, of files of questions, and of photos that
    /// requests hold at once, those of one package of the greatest length.
    pub(crate) held_package_bytes: Semaphore,
    hashing: Hashing,
    /// The fonts of the documents of score reports.
    pub(crate) report_fonts: ReportFonts,
    /// The documents of score reports written at once: one for each CPU.
    pub(crate) report_documents: Arc<Semaphore>,
    /// The turns of reading the results of an examination or of a candidate.
    pub(crate) result_turns: SharedTurns,
    /// The turn of the picture being made, of a question or of a candidate.
    pub(crate) making_pictures: pictures::Making,
}

impl Deref for ApiState {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.0
    }
}

impl ApiState {
    /// The state of the endpoints on the database of `pool`, as
    /// `configuration` sets them, drawing documents in `report_fonts`, once
    /// its outbox is open and its listener
    /// listens, so that every change notified after it returns wakes the
    /// requests waiting for it, and with the kernel's events followed.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the connection of the outbox or of
    /// the listener cannot be opened.
    ///
    /// # Panics
    ///
    /// Panics if the origin of the public URL is not a header value, which
    /// the origin of an `http://` or `https://` URL is.
    pub async fn start(
        pool: PgPool,
        configuration: &Configuration,
        report_fonts: ReportFonts,
    ) -> Result<Self, sqlx::Error> {
        let waiting = Arc::default();
        let listener = Listener::start(&pool, Subject::CHANNELS, Arc::clone(&waiting)).await?;
        let database = Database::open(pool).await?;
        let kernel = Kernel::new(configuration.kernel_url.clone());
        let lags = Lags::default();
        let descriptions = Arc::new(Descriptions::default());
        let numberings = Arc::new(Numberings::default());
        // Without an endpoint nothing reads the gauges.
        let gauges = configuration
            .otlp_endpoint
            .as_ref()
            .map(|_| Gauges::start(database.pool().clone(), lags.clone()));
        let follower = Follower::start(Following {
            database: database.clone(),
            secret_keys: configuration.secret_keys.clone(),
            kernel: kernel.clone(),
            descriptions: Arc::clone(&descriptions),
            numberings: Arc::clone(&numberings),
            lags,
        });
        let worker = queue::Worker::start(queue::Work {
            database: database.clone(),
            kernel: kernel.clone(),
            secret_keys: configuration.secret_keys.clone(),
        });
        Ok(Self(Arc::new(Shared {
            database,
            waiting,
            _listener: listener,
            _follower: follower,
            _worker: worker,
            _gauges: gauges,
            stopping: AtomicBool::default(),
            secret_keys: configuration.secret_keys.clone(),
            origin: HeaderValue::try_from(configuration.public_url.origin().ascii_serialization())
                .expect("an origin is a header value"),
            public_url: PublicUrl(configuration.public_url.clone()),
            kernel,
            descriptions,
            numberings,
            readings: Readings::default(),
            boards: crate::score_board::Boards::default(),
            held_package_bytes: Semaphore::new(MAX_PACKAGE_BYTES),
            hashing: Hashing::default(),
            report_fonts,
            report_documents: Arc::new(Semaphore::new(
                std::thread::available_parallelism().map_or(1, NonZero::get),
            )),
            result_turns: results::turns(),
            making_pictures: pictures::Making::default(),
        })))
    }

    /// Begins to stop the instance, as a signal does: its readiness
    /// answers 503 from now on.
    pub fn begin_stopping(&self) {
        self.stopping.store(true, Ordering::Relaxed);
    }

    /// The pool of connections to the database.
    pub(crate) fn pool(&self) -> &PgPool {
        self.database.pool()
    }

    /// Whether the instance serves as usual, and has not begun to stop.
    pub(crate) fn serving(&self) -> bool {
        !self.stopping.load(Ordering::Relaxed)
    }

    /// Stops the wait of every waiting request, which answers with the
    /// state it reads, as when the instance stops serving.
    pub fn stop_waiting(&self) {
        self.waiting.stop();
    }

    /// Waits until every change notified so far is sent to every instance.
    pub async fn notifications_sent(&self) {
        self.database.notifications_sent().await;
    }
}

impl FromRef<ApiState> for PgPool {
    fn from_ref(state: &ApiState) -> Self {
        state.database.pool().clone()
    }
}

impl FromRef<ApiState> for Database {
    fn from_ref(state: &ApiState) -> Self {
        state.database.clone()
    }
}

/// The staff interface's base URL, under which a sign-in link is a page.
#[derive(Debug, Clone)]
pub(crate) struct PublicUrl(pub(crate) Url);

/// The path of the candidate interface under the public URL.
const CANDIDATE_INTERFACE: &str = "candidate/";

impl PublicUrl {
    /// The candidate interface, whose first page asks for an access code.
    ///
    /// # Panics
    ///
    /// Never: a relative path joins a base URL.
    pub(crate) fn candidate_interface(&self) -> Url {
        self.0
            .join(CANDIDATE_INTERFACE)
            .expect("a relative path joins a base URL")
    }
}

impl FromRef<ApiState> for PublicUrl {
    fn from_ref(state: &ApiState) -> Self {
        state.public_url.clone()
    }
}

impl FromRef<ApiState> for SealingKeys {
    fn from_ref(state: &ApiState) -> Self {
        state.secret_keys.clone()
    }
}

impl FromRef<ApiState> for Hashing {
    fn from_ref(state: &ApiState) -> Self {
        state.hashing.clone()
    }
}
