//! Serving the assessment platform, exporting its telemetry when its
//! configuration names a collector.

use axum::{Router, middleware};
use provatia_service::telemetry::{self, Telemetry, TelemetryStartError};
use provatia_service::{EXIT_MARGIN, ListenError, Listener, SHUTDOWN, TERMINATION_PERIOD, headers};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;
use tokio::time::Instant;

use crate::configuration::Configuration;
use crate::endpoints;
use crate::pages::Pages;
use crate::score_reports::document::ReportFonts;
use crate::state::ApiState;

/// Serves the assessment platform, its API and `pages`, those of its two
/// interfaces, drawing the documents of score reports in `report_fonts`, on
/// the configured address until the process is interrupted
/// or terminated, then stops as [`SHUTDOWN`] says: unready from the signal,
/// its waiting requests answered once it accepts no connection, its last
/// notifications sent once serving ends, for the requests that wait on
/// another instance, and its follower and its queue's worker stopped as it
/// exits.
///
/// # Errors
///
/// Returns why the address cannot be listened on.
pub async fn serve(
    configuration: Configuration,
    pool: PgPool,
    pages: Pages,
    report_fonts: ReportFonts,
) -> Result<(), ServeError> {
    let telemetry = configuration
        .otlp_endpoint
        .as_deref()
        .map(|endpoint| Telemetry::start(endpoint, "provatia-platform"))
        .transpose()
        .map_err(ServeError::Telemetry)?;
    telemetry::propagate_trace_context();
    let state = ApiState::start(pool, &configuration, report_fonts)
        .await
        .map_err(ServeError::Notifications)?;
    let listener = Listener::bind(configuration.listen_address).map_err(ServeError::Http)?;
    listener.log_listening(
        configuration.otlp_endpoint.as_deref(),
        [(
            "kernel_url",
            json!(configuration.kernel_url.as_url().as_str()),
        )],
    );
    let (signaled, closed) = (listener.signaled(), listener.closed());
    let stopping = state.clone();
    // The task ends once serving ends, either way.
    let stop = tokio::spawn(async move {
        let signaled = signaled.await;
        if signaled.is_some() {
            stopping.begin_stopping();
        }
        closed.await;
        stopping.stop_waiting();
        signaled
    });
    listener.serve(app(state.clone(), pages), SHUTDOWN).await;
    // A task that panicked has printed why, and the deadline then counts from
    // now.
    let signaled = stop.await.ok().flatten().unwrap_or_else(Instant::now);
    let deadline = signaled + TERMINATION_PERIOD - EXIT_MARGIN;
    // One not sent by then delays the requests that wait for it until their
    // wait elapses, and loses nothing.
    let _ = tokio::time::timeout_at(deadline, state.notifications_sent()).await;
    if let Some(telemetry) = telemetry {
        telemetry.shutdown(deadline).await;
    }
    Ok(())
}

/// What an instance serves with `state`: its API and `pages`, every request
/// of either observed with its span and duration.
pub fn app(state: ApiState, pages: Pages) -> Router {
    headers::with_security_headers(
        endpoints::router(state)
            .merge(pages.router())
            .layer(middleware::from_fn(telemetry::observe)),
    )
}

/// The assessment platform cannot be served.
#[derive(Debug, Error)]
pub enum ServeError {
    /// Telemetry cannot start.
    #[error("telemetry does not start")]
    Telemetry(#[source] TelemetryStartError),
    /// The outbox or the listener of notifications cannot connect to the
    /// database.
    #[error("the database cannot be listened on for notifications")]
    Notifications(#[source] sqlx::Error),
    /// The address cannot be listened on.
    #[error(transparent)]
    Http(ListenError),
}
