//! What the endpoints share while an instance serves, and its workers.

use std::num::NonZero;
use std::ops::Deref;
use std::sync::Arc;

use axum::extract::FromRef;
use axum::http::HeaderValue;
use provatia_api::MAX_PACKAGE_BYTES;
use provatia_service::Background;
use provatia_service::notifications::{self, Waiting};
use provatia_service::sealing::SealingKeys;
use reqwest::Url;
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::configuration::Configuration;
use crate::database::Database;
use crate::examinations::offered_test::MAX_READS_GOING_ON;
use crate::following::{Following, follow_every_organization};
use crate::id::OrganizationId;
use crate::kernel::descriptions::Descriptions;
use crate::kernel::numbering::Numberings;
use crate::kernel::open_attempts::Readings;
use crate::kernel::{Kernel, Tenant};
use crate::metrics::{Lags, register_lag_gauge};
use crate::notifications::Subject;
use crate::score_reports::document::ReportFonts;
use crate::staff::passwords::Hashing;
use crate::turns::SharedTurns;
use crate::worker::process_due;
use crate::{outages, pictures, results};

/// What the endpoints share: the database and its outbox; the requests
/// waiting for its changes; what goes on beside the requests until the last
/// clone is dropped, which wakes those that wait, follows the kernel's events,
/// and processes the queue; the key the secrets it holds are sealed under; the
/// assessment platform's own origin and the staff interface's base URL; the
/// kernel, and what it answered that is kept: the descriptions of content, the
/// numbers of the items of tests, and the open attempts of the examinations
/// observed; the bytes of packages held at once;
/// and the passwords hashed and the photos made at once.
/// A clone shares them: the router makes several for each request.
#[derive(Debug, Clone)]
pub struct ApiState(Arc<Shared>);

/// What the clones of an [`ApiState`] share.
#[derive(Debug)]
pub struct Shared {
    pub(crate) database: Database,
    pub(crate) waiting: Arc<Waiting<Subject>>,
    _background: Vec<Background>,
    pub(crate) secret_keys: SealingKeys,
    pub(crate) origin: HeaderValue,
    pub(crate) public_url: PublicUrl,
    pub(crate) kernel: Kernel,
    pub(crate) descriptions: Arc<Descriptions>,
    pub(crate) numberings: Arc<Numberings>,
    /// The reads of tests that go on without the requests that began them.
    pub(crate) reads_going_on: Arc<Semaphore>,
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
    /// its outbox is open and its listener listens, so that every change
    /// notified after it returns wakes the requests waiting for it, and with
    /// the kernel's events followed.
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
        let listening =
            notifications::listen(&pool, Subject::CHANNELS, Arc::clone(&waiting)).await?;
        let database = Database::open(pool).await?;
        let kernel = Kernel::new(
            configuration.kernel_url.clone(),
            configuration.secret_keys.clone(),
        );
        let lags = Lags::default();
        let descriptions = Arc::new(Descriptions::default());
        let numberings = Arc::new(Numberings::default());
        let following = Following {
            database: database.clone(),
            kernel: kernel.clone(),
            descriptions: Arc::clone(&descriptions),
            numberings: Arc::clone(&numberings),
            lags: lags.clone(),
        };
        // Before whatever judges by an hour.
        let noting = outages::keep_noting(database.pool().clone()).await?;
        let background = vec![
            listening,
            noting,
            Background::start(follow_every_organization(following)),
            Background::start(process_due(database.clone(), kernel.clone())),
        ];
        register_lag_gauge(lags);
        Ok(Self(Arc::new(Shared {
            database,
            waiting,
            _background: background,
            secret_keys: configuration.secret_keys.clone(),
            origin: HeaderValue::try_from(configuration.public_url.origin().ascii_serialization())
                .expect("an origin is a header value"),
            public_url: PublicUrl(configuration.public_url.clone()),
            kernel,
            descriptions,
            numberings,
            reads_going_on: Arc::new(Semaphore::new(MAX_READS_GOING_ON)),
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

    /// The pool of connections to the database.
    pub(crate) fn pool(&self) -> &PgPool {
        self.database.pool()
    }

    /// The organisation `organization` with its tenant in the kernel.
    pub(crate) fn tenant(&self, organization: OrganizationId) -> Tenant {
        Tenant::new(self.database.clone(), self.kernel.clone(), organization)
    }

    /// Stops the wait of every waiting request, which answers with the
    /// state it reads, as when the instance stops serving.
    pub(crate) fn stop_waiting(&self) {
        self.waiting.stop();
    }

    /// Waits until every change notified so far is sent to every instance.
    pub(crate) async fn notifications_sent(&self) {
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
