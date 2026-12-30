//! A kernel instance: the parts its handlers reach and its workers, whether
//! it can serve, and how it stops.

use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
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
use crate::cat_engines::{CatEngines, CredentialKeys};
use crate::configuration::Configuration;
use crate::content::assets::UploadRoom;
use crate::content::cache::ContentCache;
use crate::content::creation::DocumentTurns;
use crate::content::packages::PackageTurns;
use crate::database::DatabaseListenError;
use crate::deliveries::ends::DeliveryEnds;
use crate::outages::NoteError;
use crate::queue::{Work, Worker};
use crate::storage::Storage;
use crate::tenancy::Directory;
use crate::{collection, endpoints, expiry, metrics, outages};

/// The parts of a kernel instance, of which a handler names in its arguments
/// those it takes, and the tasks that go on beside the requests.
#[derive(Debug, Clone)]
pub struct Instance {
    /// The tenant directory, with the configured databases.
    directory: Arc<Directory>,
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
    /// What goes on beside the requests until the instance's last copy is
    /// dropped: listening on each database for the changes that requests wait
    /// for, noting on each that the instance serves it, and, while the instance
    /// holds the lease on each, reading the counts of the gauges, collecting
    /// the object store, and deleting what has expired.
    _background: Arc<[Background]>,
    /// The workers that process the deadlines that have passed, the ends of
    /// deliveries, the bulk jobs, and the calls to CAT engines, one of each
    /// per database, which stop as [`Service::stop_working`] says, or with
    /// the instance's last copy.
    workers: Arc<[Worker]>,
    /// What the workers do.
    work: Arc<watch::Sender<Work>>,
}

impl Instance {
    /// An instance serving the databases of `directory` with `storage`, as
    /// `configuration` says, its workers and tasks running. It logs a
    /// `warning` when `configuration` lets it call CAT engines at insecure and
    /// internal addresses. It returns once a connection listens for
    /// notifications on every database, so that a change notified while it
    /// serves wakes the requests waiting for it, and once it has noted on every
    /// database that it serves it, so that an outage before it is recorded.
    ///
    /// # Errors
    ///
    /// Returns why the client of CAT engines cannot be built, or which
    /// database cannot be listened on, or did not take the note, and why.
    pub async fn new(
        directory: Directory,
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
        let directory = Arc::new(directory);
        let mut background = directory
            .databases()
            .listen()
            .await
            .map_err(InstanceStartError::Listen)?;
        background.extend(
            outages::keep_noting(directory.databases())
                .await
                .map_err(InstanceStartError::Note)?,
        );
        let content_cache = Arc::<ContentCache>::default();
        let cat_engines = Arc::new(cat_engines);
        let cat_credential_keys = configuration
            .cat_credential_keys
            .clone()
            .map(CredentialKeys::new);
        let work = watch::Sender::new(Work::Claim);
        let workers = directory
            .databases()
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
                    Worker::start(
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
        background.extend([
            Background::start(collection::keep_collecting(
                Arc::clone(&directory),
                storage.clone(),
            )),
            Background::start(expiry::keep_expiring(Arc::clone(&directory))),
        ]);
        if configuration.otlp_endpoint.is_some() {
            background.push(Background::start(metrics::keep_reading(Arc::clone(
                &directory,
            ))));
        }
        Ok(Self {
            _background: background.into(),
            directory,
            storage,
            asset_urls: AssetUrls::default(),
            content_cache,
            cat_engines,
            cat_credential_keys,
            packages: PackageTurns::default(),
            documents: DocumentTurns::default(),
            uploads: UploadRoom::default(),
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
    storage: Storage,
    asset_urls: AssetUrls,
    content_cache: Arc<ContentCache>,
    cat_engines: Arc<CatEngines>,
    cat_credential_keys: Option<CredentialKeys>,
    packages: PackageTurns,
    documents: DocumentTurns,
    uploads: UploadRoom,
}

impl Service for Instance {
    fn router(&self) -> Router {
        endpoints::router(self.clone())
    }

    fn pools(&self) -> Vec<(String, PgPool)> {
        self.directory
            .databases()
            .with_names()
            .map(|(name, database)| (name.to_string(), database.pool().clone()))
            .collect()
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
    /// A database does not take the note that the instance serves it.
    #[error("the kernel's time does not start")]
    Note(#[source] NoteError),
}
