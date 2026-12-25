//! The deletion of what has expired: the idempotency keys no request honours
//! any more, the candidate session tokens past their expiry, and the events
//! older than the log keeps them (`specs/kernel/operations` "Expired
//! records").
//!
//! A request deletes only its own key once expired, so that requests with
//! different keys never wait for each other; the rest are deleted here, in
//! batches that pass over the rows a request holds.

use std::sync::Arc;
use std::time::Duration;

use provatia_api::EVENT_LIFETIME;
use provatia_service::log;
use serde_json::json;
use tokio::task::AbortHandle;

use crate::api::idempotency::KEY_LIFETIME;
use crate::database::{Database, Databases, directory_transaction, unless_server_gone};
use crate::leases::{InstallationLease, LeasedWork};
use crate::tenancy::Directory;

/// How long after a deletion of what has expired ended the next begins: half
/// of the hour within which a row is deleted once expired, so that the other
/// half is left for the deletion itself.
pub const EXPIRY_INTERVAL: Duration = Duration::from_mins(30);

/// The rows of one table that one statement deletes, so that a statement
/// holds its locks briefly. Chosen, not measured.
const MAX_DELETED_AT_ONCE: i32 = 1000;

/// What a deletion of what has expired deleted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Expired {
    /// The idempotency keys of tenants and of the operator.
    pub idempotency_keys: i64,
    /// The candidate session tokens.
    pub candidate_session_tokens: i64,
    /// The events.
    pub events: i64,
}

/// The task that deletes what has expired while the instance holds the
/// lease on it. It stops when dropped.
#[derive(Debug)]
pub(crate) struct Expiry(AbortHandle);

impl Expiry {
    /// Starts deleting what has expired in the databases of `directory`,
    /// every [`EXPIRY_INTERVAL`].
    pub(crate) fn start(directory: Arc<Directory>) -> Self {
        Self(tokio::spawn(keep_expiring(directory)).abort_handle())
    }
}

impl Drop for Expiry {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Deletes from every database of `databases` the idempotency keys first
/// used more than `KEY_LIFETIME` ago, the candidate session tokens that have
/// expired, and the events recorded more than [`EVENT_LIFETIME`] ago.
///
/// # Errors
///
/// Returns the error of the tenant directory's database; what was deleted
/// before it stays deleted. Another database's failure is logged, and the
/// rows of the others are deleted.
pub async fn expire(databases: &Databases) -> Result<Expired, sqlx::Error> {
    expire_while(databases, None).await
}

/// Deletes what has expired until aborted, once every [`EXPIRY_INTERVAL`]
/// across the installation.
async fn keep_expiring(directory: Arc<Directory>) {
    let lease = InstallationLease::new(LeasedWork::Expiry);
    let databases = directory.databases();
    let main = databases.directory();
    loop {
        lease.next_run(main, EXPIRY_INTERVAL).await;
        expire_logged(databases, &lease).await;
        lease.end_run(main).await;
    }
}

/// Deletes what has expired from `databases` while this instance holds
/// `lease`, and logs what it deleted, or why it did not.
async fn expire_logged(databases: &Databases, lease: &InstallationLease) {
    let expiring = expire_while(databases, Some(lease));
    match unless_server_gone(expiring).await {
        Ok(expired) if expired != Expired::default() => log::info(
            "expired records were deleted",
            [
                ("idempotency_keys", json!(expired.idempotency_keys)),
                (
                    "candidate_session_tokens",
                    json!(expired.candidate_session_tokens),
                ),
                ("events", json!(expired.events)),
            ],
        ),
        Ok(_) => {}
        Err(error) => log::error(
            "expired records were not deleted",
            [("error", json!(log::chain(&error)))],
        ),
    }
}

/// [`expire`], taking or renewing `lease`, if given, on the tenant directory
/// before each batch, and stopping once another instance holds it.
async fn expire_while(
    databases: &Databases,
    lease: Option<&InstallationLease>,
) -> Result<Expired, sqlx::Error> {
    let mut expired = Expired::default();
    if !holds(databases, lease).await? {
        return Ok(expired);
    }
    match unless_server_gone(expire_operator_keys(databases)).await {
        Ok(keys) => expired.idempotency_keys += keys,
        // As for a database below.
        Err(error) => log::error(
            "the operator's expired idempotency keys were not deleted",
            [("error", json!(log::chain(&error)))],
        ),
    }
    for (name, database) in databases.by_name() {
        match unless_server_gone(expire_in((databases, lease), database)).await {
            Ok(Some(of_database)) => {
                expired.idempotency_keys += of_database.idempotency_keys;
                expired.candidate_session_tokens += of_database.candidate_session_tokens;
                expired.events += of_database.events;
            }
            Ok(None) => break,
            // A database's failure leaves its rows to the next deletion, and
            // the other databases' rows are deleted, while the lease holds.
            Err(error) => {
                log::error(
                    "the expired records of a database were not deleted",
                    [
                        ("database", json!(name.as_str())),
                        ("error", json!(log::chain(&error))),
                    ],
                );
                if !holds(databases, lease).await? {
                    break;
                }
            }
        }
    }
    Ok(expired)
}

/// Deletes the operator's idempotency keys that have expired, and returns
/// their number.
async fn expire_operator_keys(databases: &Databases) -> Result<i64, sqlx::Error> {
    let mut transaction = directory_transaction(databases.directory()).await?;
    let deleted =
        sqlx::query("DELETE FROM operator_idempotency_keys WHERE created_at < now() - $1")
            .bind(KEY_LIFETIME)
            .execute(&mut *transaction)
            .await?
            .rows_affected()
            .cast_signed();
    transaction.commit().await?;
    Ok(deleted)
}

/// What [`delete_expired`] deletes from `database`; `None` once another
/// instance holds `lease`.
async fn expire_in(
    (databases, lease): (&Databases, Option<&InstallationLease>),
    database: &Database,
) -> Result<Option<Expired>, sqlx::Error> {
    let mut deleted = [0; 3];
    for (deleted, (statement, kept)) in deleted.iter_mut().zip([
        (
            "SELECT provatia_delete_expired_idempotency_keys(now() - $1, $2)",
            KEY_LIFETIME,
        ),
        (
            "SELECT provatia_delete_expired_candidate_session_tokens(now() - $1, $2)",
            Duration::ZERO,
        ),
        (
            "SELECT provatia_delete_expired_events(now() - $1, $2)",
            EVENT_LIFETIME,
        ),
    ]) {
        match delete_expired((databases, lease), database, statement, kept).await? {
            Some(rows) => *deleted = rows,
            None => return Ok(None),
        }
    }
    let [idempotency_keys, candidate_session_tokens, events] = deleted;
    Ok(Some(Expired {
        idempotency_keys,
        candidate_session_tokens,
        events,
    }))
}

/// Whether this instance holds `lease`, if given, on the tenant directory of
/// `databases`, taking or renewing it.
async fn holds(
    databases: &Databases,
    lease: Option<&InstallationLease>,
) -> Result<bool, sqlx::Error> {
    match lease {
        Some(lease) => lease.hold(databases.directory()).await,
        None => Ok(true),
    }
}

/// Runs `statement`, a function deleting at most [`MAX_DELETED_AT_ONCE`]
/// rows whose stamp is more than `kept` ago by the clock that gave it, that
/// of `database`, until it deletes fewer, holding `lease` of `databases`
/// before each run; how many it deleted, or `None` once another instance
/// holds the lease.
async fn delete_expired(
    (databases, lease): (&Databases, Option<&InstallationLease>),
    database: &Database,
    statement: &'static str,
    kept: Duration,
) -> Result<Option<i64>, sqlx::Error> {
    let mut deleted = 0;
    loop {
        if !holds(databases, lease).await? {
            return Ok(None);
        }
        let mut transaction = directory_transaction(database).await?;
        let batch: i64 = sqlx::query_scalar(statement)
            .bind(kept)
            .bind(MAX_DELETED_AT_ONCE)
            .fetch_one(&mut *transaction)
            .await?;
        transaction.commit().await?;
        deleted += batch;
        if batch < i64::from(MAX_DELETED_AT_ONCE) {
            return Ok(Some(deleted));
        }
    }
}
