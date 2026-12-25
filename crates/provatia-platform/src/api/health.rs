//! The health endpoints, taking no credential, which an orchestrator polls:
//! liveness, which answers while the process runs, and readiness, which
//! answers 200 while the instance reads from its database, and 503
//! otherwise and once a signal has begun to stop it. Readiness does not
//! depend on the kernel, so that an instance whose kernel is unreachable
//! still serves what needs no kernel.

use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use provatia_service::log;
use serde_json::json;

use crate::state::ApiState;

/// How long readiness waits for its read of the database before the
/// instance counts as unready.
const READINESS_TIMEOUT: Duration = Duration::from_secs(1);

/// The health endpoints.
pub(crate) fn router() -> Router<ApiState> {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
}

/// Answers 200 while the process runs.
async fn live() -> StatusCode {
    StatusCode::OK
}

/// Answers 503 once the instance has begun to stop; otherwise 200 when
/// `SELECT 1` is answered by the database within [`READINESS_TIMEOUT`],
/// and 503, logging why, when it is not.
async fn ready(State(state): State<ApiState>) -> StatusCode {
    if !state.serving() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }
    let read = sqlx::query("SELECT 1").execute(state.pool());
    let cause = match tokio::time::timeout(READINESS_TIMEOUT, read).await {
        Ok(Ok(_)) => return StatusCode::OK,
        Ok(Err(error)) => log::chain(&error),
        Err(elapsed) => log::chain(&elapsed),
    };
    log::warning("the database cannot be read", [("error", json!(cause))]);
    StatusCode::SERVICE_UNAVAILABLE
}
