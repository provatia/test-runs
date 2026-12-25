//! The health endpoints of every service, which take no credential and
//! which an orchestrator polls: liveness, which answers while the process
//! runs, and readiness, which answers 200 while a database of the instance
//! answers it, and 503 otherwise and from a signal that stops the process on,
//! so that no more requests are sent to it.

use std::error::Error;
use std::time::Duration;

use axum::http::StatusCode;
use axum::routing::get;
use axum::{Router, middleware};
use serde_json::json;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::process::Service;
use crate::transactions::Connection;
use crate::{DATABASE_CONNECT_TIMEOUT, headers, log, telemetry};

/// The longest readiness waits for what an instance depends on: as long as a
/// request waits for a connection to a database, so that readiness fails
/// when requests would.
const READINESS_TIMEOUT: Duration = DATABASE_CONNECT_TIMEOUT;

/// Whether `dependency` answers `asked` within the 10 seconds readiness
/// waits; when it does not, it is logged with the cause.
pub async fn reachable<T, E: Error>(
    dependency: &str,
    asked: impl Future<Output = Result<T, E>>,
) -> bool {
    let cause = match timeout(READINESS_TIMEOUT, asked).await {
        Ok(Ok(_)) => return true,
        Ok(Err(error)) => log::chain(&error),
        Err(elapsed) => log::chain(&elapsed),
    };
    log::warning(
        "a dependency is not reachable",
        [("dependency", json!(dependency)), ("error", json!(cause))],
    );
    false
}

/// Whether a database of `service` answers a query, told as soon as one has,
/// and what else it depends on answers it. The instances share their
/// databases, so the loss of one that others outlast would else take every
/// instance out of service at once.
async fn ready(service: &impl Service) -> bool {
    let mut asked: JoinSet<bool> = service
        .pools()
        .into_iter()
        .map(|(name, pool)| async move {
            reachable(&format!("database {name}"), async {
                let mut connection = Connection::take(&pool).await?;
                sqlx::query("SELECT 1").execute(&mut *connection).await
            })
            .await
        })
        .collect();
    let mut answers = false;
    while !answers && let Some(answered) = asked.join_next().await {
        answers = answered.unwrap_or(false);
    }
    // The others are asked on, so that each that does not answer is logged.
    asked.detach_all();
    answers && service.ready().await
}

/// The health endpoints of `service`, unready while `stopping` is `true`.
pub(crate) fn router(service: impl Service, stopping: watch::Receiver<bool>) -> Router {
    let readiness = async move || {
        if !*stopping.borrow() && ready(&service).await {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        }
    };
    let router = Router::new()
        .route("/health/live", get(async || StatusCode::OK))
        .route("/health/ready", get(readiness))
        .route_layer(middleware::from_fn(telemetry::record_route));
    headers::with_answer_headers(router)
}
