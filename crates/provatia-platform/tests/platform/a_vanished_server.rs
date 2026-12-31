//! Requests whose database server is gone, without closing its connections,
//! as when its host or its network fails, or closing them, as when it stops.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::RawQuery;
use axum::routing::get;
use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_service_testing::{FreezingProxy, LocalServer, end_waiting_connections, http_client};
use reqwest::StatusCode;
use reqwest::header::COOKIE;
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::instance::results::{final_results, kernel_with_results};
use crate::instance::{Answer, Instance, SendChecked, Served, wait_for_locks};
use crate::support::{KERNEL, published_entries, rank_by_scores};

/// The connections an instance holds to its database, each taken by one of
/// the requests that wait as the server goes.
const CONNECTIONS: usize = 10;

/// An instance that reaches its database through a proxy, and an
/// administrator's staff session in it.
struct ThroughProxy {
    served: Served,
    proxy: FreezingProxy,
    session: String,
    /// The instance that shares the database, and reaches its server. The
    /// others are dropped before it, with their connections to the database.
    beside: Instance,
}

impl ThroughProxy {
    async fn new() -> Self {
        let beside = Instance::start(KERNEL).await;
        let organization = beside.database.store_organization("Northfield").await;
        let session = beside
            .staff_session(organization, "rina@example.org", &[Role::Administrator])
            .await;
        let (proxy, url) = FreezingProxy::before(beside.database.url()).await;
        let served = Served::start(
            &beside.database,
            env!("CARGO_BIN_EXE_provatia-platform"),
            KERNEL,
            &[(configuration::DATABASE_URL, &url)],
        )
        .await;
        Self {
            served,
            proxy,
            session,
            beside,
        }
    }

    /// The answer to a read of the groups.
    fn read(&self) -> impl Future<Output = Answer> + use<> {
        http_client()
            .get(self.served.url().join("/v1/groups").expect("a path"))
            .header(
                COOKIE,
                format!("__Host-provatia-staff-session={}", self.session),
            )
            .timeout(Duration::from_secs(90))
            .send_checked()
    }

    /// The answers to as many reads at once as the instance has connections,
    /// each of which holds one until `meanwhile` has run.
    async fn read_on_every_connection(&self, meanwhile: impl AsyncFnOnce()) -> Vec<Answer> {
        let pool = &self.beside.database.pool;
        let mut holder = pool.begin().await.expect("the transaction opens");
        sqlx::query("LOCK TABLE candidate_groups")
            .execute(&mut *holder)
            .await
            .expect("the groups are locked");
        let mut reads = JoinSet::new();
        for _ in 0..CONNECTIONS {
            reads.spawn(self.read());
        }
        wait_for_locks(pool, i64::try_from(CONNECTIONS).expect("a count")).await;
        meanwhile().await;
        holder.rollback().await.expect("the groups are released");
        reads.join_all().await
    }
}

/// services/operations#Database server gone during requests
#[tokio::test]
async fn requests_whose_server_is_gone_are_answered_and_leave_the_instance_its_connections() {
    let instance = ThroughProxy::new().await;
    let gone = Instant::now();

    let answers = instance
        .read_on_every_connection(async || {
            instance.proxy.freeze();
            instance.proxy.thaw();
        })
        .await;

    for answer in answers {
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(answer.json::<Value>()["code"], "temporarily_unavailable");
    }
    let after = gone.elapsed();
    assert!(after < Duration::from_secs(60), "answered after {after:?}");
    let deadline = Instant::now() + Duration::from_secs(30);
    while instance.read().await.status() != StatusCode::OK {
        assert!(Instant::now() < deadline, "the instance reads again");
    }
}

/// The kernel holds the results of the first hundred entries back until those
/// of the last are locked, whose part is read once the answer has begun.
///
/// services/operations#Database server gone during requests
#[tokio::test]
async fn an_export_whose_server_goes_as_it_is_sent_is_cut_off_within_a_minute() {
    let (asked, answered) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let (asking, answer) = (Arc::clone(&asked), Arc::clone(&answered));
    let results = async move |query: RawQuery| {
        asking.add_permits(1);
        drop(answer.acquire().await);
        final_results(query, |_| 1.0)
    };
    let kernel = LocalServer::start(std::future::ready(kernel_with_results(get(results)))).await;
    let (beside, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 101).await;
    let pool = &beside.database.pool;
    rank_by_scores(pool, &entries, &[1.0; 101]).await;
    let session = beside
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;
    let (proxy, url) = FreezingProxy::before(beside.database.url()).await;
    let served = Served::start(
        &beside.database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        kernel.url().as_str(),
        &[(configuration::DATABASE_URL, &url)],
    )
    .await;
    let path = format!("/v1/examinations/{examination}/results/export");
    let export = http_client()
        .get(served.url().join(&path).expect("a path"))
        .header(COOKIE, format!("__Host-provatia-staff-session={session}"))
        .timeout(Duration::from_secs(90))
        .send();
    let export = tokio::spawn(async move {
        let answer = export.await.expect("the export begins");
        assert_eq!(answer.status(), StatusCode::OK);
        answer.bytes().await
    });
    let wait = tokio::time::timeout(Duration::from_secs(10), asked.acquire());
    drop(wait.await.expect("the kernel is asked"));
    let mut holder = pool.begin().await.expect("the transaction opens");
    sqlx::query("LOCK TABLE entry_attempts")
        .execute(&mut *holder)
        .await
        .expect("the attempts are locked");
    answered.add_permits(1);
    wait_for_locks(pool, 1).await;
    let gone = Instant::now();
    proxy.freeze();
    proxy.thaw();
    holder.rollback().await.expect("the attempts are released");

    let sent = export.await.expect("the request ends");

    assert!(sent.is_err_and(|error| !error.is_timeout()));
    let after = gone.elapsed();
    assert!(after < Duration::from_secs(60), "cut off after {after:?}");
}

/// services/operations#Database server stopped during requests
#[tokio::test]
async fn requests_whose_connections_the_server_ends_are_answered_and_the_next_is_served() {
    let instance = ThroughProxy::new().await;

    let answers = instance
        .read_on_every_connection(async || {
            let count = i64::try_from(CONNECTIONS).expect("a count");
            end_waiting_connections(&instance.beside.database.pool, count).await;
        })
        .await;

    for answer in answers {
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(answer.json::<Value>()["code"], "temporarily_unavailable");
    }
    assert_eq!(instance.read().await.status(), StatusCode::OK);
}

/// services/operations#Database server gone between requests
#[tokio::test]
async fn the_first_request_after_the_server_was_replaced_is_served_though_every_connection_is_lost()
{
    let instance = ThroughProxy::new().await;
    for answer in instance.read_on_every_connection(async || {}).await {
        assert_eq!(answer.status(), StatusCode::OK);
    }
    // Each connection is back in the pool within a moment.
    tokio::time::sleep(Duration::from_secs(1)).await;
    instance.proxy.freeze();
    instance.proxy.thaw();

    assert_eq!(instance.read().await.status(), StatusCode::OK);
}
