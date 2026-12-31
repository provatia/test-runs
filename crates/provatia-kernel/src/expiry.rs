//! The deletion of what has expired: the idempotency keys no request honours
//! any more, the candidate session tokens past their expiry, and the events
//! older than the log keeps them (`specs/kernel/operations` "Expired
//! records").
//!
//! A request claims its own key anew once expired, and touches no other, so
//! that requests with different keys never wait for each other; the rest are
//! deleted here, in batches that pass over the rows a request holds.

use std::time::Duration;

use provatia_api::EVENT_LIFETIME;
use provatia_service::log;
use provatia_service::transactions::unless_server_gone;
use serde_json::json;

use crate::api::idempotency::KEY_LIFETIME;
use crate::database::{Database, directory_transaction};
use crate::leases::{self, LeasedWork};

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
    /// The idempotency keys.
    pub idempotency_keys: i64,
    /// The candidate session tokens.
    pub candidate_session_tokens: i64,
    /// The events.
    pub events: i64,
}

/// Deletes what has expired from `database` once every [`EXPIRY_INTERVAL`]
/// across the installation, for as long as it is polled, and logs what it
/// deleted, or why it did not, which leaves the rest to the next deletion.
pub(crate) async fn keep_expiring(database: Database) {
    leases::run_every(LeasedWork::Expiry, &database, EXPIRY_INTERVAL, || async {
        match unless_server_gone(expire(&database)).await {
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
    })
    .await;
}

/// Deletes from `database` the idempotency keys first used more than
/// `KEY_LIFETIME` ago, the candidate session tokens that have expired, and the
/// events recorded more than [`EVENT_LIFETIME`] ago, and returns how many.
///
/// # Errors
///
/// Returns the database's error. What was deleted before it stays deleted.
pub async fn expire(database: &Database) -> Result<Expired, sqlx::Error> {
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
