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
use provatia_service::transactions::unless_server_gone;
use serde_json::json;

use crate::api::idempotency::KEY_LIFETIME;
use crate::database::{Database, Databases, directory_transaction};
use crate::leases::{self, LeasedWork};
use crate::tenancy::Directory;

/// How long after a deletion of what has expired ended the next begins: half
/// of the hour within which a row is deleted once expired, so that the other
/// half is left for the deletion itself.
pub const EXPIRY_INTERVAL: Duration = Duration::from_mins(30);

/// The rows of one table that one statement deletes, so that a statement
/// holds its locks briefly. Chosen, not measured.
const MAX_DELETED_AT_ONCE: i32 = 1000;

/// Deletes the operator's expired keys as
/// `provatia_delete_expired_idempotency_keys` does the tenants', in the one
/// table of keys that the directory's role deletes from itself.
const DELETE_OPERATOR_KEYS: &str = "WITH deleted AS (
     DELETE FROM operator_idempotency_keys
     WHERE ctid = ANY (ARRAY(
         SELECT ctid FROM operator_idempotency_keys
         WHERE created_at < now() - $1
         ORDER BY created_at LIMIT $2
         FOR UPDATE SKIP LOCKED
     ))
     RETURNING 1
 )
 SELECT count(*) FROM deleted";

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

/// Deletes what has expired from the databases of `directory` once every
/// [`EXPIRY_INTERVAL`] across the installation, for as long as it is polled,
/// and logs what it deleted.
pub(crate) async fn keep_expiring(directory: Arc<Directory>) {
    let databases = directory.databases();
    let main = databases.directory();
    leases::run_every(LeasedWork::Expiry, main, EXPIRY_INTERVAL, || async {
        let expired = expire(databases).await;
        if expired != Expired::default() {
            log::info(
                "expired records were deleted",
                [
                    ("idempotency_keys", json!(expired.idempotency_keys)),
                    (
                        "candidate_session_tokens",
                        json!(expired.candidate_session_tokens),
                    ),
                    ("events", json!(expired.events)),
                ],
            );
        }
    })
    .await;
}

/// Deletes from every database of `databases` the idempotency keys first
/// used more than `KEY_LIFETIME` ago, the candidate session tokens that have
/// expired, and the events recorded more than [`EVENT_LIFETIME`] ago. A
/// database's failure is logged and leaves its rows to the next deletion,
/// and the rows of the others are deleted.
pub async fn expire(databases: &Databases) -> Expired {
    let mut expired = Expired::default();
    let operator_keys = delete_expired(databases.directory(), DELETE_OPERATOR_KEYS, KEY_LIFETIME);
    match unless_server_gone(operator_keys).await {
        Ok(keys) => expired.idempotency_keys += keys,
        Err(error) => log::error(
            "the operator's expired idempotency keys were not deleted",
            [("error", json!(log::chain(&error)))],
        ),
    }
    for (name, database) in databases.with_names() {
        match unless_server_gone(expire_in(database)).await {
            Ok(of_database) => {
                expired.idempotency_keys += of_database.idempotency_keys;
                expired.candidate_session_tokens += of_database.candidate_session_tokens;
                expired.events += of_database.events;
            }
            Err(error) => log::error(
                "the expired records of a database were not deleted",
                [
                    ("database", json!(name.as_str())),
                    ("error", json!(log::chain(&error))),
                ],
            ),
        }
    }
    expired
}

/// Deletes from `database` what has expired, and returns how much.
async fn expire_in(database: &Database) -> Result<Expired, sqlx::Error> {
    Ok(Expired {
        idempotency_keys: delete_expired(
            database,
            "SELECT provatia_delete_expired_idempotency_keys(now() - $1, $2)",
            KEY_LIFETIME,
        )
        .await?,
        candidate_session_tokens: delete_expired(
            database,
            "SELECT provatia_delete_expired_candidate_session_tokens(now() - $1, $2)",
            Duration::ZERO,
        )
        .await?,
        events: delete_expired(
            database,
            "SELECT provatia_delete_expired_events(now() - $1, $2)",
            EVENT_LIFETIME,
        )
        .await?,
    })
}

/// Runs `statement`, which deletes at most [`MAX_DELETED_AT_ONCE`] rows whose
/// stamp is more than `kept` ago by the clock that gave it, that of
/// `database`, until it deletes fewer; how many it deleted.
async fn delete_expired(
    database: &Database,
    statement: &'static str,
    kept: Duration,
) -> Result<i64, sqlx::Error> {
    let mut deleted = 0;
    loop {
        let mut transaction = directory_transaction(database).await?;
        let batch: i64 = sqlx::query_scalar(statement)
            .bind(kept)
            .bind(MAX_DELETED_AT_ONCE)
            .fetch_one(&mut *transaction)
            .await?;
        transaction.commit().await?;
        deleted += batch;
        if batch < i64::from(MAX_DELETED_AT_ONCE) {
            return Ok(deleted);
        }
    }
}
