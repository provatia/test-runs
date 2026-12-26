//! The deletion of what has expired: the logins, the choices of a further
//! attempt, and the deep linking sessions that nobody came back to, of every
//! learning platform.

use std::time::Duration;

use provatia_service::transactions::unless_server_gone;
use provatia_service::{Background, log};
use serde_json::json;
use sqlx::PgPool;

use crate::deep_linking::sessions;
use crate::launch::{choices, pending_logins};

/// How often what has expired is deleted.
const INTERVAL: Duration = Duration::from_mins(1);

/// Starts deleting what has expired, at once and each minute from then on. A
/// failure is logged, and the next round deletes what it left.
pub fn start_deletion(pool: PgPool) -> Background {
    Background::start(async move {
        loop {
            if let Err(error) = unless_server_gone(delete_expired(&pool)).await {
                log::error(
                    "what has expired cannot be deleted",
                    [("error", json!(log::chain(&error)))],
                );
            }
            tokio::time::sleep(INTERVAL).await;
        }
    })
}

/// Deletes what has expired by now.
async fn delete_expired(pool: &PgPool) -> Result<(), sqlx::Error> {
    pending_logins::delete_expired(pool).await?;
    choices::delete_expired(pool).await?;
    sessions::delete_expired(pool).await
}
