//! A kernel instance: the parts its handlers reach and its workers, whether
//! it can serve, and how it stops.

use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use provatia_service::outages::Noting;
use provatia_service::{Background, Service, log};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::asset_urls::AssetUrls;
use crate::attempts::background::bulk_jobs::BulkJobs;
use crate::attempts::background::deadlines::Deadlines;
use crate::attempts::background::engine_calls::CatEngineCalls;
use crate::attempts::silences::{self, Heard};
use crate::cat_engines::{CatEngines, CredentialKeys};
use crate::configuration::Configuration;
use crate::content::assets::UploadRoom;
use crate::content::cache::ContentCache;
use crate::content::creation::DocumentTurns;
use crate::content::packages::PackageTurns;
use crate::database::Database;
use crate::deliveries::ends::DeliveryEnds;
use crate::queue::{Work, Worker};
use crate::storage::Storage;
use crate::{collection, endpoints, expiry, metrics, outages};

/// The connections an instance keeps for the work that one instance does for
/// all, and for writing which candidates it heard, apart from those of the
/// requests, which so never wait behind it, nor it behind them: one for each
/// lease, and one for the work itself. Chosen, not measured.
const LEASED_WORK_POOL_SIZE: u32 = 4;

/// The parts of a kernel instance, of which a handler names in its arguments
/// those it takes, and the tasks that go on beside the requests.
#[derive(Debug, Clone)]
pub struct Instance {
    database: Database,
    /// The object store.
    storage: Storage,
    /// What asset URLs are signed with.
    asset_urls: AssetUrls,
    /// The instance's cache of the content attempts read.
    content_cache: Arc<ContentCache>,
    cat_engines: Arc<CatEngines>,
    /// The keys CAT engine credentials are sealed with, when one is
    /// configured.
    cat_credential_keys: Option<CredentialKeys>,
    /// The turns of the packages it imports and exports.
    packages: PackageTurns,
    /// The turns of the documents sent alone.
    documents: DocumentTurns,
    /// The room of the files and assets that arrive.
    uploads: UploadRoom,
    /// The attempts whose candidates it heard.
    heard: Heard,
    /// What goes on beside the requests until the instance's last copy is
    /// dropped: listening on the database for the changes that requests wait
    /// for, writing which candidates it heard, and, while the instance holds
    /// the lease on each, reading the counts of the gauges, collecting the
    /// object store, and deleting what has expired.
    _background: Arc<[Background]>,
    /// The notes that it serves.
    noting: Arc<Noting>,
    /// The workers that process the deadlines that have passed, the ends of
    /// deliveries, the bulk jobs, and the calls to CAT engines, which stop as
    /// [`Service::stop_working`] says, or with the instance's last copy.
    workers: Arc<[Worker]>,
    /// What the workers do.
    work: Arc<watch::Sender<Work>>,
}

impl Instance {
    /// An instance serving `database` with `storage`, as
    /// `configuration` says, its workers and tasks running. It logs a
    /// `warning` when `configuration` lets it call CAT engines at insecure and
    /// internal addresses. It returns once a connection listens for
    /// notifications, so that a change notified while it serves wakes the
    /// requests waiting for it, and once it has noted that it serves, so that
    /// an outage before it is recorded.
    ///
    /// # Errors
    ///
    /// Returns why the client of CAT engines cannot be built, or the database
    /// not be listened on, or why it did not take the note.
    pub async fn new(
        database: Database,
        storage: Storage,
        configuration: &Configuration,
    ) -> Result<Self, InstanceStartError> {
        let cat_engines = CatEngines::new(configuration.allow_insecure_cat_engines)
            .map_err(InstanceStartError::CatEngines)?;
        if configuration.allow_insecure_cat_engines {
            log::warning(
                "CAT engines and their token endpoints are called at http URLs and internal addresses",
                [(
                    "variable",
                    json!(crate::configuration::ALLOW_INSECURE_CAT_ENGINES),
                )],
            );
        }
        let listening = database
            .listen()
            .await
            .map_err(InstanceStartError::Listen)?;
        let noting = outages::keep_noting(&database)
            .await
            .map_err(InstanceStartError::Note)?;
        let content_cache = Arc::<ContentCache>::default();
        let cat_engines = Arc::new(cat_engines);
        let cat_credential_keys = configuration
            .cat_credential_keys
            .clone()
            .map(CredentialKeys::new);
        let work = watch::Sender::new(Work::Claim);
        let workers = [
            Worker::start(
                database.clone(),
                Deadlines(Arc::clone(&content_cache)),
                work.subscribe(),
            ),
            Worker::start(database.clone(), DeliveryEnds, work.subscribe()),
            Worker::start(
                database.clone(),
                BulkJobs {
                    storage: storage.clone(),
                    content: Arc::clone(&content_cache),
                },
                work.subscribe(),
            ),
            Worker::start(
                database.clone(),
                CatEngineCalls {
                    cache: Arc::clone(&content_cache),
                    engines: Arc::clone(&cat_engines),
                    keys: cat_credential_keys.clone(),
                },
                work.subscribe(),
            ),
        ];
        let apart = database.with_own_pool(LEASED_WORK_POOL_SIZE);
        let heard = Heard::default();
        let mut background = vec![
            listening,
            Background::start(collection::keep_collecting(apart.clone(), storage.clone())),
            Background::start(expiry::keep_expiring(apart.clone())),
            Background::start(silences::keep_writing(apart.clone(), heard.clone())),
        ];
        if configuration.otlp_endpoint.is_some() {
            background.push(Background::start(metrics::keep_reading(apart)));
        }
        Ok(Self {
            _background: background.into(),
            noting: Arc::new(noting),
            database,
            storage,
            asset_urls: AssetUrls::default(),
            content_cache,
            cat_engines,
            cat_credential_keys,
            packages: PackageTurns::default(),
            documents: DocumentTurns::default(),
            uploads: UploadRoom::default(),
            heard,
            workers: workers.into(),
            work: Arc::new(work),
        })
    }
}

/// Gives the handlers that name one of these parts the instance's.
macro_rules! parts {
    ($($name:ident: $part:ty),* $(,)?) => {$(
        impl FromRef<Instance> for $part {
            fn from_ref(instance: &Instance) -> Self {
                instance.$name.clone()
            }
        }
    )*};
}

parts! {
    database: Database,
    storage: Storage,
    asset_urls: AssetUrls,
    content_cache: Arc<ContentCache>,
    cat_engines: Arc<CatEngines>,
    cat_credential_keys: Option<CredentialKeys>,
    packages: PackageTurns,
    documents: DocumentTurns,
    uploads: UploadRoom,
    heard: Heard,
}

impl Service for Instance {
    fn router(&self) -> Router {
        endpoints::router(self.clone())
    }

    fn pool(&self) -> PgPool {
        self.database.pool().clone()
    }

    fn ready(&self) -> impl Future<Output = bool> {
        std::future::ready(self.noting.holds())
    }

    /// Has the workers claim no more rows, and finish the ones they hold.
    fn stop_claiming(&self) {
        self.work.send_replace(Work::Finish);
    }

    /// Stops the wait of every waiting request, which returns the state it
    /// reads.
    fn stop_waiting(&self) {
        self.database.waiting().stop();
    }

    /// Stops the workers, which claim no more rows: each finishes the rows
    /// it holds until `finish_by`, and then releases those it still holds,
    /// unprocessed, until `deadline`.
    async fn stop_working(&self, finish_by: Instant, deadline: Instant) {
        for worker in self.workers.iter() {
            worker.stopped(finish_by).await;
        }
        self.work.send_replace(Work::Abandon);
        for worker in self.workers.iter() {
            worker.stopped(deadline).await;
        }
    }
}

/// A kernel instance that cannot start serving.
#[derive(Debug, Error)]
pub enum InstanceStartError {
    /// The HTTP client of CAT engines cannot be built.
    #[error("the client of CAT engines is not built")]
    CatEngines(#[source] reqwest::Error),
    /// The database cannot be listened on for notifications.
    #[error("listening for notifications does not start")]
    Listen(#[source] sqlx::Error),
    /// The database does not take the note that the instance serves.
    #[error("the kernel's time does not start")]
    Note(#[source] sqlx::Error),
}
