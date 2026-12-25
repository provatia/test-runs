//! Tenancy: the tenant directory, which finds the database that holds a
//! tenant and tells whether it is suspended, the tenant's asset key, and,
//! in modules of their own, tenants, their API credentials, the scopes these
//! carry, and the authentication by them, and what a tenant used.

pub(crate) mod authentication;
pub mod credentials;
pub mod scope;
pub mod tenants;
pub mod usage;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

use provatia_service::{DATABASE_CONNECT_TIMEOUT, log, within};
use serde_json::json;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, PgConnection, Row};
use thiserror::Error;
use tokio::sync::Semaphore;
use tokio::task::AbortHandle;
use uuid::Uuid;

use self::tenants::TenantState;
use crate::api::problem::{ApiError, Code};
use crate::configuration::DatabaseName;
use crate::database::notifications::Subject;
use crate::database::{Database, Databases, Transaction, as_directory, directory_transaction};
use crate::id::TenantId;

/// How often an instance reads the suspended tenants of the directory when
/// no notification says that one was suspended or reinstated, as when the
/// instance that made the change stopped before notifying it.
const SUSPENSIONS_READ_INTERVAL: Duration = Duration::from_secs(1);
/// How long a periodic read of the suspended tenants may take before it is
/// abandoned, with its connection, and tried again on another. A connection
/// whose peer vanished never answers, since sqlx sets no TCP keepalive
/// (`PROBING` of `provatia_service::notifications`), and a slow database would
/// otherwise hold the read for its 10 s lock timeout and 30 s statement
/// timeout. The first read, at start, has the database's timeouts alone, so
/// that a slow database delays the start rather than stopping it.
///
/// A read is one round trip on a connection kept for the reads, so the
/// instance keeps knowing the suspended tenants while a round trip takes
/// less than 2 s: a read that ends begins at most 1 s after the one before
/// ended, and [`SUSPENSIONS_KNOWN`] counts from the start of the one
/// before. No test of the connection precedes a read: a pool's, of 500 ms,
/// would fail at a round trip of more, and opening another connection takes
/// several.
const SUSPENSIONS_READ_DEADLINE: Duration = Duration::from_secs(3);
/// How long the suspensions read at the start of a read stay known: a
/// suspension committed after that start reaches the instance by the next
/// read, so the instance refuses every tenant's requests once its last
/// successful read began this long ago, the 5 seconds `specs/kernel/access`
/// "Tenant suspension" and "Suspensions unread" allow.
pub(crate) const SUSPENSIONS_KNOWN: Duration = Duration::from_secs(5);
/// How long an identifier the directory does not hold is answered as
/// unknown without reading the directory again. A tenant's identifier is
/// made when the tenant is created, and no request holds it before, so a
/// cached miss hides no tenant; the lifetime and [`MAX_UNKNOWN_TENANTS`]
/// bound the memory that requests naming made-up tenants take.
const UNKNOWN_TENANT_LIFETIME: Duration = Duration::from_secs(60);
/// The most unknown tenant identifiers an instance keeps.
const MAX_UNKNOWN_TENANTS: usize = 4096;
/// The most lookups of tenants not cached that an instance runs at once,
/// fewer than the connections of the directory's pool, so that requests
/// naming made-up tenants beyond [`MAX_UNKNOWN_TENANTS`] wait for one
/// another and leave the pool's other connections to operator requests and
/// leases. Chosen, not measured.
const MAX_LOOKUPS_AT_ONCE: usize = 2;

/// The tenant directory, which places each tenant on one configured
/// database and records which tenants are suspended, read from the
/// database `main` and cached.
///
/// A tenant's placement never changes, so a cached placement is never
/// refreshed. A tenant missing from the cache, such as one created by
/// another instance, is looked up in the directory when a request first
/// names it; an identifier it does not hold is kept as unknown for
/// `UNKNOWN_TENANT_LIFETIME`. The suspended tenants are read again whenever
/// a notification says that one was suspended or reinstated, and every
/// `SUSPENSIONS_READ_INTERVAL`, through a connection of their own, which no
/// request waits for.
#[derive(Debug)]
pub struct Directory {
    databases: Databases,
    placements: RwLock<HashMap<TenantId, Database>>,
    /// The identifiers the directory did not hold, with when it was read.
    unknown: Mutex<HashMap<TenantId, Instant>>,
    /// The permits of the lookups of tenants not cached, of
    /// [`MAX_LOOKUPS_AT_ONCE`].
    lookups: Semaphore,
    suspensions: Mutex<Suspensions>,
    /// How the reads of the suspended tenants connect to `main`.
    suspensions_source: PgConnectOptions,
    /// The connection of the reads of the suspended tenants, taken by each
    /// read and given back once it has read: one abandoned is closed.
    suspensions_connection: Mutex<Option<PgConnection>>,
}

impl Directory {
    /// A directory over the configured databases, with nothing cached and
    /// no suspension read.
    #[must_use]
    pub fn new(databases: Databases) -> Self {
        let suspensions_source =
            PgConnectOptions::clone(&databases.directory().pool().connect_options());
        Self {
            databases,
            placements: RwLock::new(HashMap::new()),
            unknown: Mutex::new(HashMap::new()),
            lookups: Semaphore::new(MAX_LOOKUPS_AT_ONCE),
            suspensions: Mutex::new(Suspensions {
                tenants: HashSet::new(),
                read_at: None,
                recorded: HashMap::new(),
            }),
            suspensions_source,
            suspensions_connection: Mutex::new(None),
        }
    }

    /// The configured databases, which the directory places tenants on.
    #[must_use]
    pub fn databases(&self) -> &Databases {
        &self.databases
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
        match self.state(tenant) {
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

    /// Whether `tenant` is suspended, as the directory was last read, or
    /// `None` unless [`Directory::suspensions_known`].
    fn state(&self, tenant: TenantId) -> Option<TenantState> {
        let suspensions = self.suspensions();
        suspensions.known().then(|| {
            if suspensions.tenants.contains(&tenant) {
                TenantState::Suspended
            } else {
                TenantState::Active
            }
        })
    }

    /// Whether the last successful read of the suspended tenants began
    /// less than [`SUSPENSIONS_KNOWN`] ago: otherwise a suspension committed
    /// since may be unknown to the instance.
    #[must_use]
    pub(crate) fn suspensions_known(&self) -> bool {
        self.suspensions().known()
    }

    /// Reads which tenants are suspended, those being deleted included,
    /// whose requests are refused alike. A suspension or reinstatement this
    /// instance recorded once the read began is kept, since the read may not
    /// see its commit; one recorded before was committed before the read
    /// began, which sees it.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and keeps what was read before.
    pub(crate) async fn read_suspensions(&self) -> Result<(), sqlx::Error> {
        let started = Instant::now();
        let kept = self
            .suspensions_connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let mut connection = match kept {
            Some(connection) => connection,
            None => PgConnection::connect_with(&self.suspensions_source).await?,
        };
        let suspended = sqlx::raw_sql(as_directory(
            "SELECT tenant_id FROM tenant_directory WHERE state <> 'active'",
        ))
        .fetch_all(&mut connection)
        .await?
        .iter()
        .map(|row| row.try_get::<Uuid, _>(0).map(TenantId::from))
        .collect::<Result<_, _>>()?;
        *self
            .suspensions_connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(connection);
        self.suspensions().read(suspended, started);
        Ok(())
    }

    /// The suspended tenants, as the directory was last read.
    fn suspensions(&self) -> MutexGuard<'_, Suspensions> {
        self.suspensions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Records that `tenant` is suspended or not, as this instance has just
    /// committed, so that the instance acts on it at once, and keeps acting
    /// on it through a read of the directory that began before the commit.
    fn record_suspension(&self, tenant: TenantId, suspended: bool) {
        self.suspensions().record(tenant, suspended, Instant::now());
    }

    /// The database that holds `tenant`'s data, or `None` when the
    /// directory has no such tenant; that of a tenant deleted since this
    /// instance placed it, whose credentials authenticate nothing, stays.
    ///
    /// # Errors
    ///
    /// Fails when the directory names a database that is not configured, or
    /// a database fails.
    pub(crate) async fn database(
        &self,
        tenant: TenantId,
    ) -> Result<Option<Database>, TenantLookupError> {
        let cached = self
            .placements
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&tenant)
            .cloned();
        if let Some(database) = cached {
            return Ok(Some(database));
        }
        if self.is_unknown(tenant) {
            return Ok(None);
        }
        // As long as for a connection of the pool, which the permits share out.
        // The semaphore is never closed.
        let _permit = tokio::time::timeout(DATABASE_CONNECT_TIMEOUT, self.lookups.acquire())
            .await
            .map_err(|_| sqlx::Error::PoolTimedOut)?;
        let Some(database) = self.look_up(tenant).await? else {
            self.record_unknown(tenant);
            return Ok(None);
        };
        self.placements
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(tenant, database.clone());
        Ok(Some(database))
    }

    /// The database that holds `tenant`'s data, as the directory says now,
    /// or `None` when it has no such tenant, as once the tenant was deleted,
    /// which [`Directory::database`] may not know.
    ///
    /// # Errors
    ///
    /// As [`Directory::database`].
    async fn look_up(&self, tenant: TenantId) -> Result<Option<Database>, TenantLookupError> {
        let mut directory = directory_transaction(self.databases.directory()).await?;
        let name: Option<DatabaseName> =
            sqlx::query_scalar("SELECT database_name FROM tenant_directory WHERE tenant_id = $1")
                .bind(tenant.uuid())
                .fetch_optional(&mut *directory)
                .await?;
        directory.commit().await?;
        name.map(|name| {
            self.databases
                .named(&name)
                .cloned()
                .ok_or(TenantLookupError::UnknownDatabase(name))
        })
        .transpose()
    }

    /// Whether the directory did not hold `tenant` when it was read less
    /// than [`UNKNOWN_TENANT_LIFETIME`] ago.
    fn is_unknown(&self, tenant: TenantId) -> bool {
        self.unknown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&tenant)
            .is_some_and(|read_at| read_at.elapsed() < UNKNOWN_TENANT_LIFETIME)
    }

    /// Records that the directory does not hold `tenant`, unless
    /// [`MAX_UNKNOWN_TENANTS`] identifiers read less than
    /// [`UNKNOWN_TENANT_LIFETIME`] ago are kept.
    fn record_unknown(&self, tenant: TenantId) {
        let mut unknown = self.unknown.lock().unwrap_or_else(PoisonError::into_inner);
        if unknown.len() >= MAX_UNKNOWN_TENANTS {
            unknown.retain(|_, read_at| read_at.elapsed() < UNKNOWN_TENANT_LIFETIME);
        }
        if unknown.len() < MAX_UNKNOWN_TENANTS {
            unknown.insert(tenant, Instant::now());
        }
    }
}

/// The task that reads the suspended tenants of a directory whenever a
/// notification on `main` says that one was suspended or reinstated, and
/// every [`SUSPENSIONS_READ_INTERVAL`]. It stops when dropped.
#[derive(Debug)]
pub(crate) struct Refresher(AbortHandle);

impl Refresher {
    /// Reads the suspended tenants of `directory`, and then starts reading
    /// them again whenever they may have changed.
    ///
    /// # Errors
    ///
    /// Returns the database's error when the first read fails.
    pub(crate) async fn start(directory: Arc<Directory>) -> Result<Self, sqlx::Error> {
        directory.read_suspensions().await?;
        Ok(Self(
            tokio::spawn(keep_reading_suspensions(directory)).abort_handle(),
        ))
    }
}

impl Drop for Refresher {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The key that signs the asset URL grants of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_asset_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT asset_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// The key that encrypts the event positions of the transaction's tenant.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_event_key(transaction: &mut Transaction) -> Result<Vec<u8>, sqlx::Error> {
    sqlx::query_scalar("SELECT event_key FROM tenants")
        .fetch_one(&mut **transaction)
        .await
}

/// A tenant whose database cannot be found. The request that needs it
/// fails until the directory or the configuration is repaired.
#[derive(Debug, Error)]
pub enum TenantLookupError {
    /// The directory places the tenant on a database that is not
    /// configured.
    #[error("the tenant directory names the unconfigured database {0}")]
    UnknownDatabase(DatabaseName),
    /// The database failed.
    #[error("the database failed")]
    Database(#[from] sqlx::Error),
}

impl From<TenantLookupError> for ApiError {
    /// A directory that names a database not configured is the operator's
    /// to repair.
    fn from(error: TenantLookupError) -> Self {
        match error {
            TenantLookupError::Database(error) => error.into(),
            TenantLookupError::UnknownDatabase(_) => ApiError::internal(
                "tenant directory lookup failed",
                [("error", json!(log::chain(&error)))],
            ),
        }
    }
}

/// The suspended tenants, as the directory was last read.
#[derive(Debug)]
struct Suspensions {
    tenants: HashSet<TenantId>,
    /// When the last successful read began, or `None` before the first.
    read_at: Option<Instant>,
    /// The suspensions and reinstatements this instance committed since the
    /// last successful read began.
    recorded: HashMap<TenantId, Recorded>,
}

impl Suspensions {
    /// Takes `tenant` as suspended or not, as this instance committed before
    /// `at`.
    fn record(&mut self, tenant: TenantId, suspended: bool, at: Instant) {
        self.apply(tenant, suspended);
        self.recorded.insert(tenant, Recorded { suspended, at });
    }

    /// Takes `suspended` as the suspended tenants, read by a read that began
    /// at `started`, with what this instance recorded since.
    fn read(&mut self, suspended: HashSet<TenantId>, started: Instant) {
        self.tenants = suspended;
        self.read_at = Some(started);
        self.recorded.retain(|_, recorded| recorded.at >= started);
        let recorded: Vec<(TenantId, Recorded)> = self
            .recorded
            .iter()
            .map(|(tenant, recorded)| (*tenant, *recorded))
            .collect();
        for (tenant, recorded) in recorded {
            self.apply(tenant, recorded.suspended);
        }
    }

    /// Takes `tenant` as suspended or not.
    fn apply(&mut self, tenant: TenantId, suspended: bool) {
        if suspended {
            self.tenants.insert(tenant);
        } else {
            self.tenants.remove(&tenant);
        }
    }

    /// Whether they were read less than [`SUSPENSIONS_KNOWN`] ago.
    fn known(&self) -> bool {
        self.read_at
            .is_some_and(|read_at| read_at.elapsed() < SUSPENSIONS_KNOWN)
    }
}

/// A suspension or reinstatement this instance committed.
#[derive(Debug, Clone, Copy)]
struct Recorded {
    suspended: bool,
    /// When it was recorded, after its commit.
    at: Instant,
}

/// Reads the suspended tenants of `directory` until aborted: whenever a
/// change is notified, and at least every [`SUSPENSIONS_READ_INTERVAL`],
/// each within [`SUSPENSIONS_READ_DEADLINE`]. A failed read is logged, and
/// the next one comes within the interval.
///
/// A change notified between the read [`Refresher::start`] made and the
/// first wait here wakes no one, and is read within the interval.
async fn keep_reading_suspensions(directory: Arc<Directory>) {
    let main = directory.databases.main().clone();
    let waiter = main.waiting().wait_for(Subject::Directory);
    let mut change = waiter.next_change();
    loop {
        // A wait that times out is the periodic read; nothing is lost.
        let _ = tokio::time::timeout(SUSPENSIONS_READ_INTERVAL, &mut change).await;
        // Registered before the read, so that a change committed while the
        // directory is read wakes the next wait.
        change = waiter.next_change();
        if let Err(error) = within(SUSPENSIONS_READ_DEADLINE, directory.read_suspensions()).await {
            log::error(
                "the suspended tenants cannot be read",
                [("error", json!(log::chain(&error)))],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    use super::*;

    #[test]
    fn a_tenant_not_found_for_a_busy_database_is_answered_as_unavailable() {
        let busy = TenantLookupError::Database(sqlx::Error::PoolTimedOut);
        let problem = ApiError::from(busy).into_response();
        assert_eq!(problem.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    fn suspensions() -> Suspensions {
        Suspensions {
            tenants: HashSet::new(),
            read_at: None,
            recorded: HashMap::new(),
        }
    }

    #[test]
    fn a_suspension_recorded_during_a_read_outlasts_the_read() {
        let tenant = TenantId::generate();
        let mut suspensions = suspensions();
        let started = Instant::now();
        suspensions.record(tenant, true, started + Duration::from_millis(1));
        suspensions.read(HashSet::new(), started);
        assert_eq!(suspensions.tenants, HashSet::from([tenant]));
    }

    #[test]
    fn a_suspension_recorded_before_a_read_gives_way_to_the_read() {
        let tenant = TenantId::generate();
        let mut suspensions = suspensions();
        let recorded = Instant::now();
        suspensions.record(tenant, true, recorded);
        suspensions.read(HashSet::new(), recorded + Duration::from_millis(1));
        assert_eq!(suspensions.tenants, HashSet::new());
        assert!(suspensions.recorded.is_empty(), "the record is forgotten");
    }
}
