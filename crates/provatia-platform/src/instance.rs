//! An instance of the assessment platform: what it serves, whether it can,
//! and how it stops.

use std::sync::Arc;

use axum::Router;
use provatia_service::Service;
use sqlx::PgPool;
use tokio::time::{Instant, timeout_at};

use crate::endpoints;
use crate::pages::Pages;
use crate::state::ApiState;

/// The API with its state, and the pages of the two interfaces.
#[derive(Debug, Clone)]
pub struct Instance {
    state: ApiState,
    pages: Arc<Pages>,
}

impl Instance {
    /// The instance of the API with `state` and of `pages`.
    #[must_use]
    pub fn new(state: ApiState, pages: Pages) -> Self {
        Self {
            state,
            pages: Arc::new(pages),
        }
    }
}

impl Service for Instance {
    fn router(&self) -> Router {
        endpoints::router(self.state.clone()).merge(self.pages.router())
    }

    /// The database alone: the kernel is not asked whether it answers, so
    /// that an instance whose kernel does not still serves what needs none.
    fn pool(&self) -> PgPool {
        self.state.pool().clone()
    }

    fn ready(&self) -> impl Future<Output = bool> {
        std::future::ready(self.state.noting.holds())
    }

    /// Stops the wait of every waiting request, which answers with the state
    /// it reads.
    fn stop_waiting(&self) {
        self.state.stop_waiting();
    }

    /// Waits until the last changes are notified, for the requests that wait
    /// on other instances.
    async fn stop_working(&self, _finish_by: Instant, deadline: Instant) {
        // One not sent by then delays the requests that wait for it until
        // their wait elapses, and loses nothing.
        let _ = timeout_at(deadline, self.state.notifications_sent()).await;
    }
}
