//! The deletion of an organisation's expired records.

use provatia_platform::access::Role;
use provatia_platform::admission::entry_tokens::{self, Standing};
use provatia_platform::api::idempotency;
use provatia_platform::database::organization_transaction;
use provatia_platform::expiry;
use provatia_service_testing::database_now;
use sqlx::AssertSqlSafe;

use crate::instance::PlatformDatabase;
use crate::support::{KERNEL, as_owner, count, published_entries};

/// The table of each kind of record that expires, with the column its expiry
/// is told by, and what that column is less than now once a record of it has
/// expired.
const EXPIRING: [(&str, &str, &str); 5] = [
    ("entry_tokens", "expires_at", "2 hours"),
    ("staff_sessions", "started_at", "13 hours"),
    ("sign_in_links", "expires_at", "2 hours"),
    ("sign_in_counts", "expires_at", "2 hours"),
    ("idempotency_keys", "created_at", "25 hours"),
];

/// platform/operations#Expired records deleted
#[tokio::test]
async fn expired_records_are_deleted_and_live_ones_kept() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    for (signed_in, invited) in [
        ("rina@example.org", "dewi@example.org"),
        ("budi@example.org", "wayan@example.org"),
    ] {
        instance
            .staff_session(organization, signed_in, &[Role::Administrator])
            .await;
        instance
            .invite(organization, invited, &[Role::Marker])
            .await;
    }
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    for key in ["key-1", "key-2"] {
        entry_tokens::insert(
            &mut transaction,
            organization,
            entries[0].0,
            Standing::Reading,
        )
        .await
        .expect("an entry token");
        idempotency::insert(&mut transaction, organization, key, b"request")
            .await
            .expect("an idempotency key");
        idempotency::update_resource(&mut transaction, key, "resource")
            .await
            .expect("the request ends");
    }
    transaction.commit().await.expect("the records are stored");
    // One of the two of each kind expires, which takes longer than a test may
    // wait.
    for (table, column, past) in EXPIRING {
        let expire = format!(
            "UPDATE {table} SET {column} = now() - $1::interval
             WHERE ctid = (SELECT min(ctid) FROM {table})"
        );
        as_owner(pool, organization, AssertSqlSafe(expire), past).await;
    }

    expiry::delete_expired(pool, organization)
        .await
        .expect("the expired records are deleted");

    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    for (table, column, _) in EXPIRING {
        let left: Vec<bool> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT {column} > now() - interval '1 hour' FROM {table}"
        )))
        .fetch_all(&mut *transaction)
        .await
        .expect("the records left");
        assert_eq!(left, [true], "{table}");
    }
}

/// platform/operations#Old events deleted
///
/// The deletion takes more than one transaction, and the next is due when
/// the first event left expires.
#[tokio::test]
async fn events_are_deleted_after_90_days_and_the_later_ones_and_the_audit_trail_kept() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    for (count, age) in [(1100, "90 days 1 minute"), (2, "89 days")] {
        // An event is deleted after 90 days, longer than a test may wait.
        sqlx::query(
            "INSERT INTO events (organization_id, type, occurred_at, actor, resource, state)
             SELECT $1, 'candidate.created', now() - $3::interval, 'operator', 'cnd_1', '{}'
             FROM generate_series(1, $2)",
        )
        .bind(organization.uuid())
        .bind(count)
        .bind(age)
        .execute(pool)
        .await
        .expect("the events");
    }
    // Only time makes an audit record 10 years old, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE audit_records SET recorded_at = now() - interval '10 years' WHERE action <> $1",
        "none",
    )
    .await;
    let audited = "SELECT count(*) FROM audit_records";
    let before = count(pool, organization, audited).await;

    expiry::delete_expired(pool, organization)
        .await
        .expect("the expired records are deleted");

    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM events").await,
        2
    );
    assert_eq!(count(pool, organization, audited).await, before);
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let due = expiry::load_due(&mut transaction)
        .await
        .expect("the first expiry");
    let days = (due - database_now(pool).await).as_seconds_f64() / 86_400.0;
    assert!((0.9..=1.0).contains(&days), "{days}");
}
