//! Tests that take all the room there is to read them, so that one waits
//! while another is read: whoever waits for one keeps no connection to the
//! database, and no lock on a delivery, from anybody else.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use futures_util::future::join_all;
use provatia_kernel::configuration;
use provatia_service_testing::LoggedStatement;
use reqwest::StatusCode;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};

use crate::support::documents::{item, item_ref, test};
use crate::support::{CandidateAttempt, SCOPES, Tenant, TenantClient, server_process, waiting_for};

/// What `request` comes to, which waits for no reading: half of the 10 s
/// after which the kernel gives up a wait for a connection or a lock.
async fn promptly<T>(request: impl Future<Output = T>) -> T {
    let answered = tokio::time::timeout(Duration::from_secs(5), request).await;
    answered.expect("the request is answered while a test is read")
}

/// Keeps whoever reads an item from a database in the middle of it, with the
/// room it has, until the transaction returned ends.
async fn hold_readings(database: &PgPool) -> Transaction<'static, Postgres> {
    let mut held = database.begin().await.expect("the transaction opens");
    sqlx::query("LOCK TABLE item_modules IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the modules of items are locked");
    held
}

/// How many times the memory of a test was summed, as it is before its
/// reading waits for room.
fn weighed(statements: &[LoggedStatement]) -> usize {
    let sums = |logged: &&LoggedStatement| logged.message.contains("coalesce(sum(memory), 0)");
    statements.iter().filter(sums).count()
}

/// kernel/content-repository#Crowd at large tests
#[tokio::test]
async fn a_crowd_at_large_tests_leaves_a_connection_to_everybody_else() {
    let other = CandidateAttempt::start_logging_statements().await;
    let tenant = &other.tenant;
    let mut deliveries = Vec::new();
    for revision in ["data-revised=\"1\" title=", "data-revised=\"2\" title="] {
        let files = provatia_service_testing::content::edited("test.xml", "title=", revision);
        deliveries.push(tenant.client.deliver(&files).await.1);
    }
    // One connection for the test that is read, and one for everybody else.
    let server = tenant
        .installation()
        .serve_with(&[(configuration::DATABASE_POOL_SIZE, "2")])
        .await;
    let client = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    let other = other.through(&client);
    // The log then holds every statement up to here.
    tenant.statements_of(other.view()).await;
    // Neither of the two is read while the other is.
    let database = tenant.database();
    sqlx::query("UPDATE content_versions SET memory = 128 * 1024 * 1024")
        .execute(&database)
        .await
        .expect("each version counts as the most that a test may take");

    let before = weighed(&tenant.statements_once(|_| true).await);
    let held = hold_readings(&database).await;
    let starts = (0..8).map(|place| {
        let (client, delivery) = (&client, &deliveries[place % 2]);
        async move {
            let body = json!({ "candidate": format!("candidate-{place}") });
            client.post_attempt_with(delivery, &body, None).await
        }
    });
    let saving = async {
        let both = |statements: &[LoggedStatement]| weighed(statements) >= before + 2;
        tenant.statements_once(both).await;
        let saved = promptly(other.save("I1", "save-1", 0, "ChoiceB")).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        held.rollback().await.expect("the lock is released");
    };
    let (started, ()) = tokio::join!(join_all(starts), saving);
    for start in started {
        assert_eq!(start.status, StatusCode::CREATED, "{}", start.text());
    }
}

/// Delivers a test named `name` of an item that takes 96 MiB of memory, so that
/// an instance keeps one such test at a time.
async fn deliver_large_test(client: &TenantClient, name: &str) -> String {
    let body = format!("<qti-item-body><div>{}</div>", "<p/>".repeat(80_000));
    let large = item(name, "Mars", None).replace("<qti-item-body>", &body);
    let whole = test(&format!("test-{name}"), &item_ref("I1", "mars.xml"));
    let root = client.create_root().await;
    let created = client
        .create_each(&root, [("mars.xml", large), ("test.xml", whole)])
        .await;
    client.deliver_test(&created[1]).await
}

/// kernel/content-repository#Test that there is no room to keep
#[tokio::test]
async fn a_start_reads_a_test_once_that_the_instance_has_no_room_to_keep() {
    let tenant = Tenant::logging_statements(&SCOPES).await;
    let kept = deliver_large_test(&tenant.client, "kept").await;
    let other = deliver_large_test(&tenant.client, "other").await;
    // An instance that has read neither.
    let server = tenant.serve_again().await;
    let client = TenantClient::new(server.url(), tenant.client.credential().to_owned()).await;
    client.start_attempt(&kept, "candidate-1").await;
    for candidate in ["candidate-1", "candidate-2"] {
        let start = Box::pin(client.start_attempt(&other, candidate));
        let (_, statements) = tenant.statements_of(start).await;
        assert_eq!(weighed(&statements), 1, "the readings for {candidate}");
    }
}

/// Starts an attempt of `delivery` while `reading`, another request about the
/// delivery, reads a version that it needs, and returns what that request
/// comes to.
pub(crate) async fn start_beside<T>(
    tenant: &Tenant,
    delivery: &str,
    reading: impl Future<Output = T>,
) -> T {
    let database = tenant.database();
    let mut held = hold_readings(&database).await;
    let holder = server_process(&mut held).await;
    let starting = async {
        waiting_for(&database, holder, &AtomicBool::new(false))
            .await
            .expect("the request reads a version");
        promptly(tenant.client.start_attempt(delivery, "candidate-beside")).await;
        held.rollback().await.expect("the lock is released");
    };
    tokio::join!(reading, starting).0
}
