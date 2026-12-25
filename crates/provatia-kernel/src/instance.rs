//! What a kernel instance holds while it serves: the parts its handlers
//! reach, and its workers.

use std::sync::Arc;
use std::time::Duration;

use provatia_service::log;
use provatia_service::notifications::Listener;
use thiserror::Error;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::api::problem::{ApiError, Code};
use crate::asset_urls::keys::AssetKeys;
use crate::attempts::deadlines::Deadlines;
use crate::cat_engines::calls::CatEngineCalls;
use crate::cat_engines::{CatEngines, CredentialKeys};
use crate::collection::Collector;
use crate::configuration::{Configuration, OperatorCredential};
use crate::content::cache::ContentCache;
use crate::content::documents::MAX_HELD_DOCUMENT_BYTES;
use crate::content::packages::MAX_HELD_PACKAGE_BYTES;
use crate::content::turns::Turns;
use crate::database::{Database, DatabaseListenError, Databases};
use crate::deliveries::ends::DeliveryEnds;
use crate::expiry::Expiry;
use crate::id::TenantId;
use crate::jobs::BulkJobs;
use crate::metrics::Gauges;
use crate::queue::{Work, Worker};
use crate::storage::Storage;
use crate::tenancy::tenants::TenantState;
use crate::tenancy::{Directory, Refresher};

/// The parts of a kernel instance that every handler reaches.
#[derive(Debug, Clone)]
pub struct Instance {
    /// The tenant directory, with the configured databases.
    directory: Arc<Directory>,
    /// The credential of the operator endpoints, if one is configured.
    pub(crate) operator_credential: Option<Arc<OperatorCredential>>,
    /// The object store.
    pub(crate) storage: Storage,
    /// How long a window of asset URL validity lasts.
    pub(crate) asset_url_window: Duration,
    /// The instance's cache of the content attempts read.
    pub(crate) content_cache: Arc<ContentCache>,
    /// The instance's cache of the tenants' asset keys.
    pub(crate) asset_keys: Arc<AssetKeys>,
    /// The client of CAT engines.
    pub(crate) cat_engines: Arc<CatEngines>,
    /// The keys CAT engine credentials are sealed with, when one is
    /// configured.
    pub(crate) cat_credential_keys: Option<CredentialKeys>,
    /// The turns of the packages the instance imports and exports, of which
    /// it holds the models and the files of one at a time, and at most
    /// [`MAX_HELD_PACKAGE_BYTES`].
    pub(crate) packages: Turns,
    /// The turns of the documents sent alone that the instance reads and
    /// stores, of which it holds the models of one at a time, and at most
    /// [`MAX_HELD_DOCUMENT_BYTES`] of those that wait.
    pub(crate) documents: Turns,
    /// The listeners that wake the requests waiting for changes, one per
    /// database, which stop with the instance's last copy.
    _listeners: Arc<[Listener]>,
    /// The workers that process the deadlines that have passed, the ends of
    /// deliveries, the bulk jobs, and the calls to CAT engines, one of each
    /// per database, which stop as [`Instance::stop_working`] says, or with
    /// the instance's last copy.
    workers: Arc<[Worker]>,
    /// What the workers do, which also tells readiness whether the instance
    /// is stopping.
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
                    serde_json::json!(crate::configuration::ALLOW_INSECURE_CAT_ENGINES),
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
            asset_url_window: configuration.asset_url_window,
            content_cache,
            asset_keys: Arc::default(),
            cat_engines,
            cat_credential_keys,
            packages: Turns::new(MAX_HELD_PACKAGE_BYTES),
            documents: Turns::new(MAX_HELD_DOCUMENT_BYTES),
            _listeners: listeners.into(),
            workers,
            work: Arc::new(work),
        })
    }

    /// Whether the instance serves as usual, and has not begun to stop.
    pub(crate) fn serving(&self) -> bool {
        *self.work.borrow() == Work::Claim
    }

    /// Begins to stop the instance: its readiness answers 503, and its
    /// workers claim no more rows and finish the ones they hold.
    pub(crate) fn stop_claiming(&self) {
        self.work.send_replace(Work::Finish);
    }

    /// Stops the workers, which claim no more rows: each finishes the rows
    /// it holds until `finish_by`, and then releases those it still holds,
    /// unprocessed, until `deadline`.
    pub(crate) async fn stop_working(&self, finish_by: Instant, deadline: Instant) {
        self.stop_claiming();
        for worker in self.workers.iter() {
            worker.stopped(finish_by).await;
        }
        self.work.send_replace(Work::Abandon);
        for worker in self.workers.iter() {
            worker.stopped(deadline).await;
        }
    }

    /// Stops the wait of every waiting request, which returns the state it
    /// reads, as when the instance stops serving.
    pub(crate) fn stop_waiting(&self) {
        for database in self.directory.databases().all() {
            database.waiting().stop();
        }
    }

    /// The tenant directory.
    pub(crate) fn directory(&self) -> &Directory {
        &self.directory
    }

    /// Refuses a request whose secret or grant is verified while `tenant`,
    /// its tenant, is suspended, with the challenge of `realm` when the
    /// request authenticates in one, and while the instance cannot tell
    /// whether the tenant is suspended.
    ///
    /// # Errors
    ///
    /// Returns the 403 or the 503 problem.
    pub(crate) fn require_active(
        &self,
        tenant: TenantId,
        realm: Option<&'static str>,
    ) -> Result<(), ApiError> {
        match self.directory.state(tenant) {
            Some(TenantState::Active) => Ok(()),
            Some(TenantState::Suspended | TenantState::Deleting) => {
                let refusal = ApiError::new(Code::TenantSuspended, "the tenant is suspended");
                Err(match realm {
                    Some(realm) => refusal.with_challenge(realm, None),
                    None => refusal,
                })
            }
            None => Err(ApiError::new(
                Code::TemporarilyUnavailable,
                "the kernel instance has not read the suspended tenants for too long to tell whether the tenant is one",
            )),
        }
    }

    /// The database that holds `tenant`'s data, or `None` when the tenant
    /// directory has no such tenant.
    ///
    /// # Errors
    ///
    /// Returns the problem of a directory that cannot be read, or that
    /// names a database not configured.
    pub(crate) async fn tenant_database(
        &self,
        tenant: TenantId,
    ) -> Result<Option<Database>, ApiError> {
        Ok(self.directory.database(tenant).await?)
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
