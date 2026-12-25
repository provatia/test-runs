//! Serving the tool.

use provatia_service::telemetry::{self, Telemetry, TelemetryStartError};
use provatia_service::{
    EXIT_MARGIN, ListenError, Listener, SHUTDOWN, TERMINATION_PERIOD, report_pool_use,
};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;
use tokio::time::Instant;

use crate::configuration::Configuration;
use crate::signing_keys::SigningKeyError;
use crate::state::ToolState;
use crate::{endpoints, metrics, score_publication};

/// Serves the tool on the configured address and publishes scores until the
/// process is interrupted or terminated, then stops as [`SHUTDOWN`] says,
/// reporting itself unready from the signal on, and last exports the
/// telemetry still unsent, by [`EXIT_MARGIN`] before the end of
/// [`TERMINATION_PERIOD`] after the signal. A signing key is generated
/// first when the tool has none.
///
/// # Errors
///
/// Returns why telemetry cannot start, why the signing keys cannot be
/// generated, stored, or read, or why the address cannot be listened on.
pub async fn serve(configuration: Configuration, pool: PgPool) -> Result<(), ToolServeError> {
    let telemetry = configuration
        .otlp_endpoint
        .as_deref()
        .map(|endpoint| Telemetry::start(endpoint, "provatia-lti-tool"))
        .transpose()
        .map_err(ToolServeError::Telemetry)?;
    telemetry::propagate_trace_context();
    metrics::report_waiting(pool.clone());
    report_pool_use(vec![("main".to_owned(), pool.clone())]);
    let state = ToolState::load(pool, configuration)
        .await
        .map_err(ToolServeError::SigningKey)?;
    let listener =
        Listener::bind(state.configuration.listen_address).map_err(ToolServeError::Http)?;
    listener.log_listening(
        state.configuration.otlp_endpoint.as_deref(),
        [(
            "login_url",
            json!(state.configuration.public_urls.login.as_str()),
        )],
    );
    let signaled = listener.signaled();
    let stopping = state.clone();
    // The task ends once serving ends, either way.
    let stop = tokio::spawn(async move {
        let signaled = signaled.await;
        if signaled.is_some() {
            stopping.stop_serving();
        }
        signaled
    });
    let publication = score_publication::spawn(state.clone());
    listener.serve(endpoints::router(state), SHUTDOWN).await;
    publication.abort();
    if let Some(telemetry) = telemetry {
        // A task that panicked has printed why, and the deadline then counts
        // from now.
        let signaled = stop.await.ok().flatten().unwrap_or_else(Instant::now);
        telemetry
            .shutdown(signaled + TERMINATION_PERIOD - EXIT_MARGIN)
            .await;
    }
    Ok(())
}

/// The tool cannot start serving.
#[derive(Debug, Error)]
pub enum ToolServeError {
    /// Telemetry cannot start.
    #[error("telemetry does not start")]
    Telemetry(#[source] TelemetryStartError),
    /// The signing keys cannot be generated, stored, or read.
    #[error("the signing keys cannot be generated, stored, or read")]
    SigningKey(#[source] SigningKeyError),
    /// The address cannot be listened on.
    #[error("the address cannot be listened on")]
    Http(#[source] ListenError),
}
