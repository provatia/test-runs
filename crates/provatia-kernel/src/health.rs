//! The health endpoints, outside `/v1` and taking no credential, which an
//! orchestrator polls: liveness, which answers while the process runs, and
//! readiness, which answers 200 while every configured database and the
//! object store are reachable and the instance knows which tenants are
//! suspended, and 503 otherwise.

use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Router, middleware};
use provatia_service::transactions::Connection;
use provatia_service::{DATABASE_CONNECT_TIMEOUT, log, telemetry};
use serde_json::json;
use tokio::task::JoinSet;
use tokio::time::error::Elapsed;

use crate::instance::Instance;

/// The longest readiness waits for a dependency to answer, past which the
/// dependency counts as unreachable: as long as a request waits for a
/// connection to a database, so that readiness fails when requests would.
const READINESS_TIMEOUT: Duration = DATABASE_CONNECT_TIMEOUT;

/// The health endpoints.
pub(crate) fn router() -> Router<Instance> {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route_layer(middleware::from_fn(telemetry::record_route))
}

/// Answers 200 while the process runs.
async fn live() -> StatusCode {
    StatusCode::OK
}

/// Answers 200 when every configured database and the object store answer
/// within [`READINESS_TIMEOUT`], all asked at once, and the instance knows
/// which tenants are suspended, as authenticating a request requires; 503
/// otherwise, and once the instance begins to stop, so that the
/// orchestrator stops routing requests to it.
async fn ready(State(instance): State<Instance>) -> StatusCode {
    if !instance.serving() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }
    let mut ready = instance.directory().suspensions_known();
    if !ready {
        log::warning(
            "a dependency is not reachable",
            [("dependency", json!("tenant directory"))],
        );
    }
    let mut checks = JoinSet::new();
    for (name, database) in instance.directory().databases().by_name() {
        let dependency = format!("database {name}");
        let pool = database.pool().clone();
        checks.spawn(async move {
            let asking = async {
                let mut connection = Connection::take(&pool).await?;
                sqlx::query("SELECT 1").execute(&mut *connection).await
            };
            let answer = tokio::time::timeout(READINESS_TIMEOUT, asking)
                .await
                .map(|answer| answer.map(|_| ()));
            reachable(&dependency, answer)
        });
    }
    let storage = instance.storage.clone();
    checks.spawn(async move {
        let answer = tokio::time::timeout(READINESS_TIMEOUT, storage.check_reachable()).await;
        reachable("object store", answer)
    });
    while let Some(checked) = checks.join_next().await {
        // A check that panicked has printed why, and counts as a dependency
        // that is not reachable.
        ready &= checked.unwrap_or(false);
    }
    if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

/// Whether `answer`, of `dependency` asked within [`READINESS_TIMEOUT`],
/// shows it reachable; when it does not, it is logged with the cause.
fn reachable<E: std::error::Error>(
    dependency: &str,
    answer: Result<Result<(), E>, Elapsed>,
) -> bool {
    let cause = match answer {
        Ok(Ok(())) => return true,
        Ok(Err(error)) => log::chain(&error),
        Err(elapsed) => log::chain(&elapsed),
    };
    log::warning(
        "a dependency is not reachable",
        [("dependency", json!(dependency)), ("error", json!(cause))],
    );
    false
}
