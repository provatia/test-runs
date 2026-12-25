//! A kernel instance: the parts its handlers reach and its workers, whether
//! it can serve, and how it stops.

use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use provatia_service::health::reachable;
use provatia_service::notifications::Listener;
use provatia_service::{Service, log};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::asset_urls::AssetUrls;
use crate::attempts::bulk_jobs::BulkJobs;
use crate::attempts::deadlines::Deadlines;
use crate::attempts::engine_calls::CatEngineCalls;
use crate::cat_engines::{CatEngines, CredentialKeys};
use crate::collection::Collector;
use crate::configuration::{Configuration, OperatorCredential};
use crate::content::cache::ContentCache;
use crate::content::creation::DocumentTurns;
use crate::content::packages::PackageTurns;
use crate::database::{DatabaseListenError, Databases};
use crate::deliveries::ends::DeliveryEnds;
use crate::endpoints;
use crate::expiry::Expiry;
use crate::metrics::Gauges;
use crate::queue::{Work, Worker};
use crate::storage::Storage;
use crate::tenancy::{Directory, Refresher};

/// The parts of a kernel instance, of which a handler names in its arguments
/// those it takes, and the tasks that go on beside the requests.
#[derive(Debug, Clone)]
pub struct Instance {
    /// The tenant directory, with the configured databases.
    directory: Arc<Directory>,
    /// The credential of the operator endpoints, if one is configured.
    operator_credential: Option<Arc<OperatorCredential>>,
    /// The object store.
    storage: Storage,
    /// What asset URLs are signed with.
    asset_urls: AssetUrls,
    /// The instance's cache of the content attempts read.
    content_cache: Arc<ContentCache>,
    /// The client of CAT engines.
    cat_engines: Arc<CatEngines>,
    /// The keys CAT engine credentials are sealed with, when one is
    /// configured.
    cat_credential_keys: Option<CredentialKeys>,
    /// The turns of the packages it imports and exports.
    packages: PackageTurns,
    /// The turns of the documents sent alone.
    documents: DocumentTurns,
    /// The listeners that wake the requests waiting for changes, one per
    /// database, which stop with the instance's last copy.
    _listeners: Arc<[Listener]>,
    /// The workers that process the deadlines that have passed, the ends of
    /// deliveries, the bulk jobs, and the calls to CAT engines, one of each
    /// per database, which stop as [`Service::stop_working`] says, or with
    /// the instance's last copy.
    workers: Arc<[Worker]>,
    /// What the workers do.
    work: Arc<watch::Sender<Work>>,
    /// The task that reads the suspended tenants of the directory, which
    /// stops with the instance's last copy.
    _refresher: Arc<Refresher>,
    /// The gauges of the operational metrics, and the task that reads their
    /// counts while the instance holds the lease on them, which stop with
    /// the instance's last copy.
    _gauges: Arc<Gauges>,
    /// The task that collects the object store while the instance holds the
    /// lease on it, which stops with the instance's last copy.
    _collector: Arc<Collector>,
    /// The task that deletes what has expired while the instance holds the
    /// lease on it, which stops with the instance's last copy.
    _expiry: Arc<Expiry>,
}

impl Instance {
    /// An instance serving `databases`, with `storage`, the asset URL window,
    /// operator credential, and CAT engine credential key of
    /// `configuration`, a client of CAT engines that calls insecure and
    /// internal addresses as `configuration` allows, which is logged as a
    /// `warning` when it does, an empty content cache, and a deadline
    /// worker, a bulk job worker, and a worker of calls to CAT engines on
    /// every database. It returns once a connection listens for
    /// notifications on every database, so that a change notified while it
    /// serves wakes the requests waiting for it, and once it has read which
    /// tenants are suspended.
    ///
    /// # Errors
    ///
    /// Returns why the client of CAT engines cannot be built, which database
    /// cannot be listened on, and why, or why the tenant directory cannot be
    /// read.
    pub async fn new(
        databases: Databases,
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
        let listeners = databases
            .listen()
            .await
            .map_err(InstanceStartError::Listen)?;
        let content_cache = Arc::<ContentCache>::default();
        let cat_engines = Arc::new(cat_engines);
        let cat_credential_keys = configuration
            .cat_credential_keys
            .clone()
            .map(CredentialKeys::new);
        let work = watch::Sender::new(Work::Claim);
        let workers = databases
            .all()
            .flat_map(|database| {
                [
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
                    Worker::start_partitioned(
                        database.clone(),
                        CatEngineCalls {
                            cache: Arc::clone(&content_cache),
                            engines: Arc::clone(&cat_engines),
                            keys: cat_credential_keys.clone(),
                        },
                        work.subscribe(),
                    ),
                ]
            })
            .collect();
        let directory = Arc::new(Directory::new(databases));
        let refresher = Refresher::start(Arc::clone(&directory))
            .await
            .map_err(InstanceStartError::Directory)?;
        Ok(Self {
            _refresher: Arc::new(refresher),
            _gauges: Arc::new(Gauges::start(Arc::clone(&directory))),
            _collector: Arc::new(Collector::start(Arc::clone(&directory), storage.clone())),
            _expiry: Arc::new(Expiry::start(Arc::clone(&directory))),
            directory,
            operator_credential: configuration.operator_credential.clone().map(Arc::new),
            storage,
            asset_urls: AssetUrls {
                window: configuration.asset_url_window,
                keys: Arc::default(),
            },
            content_cache,
            cat_engines,
            cat_credential_keys,
            packages: PackageTurns::default(),
            documents: DocumentTurns::default(),
            _listeners: listeners.into(),
            workers,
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
    directory: Arc<Directory>,
    operator_credential: Option<Arc<OperatorCredential>>,
    storage: Storage,
    asset_urls: AssetUrls,
    content_cache: Arc<ContentCache>,
    cat_engines: Arc<CatEngines>,
    cat_credential_keys: Option<CredentialKeys>,
    packages: PackageTurns,
    documents: DocumentTurns,
}

impl Service for Instance {
    fn router(&self) -> Router {
        endpoints::router(self.clone())
    }

    fn pools(&self) -> Vec<(String, PgPool)> {
        self.directory
            .databases()
            .by_name()
            .map(|(name, database)| (name.to_string(), database.pool().clone()))
            .collect()
    }

    /// Whether the object store answers, and the instance knows which
    /// tenants are suspended, as authenticating a request requires.
    async fn ready(&self) -> bool {
        let known = self.directory.suspensions_known();
        if !known {
            log::warning(
                "a dependency is not reachable",
                [("dependency", json!("tenant directory"))],
            );
        }
        reachable("object store", self.storage.check_reachable()).await && known
    }

    /// Has the workers claim no more rows, and finish the ones they hold.
    fn stop_claiming(&self) {
        self.work.send_replace(Work::Finish);
    }

    /// Stops the wait of every waiting request, which returns the state it
    /// reads.
    fn stop_waiting(&self) {
        for database in self.directory.databases().all() {
            database.waiting().stop();
        }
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
    /// A database cannot be listened on for notifications.
    #[error("listening for notifications does not start")]
    Listen(#[source] DatabaseListenError),
    /// The suspended tenants cannot be read from the tenant directory.
    #[error("the tenant directory cannot be read")]
    Directory(#[source] sqlx::Error),
}
