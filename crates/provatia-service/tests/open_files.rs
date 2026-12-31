//! The connections that a process holds beyond the soft limit of open files
//! it is started with. The limit is one of the whole process, which therefore
//! runs one test.

use std::error::Error;
use std::future::pending;

use axum::Router;
use axum::routing::get;
use nix::sys::resource::{Resource, getrlimit, setrlimit};
use provatia_service::{Process, Service};
use provatia_service_testing::{free_address, http_client};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;

/// A service whose `/wait` answers nobody.
#[derive(Clone)]
struct Waits;

impl Service for Waits {
    fn router(&self) -> Router {
        Router::new().route("/wait", get(pending::<()>))
    }

    fn pool(&self) -> PgPool {
        PgPool::connect_lazy_with(PgConnectOptions::new())
    }
}

/// services/operations#More waiting clients than the soft limit
#[tokio::test]
async fn an_instance_answers_while_more_clients_wait_than_its_soft_limit_of_open_files() {
    let (_, hard_limit) = getrlimit(Resource::RLIMIT_NOFILE).expect("a limit");
    setrlimit(Resource::RLIMIT_NOFILE, 128, hard_limit).expect("a lower soft limit");
    let address = free_address();
    let process = Process::start("provatia-service", None).expect("no collector");
    let starting = async { Ok::<_, Box<dyn Error + Send + Sync>>((Waits, [])) };
    tokio::spawn(process.serve(starting, address));
    let client = http_client();
    let live = format!("http://{address}/health/live");
    while client.get(&live).send().await.is_err() {
        tokio::task::yield_now().await;
    }

    let mut waiting = Vec::new();
    for number in 1..=200 {
        let mut connection = TcpStream::connect(address)
            .await
            .unwrap_or_else(|error| panic!("client {number} is not connected: {error}"));
        connection
            .write_all(b"GET /wait HTTP/1.1\r\nHost: provatia\r\n\r\n")
            .await
            .expect("the request is sent");
        waiting.push(connection);
    }

    let answer = http_client().get(&live).send().await.expect("an answer");
    assert!(answer.status().is_success(), "{}", answer.status());
}
