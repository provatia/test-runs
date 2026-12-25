//! Serving the HTTP API.

use provatia_service::telemetry::{self, SCOPE, Telemetry, TelemetryStartError};
use provatia_service::{EXIT_MARGIN, ListenError, Listener, SHUTDOWN, TERMINATION_PERIOD};
use serde_json::json;
use thiserror::Error;
use tokio::time::Instant;

use crate::configuration::{Configuration, DatabaseName};
use crate::database::Databases;
use crate::endpoints;
use crate::instance::{Instance, InstanceStartError};
use crate::storage::{Storage, StorageOpenError};

/// Serves the HTTP API on the configured address, once a connection listens
/// for notifications on every database, until the process is interrupted
/// or terminated; then stops as [`SHUTDOWN`] says, reporting itself unready
/// and claiming no queued row from the signal on, and returning every
/// waiting request once it accepts no more connections. Its workers finish
/// the rows they hold until the grace ends; last, it releases the rows they
/// still hold and exports the telemetry still unsent, both by `EXIT_MARGIN`
/// before the end of [`TERMINATION_PERIOD`] after the signal.
///
/// # Errors
///
/// Returns why the object store, telemetry, or listening on a database
/// cannot start, or why the address cannot be listened on.
pub async fn serve(
    configuration: &Configuration,
    databases: Databases,
) -> Result<(), ApiServeError> {
    let storage = Storage::open(&configuration.object_store).map_err(ApiServeError::Storage)?;
    let telemetry = configuration
        .otlp_endpoint
        .as_deref()
        .map(|endpoint| Telemetry::start(endpoint, SCOPE))
        .transpose()
        .map_err(ApiServeError::Telemetry)?;
    telemetry::propagate_trace_context();
    let names = json!(
        databases
            .names()
            .map(DatabaseName::as_str)
            .collect::<Vec<_>>()
    );
    let instance = Instance::new(databases, storage, configuration)
        .await
        .map_err(ApiServeError::Start)?;
    let listener = Listener::bind(configuration.listen_address).map_err(ApiServeError::Http)?;
    listener.log_listening(
        configuration.otlp_endpoint.as_deref(),
        [("databases", names)],
    );
    let (signaled, closed) = (listener.signaled(), listener.closed());
    let stopping = instance.clone();
    let stop = tokio::spawn(async move {
        let signaled = signaled.await;
        if signaled.is_some() {
            stopping.stop_claiming();
        }
        closed.await;
        stopping.stop_waiting();
        signaled
    });
    listener
        .serve(endpoints::router(instance.clone()), SHUTDOWN)
        .await;
    // The task ends once serving ends, either way; one that panicked has
    // printed why, and the deadline then counts from now.
    let signaled = stop.await.ok().flatten().unwrap_or_else(Instant::now);
    let finish_by = signaled + SHUTDOWN.delay + SHUTDOWN.grace;
    let deadline = signaled + TERMINATION_PERIOD - EXIT_MARGIN;
    instance.stop_working(finish_by, deadline).await;
    if let Some(telemetry) = telemetry {
        telemetry.shutdown(deadline).await;
    }
    Ok(())
}

/// A kernel that cannot start serving.
#[derive(Debug, Error)]
pub enum ApiServeError {
    /// The object store cannot be opened.
    #[error("the object store does not open")]
    Storage(#[source] StorageOpenError),
    /// Telemetry cannot start.
    #[error("telemetry does not start")]
    Telemetry(#[source] TelemetryStartError),
    /// The kernel instance cannot start.
    #[error("the kernel instance does not start")]
    Start(#[source] InstanceStartError),
    /// The address cannot be listened on.
    #[error("the address cannot be listened on")]
    Http(#[source] ListenError),
}
