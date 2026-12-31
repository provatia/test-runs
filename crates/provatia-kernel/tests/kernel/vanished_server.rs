//! Requests whose database server is gone, without closing its connections,
//! as when its host or its network fails, or closing them, as when it stops.

use std::time::{Duration, Instant};

use futures_util::future::join_all;
use provatia_kernel::configuration;
use provatia_service_testing::{
    FreezingProxy, LocalServer, end_waiting_connections, free_address, output_within,
    wait_for_locks,
};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};

use crate::support::adaptive::CREDENTIAL_KEY;
use crate::support::documents::item;
use crate::support::{CANDIDATE, Checked, Installation, ORIGIN, SCOPES, TenantClient, poll_within};

/// The connections the instance holds to its database for requests, each
/// taken by one of those that wait as the server goes.
const CONNECTIONS: &str = "4";

/// The longest a test waits for an answer, past the minute within which a
/// request is given up.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(90);

/// A kernel that reaches its database through a proxy, and a client of it.
struct ThroughProxy {
    client: TenantClient,
    proxy: FreezingProxy,
    /// The database, reached directly.
    database: PgPool,
    _kernel: LocalServer,
    _installation: Installation,
}

impl ThroughProxy {
    async fn new() -> Self {
        let installation = Installation::new().await;
        let direct = installation.database().url();
        let (proxy, url) = FreezingProxy::before(direct).await;
        let kernel = installation
            .serve_with(&[
                (configuration::DATABASE_URL, &url),
                (configuration::DATABASE_POOL_SIZE, CONNECTIONS),
            ])
            .await;
        Self {
            client: TenantClient::new(kernel.url(), installation.credential(&SCOPES)).await,
            proxy,
            database: installation.pool(),
            _kernel: kernel,
            _installation: installation,
        }
    }

    /// Replaces the server once `count` statements wait for the lock of
    /// `holder`, so that none of them is ever answered, and returns when.
    async fn replace_server(&self, holder: Transaction<'static, Postgres>, count: i64) -> Instant {
        wait_for_locks(&self.database, count).await;
        self.proxy.freeze();
        self.proxy.thaw();
        let replaced = Instant::now();
        holder.rollback().await.expect("the table is released");
        replaced
    }

    async fn send(&self, request: RequestBuilder) -> Checked {
        self.client.api.send(request.timeout(ANSWER_TIMEOUT)).await
    }

    /// Waits until the instance answers what `ask` asks with success, which it
    /// does once it has noted that it serves.
    async fn serves_again(&self, ask: impl Fn() -> RequestBuilder) {
        let status = poll_within(
            ANSWER_TIMEOUT,
            async || self.send(ask()).await.status,
            |status| *status == StatusCode::OK,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "the instance serves again");
    }
}

/// Locks `table` of `database` against every statement, those that read it
/// included.
async fn lock(database: &PgPool, table: &str) -> Transaction<'static, Postgres> {
    let mut holder = database.begin().await.expect("a transaction begins");
    // The table is one of the kernel's, which the test names.
    sqlx::query(AssertSqlSafe(format!("LOCK TABLE {table}")))
        .execute(&mut *holder)
        .await
        .expect("the table is locked");
    holder
}

/// Checks that `answer`, to a request made at `asked`, says within a minute
/// that the request may be repeated.
fn assert_given_up(answer: &Checked, asked: Instant) {
    assert_eq!(
        (answer.status, answer.code()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable")
        )
    );
    let after = asked.elapsed();
    assert!(after < Duration::from_secs(60), "answered after {after:?}");
}

/// Three requests read an item, and one creates one, whose work goes on in a
/// task of its own when the client leaves, and holds the one turn the
/// instance has for a document, which the creation that follows takes.
///
/// services/operations#Database server gone during requests
#[tokio::test]
async fn requests_whose_server_is_gone_are_answered_and_the_instance_serves_the_next() {
    let kernel = ThroughProxy::new().await;
    let client = &kernel.client;
    let root = client.create_root().await;
    let create = |identifier: &str| {
        client
            .request(Method::POST, "/v1/content")
            .query(&[("root", &root), ("path", &format!("{identifier}.xml"))])
            .header("content-type", "application/xml")
            .body(item(identifier, "Red planet", None))
    };
    let created = kernel.send(create("first")).await.created_id();
    let read = || client.request(Method::GET, &format!("/v1/content/{created}"));

    let holder = lock(&kernel.database, "content_objects").await;
    let asked = Instant::now();
    let (replaced, first, second, third, fourth) = tokio::join!(
        kernel.replace_server(holder, 4),
        kernel.send(read()),
        kernel.send(read()),
        kernel.send(read()),
        kernel.send(create("second")),
    );

    for answer in [first, second, third, fourth] {
        assert_given_up(&answer, asked);
    }
    kernel.serves_again(read).await;
    let after = replaced.elapsed();
    assert!(after < Duration::from_mins(1), "read again after {after:?}");
    assert_eq!(
        kernel.send(create("second")).await.status,
        StatusCode::CREATED
    );
}

/// services/operations#Database server stopped during requests
#[tokio::test]
async fn a_request_whose_connection_the_server_ends_is_answered_and_the_instance_serves_the_next() {
    let kernel = ThroughProxy::new().await;
    let read = || kernel.client.request(Method::GET, "/v1/content");

    let holder = lock(&kernel.database, "content_objects").await;
    let asked = Instant::now();
    let (answer, ()) = tokio::join!(kernel.send(read()), async {
        end_waiting_connections(&kernel.database, 1).await;
        holder.rollback().await.expect("the table is released");
    });

    assert_given_up(&answer, asked);
    assert_eq!(kernel.send(read()).await.status, StatusCode::OK);
}

/// The server goes as the request reads the state again at the end of its
/// wait. A page of any origin reads the answer.
///
/// services/operations#Database server gone as a wait ends
#[tokio::test]
async fn a_waiting_request_whose_server_is_gone_as_it_reads_is_answered() {
    let kernel = ThroughProxy::new().await;
    let (_, delivery) = kernel.client.deliver_planets().await;
    let (attempt, token) = kernel.client.start_attempt(&delivery, CANDIDATE).await;
    let follow = |query: &str| {
        let path = format!("/v1/attempts/{attempt}/state?{query}");
        let request = kernel.client.api.get(&path, &token);
        request.header("origin", ORIGIN)
    };
    let seen = kernel.send(follow("wait=0")).await.json()["version"].clone();

    let waited = Duration::from_secs(3);
    let asked = Instant::now();
    let (answer, ()) = tokio::join!(
        kernel.send(follow(&format!("seen={seen}&wait={}", waited.as_secs()))),
        async {
            tokio::time::sleep(waited / 2).await;
            let holder = lock(&kernel.database, "deliveries").await;
            kernel.replace_server(holder, 1).await;
        }
    );

    assert_given_up(&answer, asked + waited);
    assert_eq!(answer.header("access-control-allow-origin"), "*");
    kernel.serves_again(|| follow("wait=0")).await;
}

/// What each start asks of the table `sealing_key`, with a key for the
/// credentials of CAT engines and without one, and of `installation`.
///
/// services/operations#Database server gone as an instance starts
#[tokio::test]
async fn a_kernel_whose_database_server_goes_as_it_starts_ends_within_a_minute() {
    let asked = [
        ("sealing_key", Some(CREDENTIAL_KEY)),
        ("sealing_key", None),
        ("installation", None),
    ];
    let ended = asked.map(async |(table, key)| {
        let installation = Installation::new().await;
        let (proxy, url) = FreezingProxy::before(installation.database().url()).await;
        let database = installation.pool();
        let holder = lock(&database, table).await;
        let mut serve = installation.command(&["serve"]);
        serve
            .env(configuration::DATABASE_URL, url)
            .env(configuration::LISTEN_ADDRESS, free_address().to_string())
            .envs(key.map(|key| (configuration::CAT_CREDENTIAL_KEY, key)));
        let ended = tokio::task::spawn_blocking(move || output_within(&mut serve, ANSWER_TIMEOUT));
        wait_for_locks(&database, 1).await;
        proxy.freeze();
        let gone = Instant::now();
        let ended = ended.await.expect("the process is waited for");
        let after = gone.elapsed();
        holder.rollback().await.expect("the table is released");
        (
            table,
            ended.map(|ended| (ended.status.code(), ended.stderr)),
            after,
        )
    });
    for (table, ended, after) in join_all(ended).await {
        let (status, said) = ended.unwrap_or_else(|error| panic!("{table}: {error}"));
        let said = String::from_utf8_lossy(&said);
        assert_eq!(status, Some(1), "{table}: {said}");
        assert!(
            said.contains("the database server does not answer"),
            "{table}: {said}"
        );
        assert!(after < Duration::from_secs(60), "{table}: after {after:?}");
    }
}
