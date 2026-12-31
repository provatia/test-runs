//! The health endpoints of every service, which take no credential and
//! which an orchestrator polls: liveness, which answers while the process
//! runs, and readiness, which answers 200 while the instance's database
//! answers it and the service is [ready](Service::ready), and 503 otherwise
//! and from a signal that stops the process on, so that no more requests are
//! sent to it.

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::routing::get;
use axum::{Router, middleware};
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::{Mutex, watch};
use tokio::time::timeout;

use crate::database::connect_beside;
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
    match timeout(READINESS_TIMEOUT, asked).await {
        Ok(Ok(_)) => return true,
        Ok(Err(error)) => log_unreachable(dependency, &error),
        Err(elapsed) => log_unreachable(dependency, &elapsed),
    }
    false
}

/// Logs that `dependency` did not answer, and why.
fn log_unreachable(dependency: &str, error: &dyn Error) {
    log::warning(
        "a dependency is not reachable",
        [
            ("dependency", json!(dependency)),
            ("error", json!(log::chain(error))),
        ],
    );
}

/// The database of an instance, as readiness asks it.
struct Database {
    pool: PgPool,
    /// Held while a connection is opened beside the pool: one at a time, as
    /// anybody may ask for readiness, and as often as they like.
    beside: Mutex<()>,
}

impl Database {
    fn new(pool: PgPool) -> Self {
        Self {
            pool,
            beside: Mutex::default(),
        }
    }

    /// Whether the pool hands out a connection, which it does once the server
    /// has answered on it.
    async fn answers(self: Arc<Self>) -> bool {
        let taken = timeout(READINESS_TIMEOUT, Connection::take(&self.pool)).await;
        let Err(error) = taken.unwrap_or(Err(sqlx::Error::PoolTimedOut)) else {
            return true;
        };
        // Nobody waits for the reason, which may take as long again.
        tokio::spawn(async move { self.log_unreachable(error).await });
        false
    }

    /// Logs that the pool gave no connection, and why: `error`, or what
    /// refuses one beside the pool, when the pool says only that it waited in
    /// vain. When nothing does, its own are all in use.
    async fn log_unreachable(&self, mut error: sqlx::Error) {
        if matches!(error, sqlx::Error::PoolTimedOut) {
            let Ok(_alone) = self.beside.try_lock() else {
                // Whoever holds it logs what it learns.
                return;
            };
            if let Err(refused) = connect_beside(&self.pool).await {
                error = refused;
            }
        }
        log_unreachable("database", &error);
    }
}

/// The health endpoints of `service`, unready while `stopping` is `true`.
pub(crate) fn router(service: impl Service, stopping: watch::Receiver<bool>) -> Router {
    let database = Arc::new(Database::new(service.pool()));
    let readiness = async move || {
        if !*stopping.borrow() && Arc::clone(&database).answers().await && service.ready().await {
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

#[cfg(test)]
mod tests {
    use provatia_service_testing::{FreezingProxy, free_address, server_url};

    use super::*;
    use crate::{connect_options, pool_options};

    /// The database at `url`, whose pool waits for a connection for 100 ms.
    fn database(url: &str) -> Arc<Database> {
        let pool = pool_options()
            .acquire_timeout(Duration::from_millis(100))
            .connect_lazy_with(connect_options(url).expect("a URL"));
        Arc::new(Database::new(pool))
    }

    /// services/operations#Database that gives no connection
    #[tokio::test]
    async fn the_log_tells_a_server_that_refuses_from_a_pool_in_use() {
        let records = log::capture::start();
        let told = |why: &str| {
            let kept = records.kept.lock().expect("the records are read");
            let errors = kept.iter().filter_map(|record| record["error"].as_str());
            errors.filter(|error| error.contains(why)).count()
        };
        let nobody = format!("postgres://a:b@{}/c", free_address());
        let [refusing, asked_already] = [&nobody, &nobody].map(|url| database(url));

        assert!(!refusing.answers().await);
        timeout(Duration::from_secs(10), async {
            loop {
                let written = records.written.notified();
                if told("Connection refused") == 1 {
                    return;
                }
                written.await;
            }
        })
        .await
        .expect("the refusal is logged");
        let _asking = asked_already.beside.lock().await;
        for database in [database(&server_url()), asked_already.clone()] {
            database.log_unreachable(sqlx::Error::PoolTimedOut).await;
        }

        assert_eq!(told("pool timed out"), 1);
        assert_eq!(told("Connection refused"), 1);
    }

    /// services/operations#Database unreachable
    #[tokio::test]
    async fn the_answer_does_not_wait_for_the_reason() {
        let (proxy, through) = FreezingProxy::before(&server_url()).await;
        proxy.freeze();

        let answered = timeout(Duration::from_secs(5), database(&through).answers()).await;

        assert_eq!(answered, Ok(false));
    }
}
