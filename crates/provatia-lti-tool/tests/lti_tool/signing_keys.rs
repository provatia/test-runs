//! The signing key the tool generates when it starts without one, and the
//! keys a rotation leaves signing and published, with the database's clock
//! moved back in place of waiting.

use std::time::Duration;

use provatia_lti_tool::signing_keys::{self, NewKey, ParsedKeys};
use provatia_lti_tool_testing::{Installation, ToolDatabase, secret_keys};
use provatia_service_testing::http_client;
use serde_json::Value;
use sqlx::PgPool;

use crate::support::{KERNEL, rotate, rotated_ago};

/// The identifiers of the keys of `tool`'s published key set.
async fn published(tool: &Installation) -> Vec<String> {
    let key_set: Value = http_client()
        .get(tool.configuration.public_urls.key_set.clone())
        .send()
        .await
        .expect("a response")
        .json()
        .await
        .expect("a key set");
    key_set["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|key| key["kid"].as_str().expect("a key identifier").to_owned())
        .collect()
}

/// The identifier of the key that signs `tool`'s messages now.
async fn signing(tool: &Installation) -> String {
    signing_keys::load(
        &tool.database.pool,
        &tool.configuration.secret_keys,
        &ParsedKeys::default(),
    )
    .await
    .expect("a signing key")
    .key_id()
    .to_owned()
}

#[tokio::test]
async fn an_instance_starting_while_another_stores_a_key_waits_and_stores_none() {
    let database = ToolDatabase::create().await;
    // A key stored and uncommitted: what another instance's start leaves
    // at that moment, where no request can hold it.
    let mut storing = database.pool.begin().await.expect("a transaction");
    let other: i64 = sqlx::query_scalar(
        "INSERT INTO signing_keys (private_key) VALUES ('\\x00') RETURNING signing_key_id",
    )
    .fetch_one(&mut *storing)
    .await
    .expect("the other instance's key");

    let pool = database.pool.clone();
    let starting =
        tokio::spawn(
            async move { signing_keys::insert(&pool, &secret_keys(), NewKey::First).await },
        );
    waiting_locks(&database.pool, 1).await;
    storing.commit().await.expect("the other instance's commit");
    let stored_by_start = starting
        .await
        .expect("a start that completes")
        .expect("a signing key");
    assert_eq!(stored_by_start, None);

    let stored: Vec<i64> = sqlx::query_scalar("SELECT signing_key_id FROM signing_keys")
        .fetch_all(&database.pool)
        .await
        .expect("the keys");
    assert_eq!(stored, [other]);
}

#[tokio::test]
async fn the_rotation_command_publishes_the_key_it_names() {
    let tool = Installation::start(KERNEL).await;
    let output = tool.run(env!("CARGO_BIN_EXE_provatia-lti-tool"), &["key", "rotate"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let rotated = stdout
        .trim()
        .strip_prefix("rotated to key ")
        .unwrap_or_else(|| panic!("the new key named on {stdout}"));
    assert_eq!(published(&tool).await[0], rotated);
}

/// Both commands are held at their first statement, so that they store
/// their keys together, and only then name them. The commands run on threads
/// of their own, beside the runtime's, which keeps the lock.
#[tokio::test(flavor = "multi_thread")]
async fn two_rotations_at_once_each_name_the_key_they_stored() {
    let tool = Installation::start(KERNEL).await;
    let mut held = tool.database.pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE signing_keys IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the lock");
    let runtime = tokio::runtime::Handle::current();
    let named = tokio::task::block_in_place(|| {
        std::thread::scope(|scope| {
            let rotations = [(); 2].map(|()| {
                scope
                    .spawn(|| tool.run(env!("CARGO_BIN_EXE_provatia-lti-tool"), &["key", "rotate"]))
            });
            runtime.block_on(async {
                waiting_locks(&tool.database.pool, 2).await;
                held.commit().await.expect("the lock released");
            });
            rotations.map(|rotation| {
                let output = rotation.join().expect("a rotation");
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                assert!(output.status.success(), "{stdout}");
                stdout
                    .trim()
                    .strip_prefix("rotated to key ")
                    .unwrap_or_else(|| panic!("the new key named on {stdout}"))
                    .to_owned()
            })
        })
    });
    assert_ne!(named[0], named[1]);
    let published = published(&tool).await;
    for key in &named {
        assert!(published.contains(key), "{key} in {published:?}");
    }
}

/// Returns once `count` statements on `pool`'s database wait for a lock on
/// the signing keys. PostgreSQL shows a waiting lock in `pg_locks` and
/// notifies no one of it, so the test reads `pg_locks` until they wait.
async fn waiting_locks(pool: &PgPool, count: i64) {
    let waits = async {
        loop {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks
                 WHERE relation = 'signing_keys'::regclass AND NOT granted",
            )
            .fetch_one(pool)
            .await
            .expect("the locks");
            if waiting >= count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), waits)
        .await
        .expect("statements that wait for the lock");
}

#[tokio::test]
async fn a_rotated_key_is_published_at_once_and_signs_from_a_minute_later() {
    let tool = Installation::start(KERNEL).await;
    let first = signing(&tool).await;
    let rotated = rotate(&tool).await;
    assert_eq!(published(&tool).await, [rotated.clone(), first.clone()]);
    assert_eq!(signing(&tool).await, first);
    rotated_ago(&tool, 1).await;
    assert_eq!(signing(&tool).await, rotated);
}

/// lti/messages#Message signed before rotation
#[tokio::test]
async fn the_previous_key_is_published_9_minutes_after_a_rotation() {
    let tool = Installation::start(KERNEL).await;
    let previous = signing(&tool).await;
    rotate(&tool).await;
    rotated_ago(&tool, 9).await;
    assert!(published(&tool).await.contains(&previous));
}

/// lti/messages#Previous key withdrawn
#[tokio::test]
async fn the_previous_key_is_withdrawn_11_minutes_after_a_rotation_and_deleted_by_the_next() {
    let tool = Installation::start(KERNEL).await;
    let rotated = rotate(&tool).await;
    rotated_ago(&tool, 11).await;
    assert_eq!(published(&tool).await, std::slice::from_ref(&rotated));

    let next = rotate(&tool).await;
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM signing_keys")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the keys");
    assert_eq!(stored, 2);
    assert_eq!(published(&tool).await, [next, rotated]);
}
