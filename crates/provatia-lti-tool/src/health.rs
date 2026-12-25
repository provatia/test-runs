//! The health endpoints, taking no credential, which an orchestrator polls:
//! liveness, which answers while the process runs, and readiness, which
//! answers 200 while the signing key is read from the tool's database, and
//! 503 otherwise.

use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use provatia_service::{DATABASE_CONNECT_TIMEOUT, log};
use serde_json::json;

use crate::state::ToolState;

/// The path of liveness.
const LIVE: &str = "health/live";
/// The path of readiness.
const READY: &str = "health/ready";

/// The longest readiness waits for the signing key, past which the tool
/// counts as unready: as long as a request waits for a connection to the
/// database, so that readiness fails when requests would.
const READINESS_TIMEOUT: Duration = DATABASE_CONNECT_TIMEOUT;

/// The health endpoints.
pub(crate) fn router() -> Router<ToolState> {
    Router::new()
        .route(&format!("/{LIVE}"), get(live))
        .route(&format!("/{READY}"), get(ready))
}

/// Answers 200 while the process runs.
async fn live() -> StatusCode {
    StatusCode::OK
}

/// Answers 200 when the key that signs now is read from the tool's database
/// within [`READINESS_TIMEOUT`], as signing a message requires and as
/// reading the database does for every launch; 503 otherwise, and once the
/// instance begins to stop, so that the orchestrator stops routing requests
/// to it.
async fn ready(State(state): State<ToolState>) -> StatusCode {
    if !state.serving() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }
    let cause = match tokio::time::timeout(READINESS_TIMEOUT, state.signing_key()).await {
        Ok(Ok(_)) => return StatusCode::OK,
        Ok(Err(error)) => log::chain(&error),
        Err(elapsed) => log::chain(&elapsed),
    };
    log::warning("the signing key cannot be read", [("error", json!(cause))]);
    StatusCode::SERVICE_UNAVAILABLE
}
