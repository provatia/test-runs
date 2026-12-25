//! The health endpoints, which answer without a credential: liveness, and
//! readiness, which depends on every database and the object store.

use std::net::SocketAddr;

use provatia_kernel::configuration::{self, DatabaseName};
use provatia_service_testing::http_client;
use reqwest::{Method, StatusCode, Url};
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{JoinHandle, JoinSet};
use uuid::Uuid;

use crate::support::{BACKENDS, Backend, Installation, eu2, poll, test_s3_endpoint};

/// The status of `path` of the kernel at `url`, requested without a
/// credential.
async fn status(url: &Url, path: &str) -> StatusCode {
    http_client()
        .get(url.join(path).expect("a path"))
        .send()
        .await
        .expect("the kernel answers")
        .status()
}

/// The status of readiness of the kernel at `url` once it is `expected`,
/// or the last one read when [`poll`] stops waiting.
async fn readiness_once(url: &Url, expected: StatusCode) -> StatusCode {
    poll(
        async || status(url, "/health/ready").await,
        |status| *status == expected,
    )
    .await
}

/// A local port whose connections are forwarded to another address until
/// this is dropped, which closes the port and every connection forwarded,
/// as a service that stops answering does.
struct Forwarder {
    address: SocketAddr,
    task: JoinHandle<()>,
}

impl Forwarder {
    /// Forwards the connections of a free local port to `target`.
    async fn to(target: SocketAddr) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a local port is listened on");
        let address = listener.local_addr().expect("the port listened on");
        let task = tokio::spawn(async move {
            // Dropped with the task, which ends every connection forwarded.
            let mut connections = JoinSet::new();
            while let Ok((mut accepted, _)) = listener.accept().await {
                connections.spawn(async move {
                    if let Ok(mut forwarded) = TcpStream::connect(target).await {
                        // A connection that ends, either way, has nothing
                        // left to forward.
                        let _ = copy_bidirectional(&mut accepted, &mut forwarded).await;
                    }
                });
            }
        });
        Self { address, task }
    }

    /// The `http` URL of the forwarded port.
    fn url(&self) -> String {
        format!("http://{}", self.address)
    }
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// kernel/operations#Every dependency reachable
#[tokio::test]
async fn readiness_answers_200_while_both_databases_and_the_object_store_answer() {
    let eu2 = eu2();
    for backend in BACKENDS {
        let installation = Installation::with(&[DatabaseName::main(), eu2.clone()], backend).await;
        let server = installation.serve().await;
        assert_eq!(
            readiness_once(server.url(), StatusCode::OK).await,
            StatusCode::OK,
            "{backend:?}"
        );
        assert_eq!(
            status(server.url(), "/health/live").await,
            StatusCode::OK,
            "{backend:?}"
        );
    }
}

/// services/operations#Database unreachable
#[tokio::test]
async fn readiness_answers_503_and_liveness_200_once_a_database_is_unreachable() {
    let eu2 = eu2();
    let installation = Installation::with_databases(&[DatabaseName::main(), eu2.clone()]).await;
    let server = installation.serve().await;
    assert_eq!(
        readiness_once(server.url(), StatusCode::OK).await,
        StatusCode::OK
    );
    let database = installation.database(&eu2);

    database.allow_connections(false).await;
    let unreachable = readiness_once(server.url(), StatusCode::SERVICE_UNAVAILABLE).await;
    let live = status(server.url(), "/health/live").await;
    database.allow_connections(true).await;

    assert_eq!(unreachable, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(live, StatusCode::OK);
    assert_eq!(
        readiness_once(server.url(), StatusCode::OK).await,
        StatusCode::OK,
        "the database is reachable again"
    );
}

/// kernel/operations#Object store unreachable
#[tokio::test]
async fn readiness_answers_503_once_the_object_store_is_unreachable() {
    let installation = Installation::on_backend(Backend::Filesystem).await;
    let server = installation.serve().await;
    let directory = installation.object_store_directory();
    let away = directory.with_extension("away");

    std::fs::rename(directory, &away).expect("the object store's directory is moved away");
    let unreachable = readiness_once(server.url(), StatusCode::SERVICE_UNAVAILABLE).await;
    std::fs::rename(&away, directory).expect("the object store's directory is moved back");

    assert_eq!(unreachable, StatusCode::SERVICE_UNAVAILABLE, "a directory");
    assert_eq!(
        readiness_once(server.url(), StatusCode::OK).await,
        StatusCode::OK,
        "the directory is reachable again"
    );

    let installation = Installation::on_backend(Backend::S3).await;
    let service = Url::parse(&test_s3_endpoint()).expect("the service's URL");
    let service = service
        .socket_addrs(|| None)
        .expect("the service's address")[0];
    let forwarder = Forwarder::to(service).await;
    let mut kernel = installation
        .spawn(&[(configuration::S3_ENDPOINT, &forwarder.url())])
        .await;
    let reachable = readiness_once(&kernel.url, StatusCode::OK).await;

    drop(forwarder);
    let unreachable = readiness_once(&kernel.url, StatusCode::SERVICE_UNAVAILABLE).await;
    kernel.stop().await;

    assert_eq!(reachable, StatusCode::OK, "a bucket");
    assert_eq!(
        unreachable,
        StatusCode::SERVICE_UNAVAILABLE,
        "a bucket of a service that no longer answers"
    );
}

/// kernel/operations#Bucket missing
#[tokio::test]
async fn readiness_answers_503_while_the_service_has_no_such_bucket() {
    let installation = Installation::on_backend(Backend::S3).await;
    let name = format!("provatia-test-{}", Uuid::now_v7().simple());
    let bucket = format!("{}/{name}", test_s3_endpoint());
    let ask = async |method: Method| {
        let answered = http_client().request(method, &bucket).send().await;
        let answered = answered.expect("the S3-compatible service answers");
        assert!(answered.status().is_success(), "{}", answered.status());
    };
    ask(Method::PUT).await;
    let mut kernel = installation
        .spawn(&[(configuration::OBJECT_STORE_URL, &format!("s3://{name}"))])
        .await;
    let present = readiness_once(&kernel.url, StatusCode::OK).await;
    ask(Method::DELETE).await;
    let missing = readiness_once(&kernel.url, StatusCode::SERVICE_UNAVAILABLE).await;
    kernel.stop().await;

    assert_eq!(
        (present, missing),
        (StatusCode::OK, StatusCode::SERVICE_UNAVAILABLE)
    );
}
