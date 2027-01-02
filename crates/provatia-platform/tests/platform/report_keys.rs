//! The report key that signs an organisation's reports, chosen among those
//! it holds, those it publishes, one revoked while a report is being issued,
//! and the audit records of a rotation and a revocation.

use provatia_platform::database::organization_transaction;
use provatia_platform::id::EntryId;
use provatia_platform::score_reports::{self, keys};
use provatia_service::sealing::SealingKey;
use provatia_service::sealing::SealingKeys;
use provatia_service_testing::database_now;
use reqwest::Method;
use serde_json::Value;
use time::Duration;
use uuid::Uuid;

use crate::instance::{SendChecked, sealing_key, wait_for_locks};
use crate::support::{KERNEL, audit_trail, published_entries, transaction_of_the_organization};

/// A report issued under the earlier key by an instance whose clock is
/// behind, while an operator revokes that key, is signed again before the
/// key leaves the key set.
///
/// platform/score-reports#Key revoked after a leak
#[tokio::test]
async fn a_key_is_revoked_once_the_reports_being_issued_under_it_are_signed_again() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    let sealing = sealing_key();
    let rotated_at = database_now(pool).await - Duration::seconds(70);
    let (mut transaction, _) = transaction_of_the_organization(&instance).await;
    let mut stored = Vec::new();
    for created_at in [rotated_at - Duration::HOUR, rotated_at] {
        let key = keys::insert(&mut transaction, &sealing, organization, created_at)
            .await
            .expect("a report key");
        stored.push(key.id);
    }
    transaction.commit().await.expect("the keys are stored");
    let [earlier, newer] = stored[..] else {
        panic!("two keys are stored");
    };
    let mut issuing = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let behind = rotated_at + Duration::seconds(50);
    let signing = keys::load_signing(&mut issuing, &sealing, organization, behind)
        .await
        .expect("a key signs");
    assert_eq!(signing.id, earlier);
    let mut revoking = Box::pin(keys::revoke(pool, &sealing, organization, earlier));

    let ended = tokio::select! {
        revoked = &mut revoking => Some(revoked),
        () = wait_for_locks(pool, 1) => None,
    };
    // A report the kernel's results lead to, which this suite runs without.
    sqlx::query(
        "INSERT INTO score_reports (organization_id, report_number, entry_id, attempt_id, held,
                                    statement, report_key_id, issued_at)
         VALUES ($1, '7K3M9QX2T4HW8RNC', $2, 'att_1', '{}', $3, $4, $5)",
    )
    .bind(organization.uuid())
    .bind(entries[0].0.uuid())
    .bind(signing.sign(b"{}"))
    .bind(signing.id)
    .bind(behind)
    .execute(&mut *issuing)
    .await
    .expect("the report");
    issuing.commit().await.expect("the report is issued");
    match ended {
        Some(revoked) => revoked,
        None => revoking.await,
    }
    .expect("the key is revoked");

    let signed_by: Uuid = sqlx::query_scalar("SELECT report_key_id FROM score_reports")
        .fetch_one(pool)
        .await
        .expect("the report");
    assert_eq!(signed_by, newer);
}

/// Two operators each revoke a key at once, while the key that signs is
/// locked.
#[tokio::test]
async fn two_keys_are_revoked_at_once() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    let sealing = sealing_key();
    let now = database_now(pool).await;
    let (mut transaction, _) = transaction_of_the_organization(&instance).await;
    let mut stored = Vec::new();
    for days in [3, 2, 1] {
        let created_at = now - Duration::days(days);
        let key = keys::insert(&mut transaction, &sealing, organization, created_at)
            .await
            .expect("a report key");
        stored.push(key.id);
    }
    transaction.commit().await.expect("the keys are stored");
    let mut holding = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM report_keys WHERE report_key_id = $1 FOR UPDATE")
        .bind(stored[2])
        .execute(&mut *holding)
        .await
        .expect("the key is locked");

    let (first, second, ()) = tokio::join!(
        keys::revoke(pool, &sealing, organization, stored[0]),
        keys::revoke(pool, &sealing, organization, stored[1]),
        async {
            wait_for_locks(pool, 2).await;
            holding.commit().await.expect("the key is free");
        }
    );

    first.expect("the oldest key is revoked");
    second.expect("the next key is revoked");
}

/// A change of the examination's title queues the checks of its entries as a
/// change of each queues its own. The record entered first is the later of
/// the two, so that the database reads the entries in another order than
/// their identifiers'.
#[tokio::test]
async fn two_changes_queue_the_same_reports_at_once() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 3).await;
    let pool = &instance.database.pool;
    let mut ids: Vec<EntryId> = entries.iter().map(|(entry, _)| *entry).collect();
    ids.sort_by_key(|entry| entry.uuid());
    sqlx::query("UPDATE examinations SET score_reports = true")
        .execute(pool)
        .await
        .expect("the examination issues reports");
    let last: Uuid =
        sqlx::query_scalar("DELETE FROM entries WHERE entry_id = $1 RETURNING candidate_record_id")
            .bind(ids[2].uuid())
            .fetch_one(pool)
            .await
            .expect("the record entered last");
    sqlx::query(
        "UPDATE entries SET released_at = now(), released_by = 'assessment_platform',
                candidate_record_id = CASE entry_id WHEN $1 THEN $2 ELSE candidate_record_id END",
    )
    .bind(ids[0].uuid())
    .bind(last)
    .execute(pool)
    .await
    .expect("the entries are released");
    let mut each = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    score_reports::queue(&mut each, &ids[..1])
        .await
        .expect("the first entry is queued");
    let mut all = organization_transaction(pool, organization)
        .await
        .expect("a transaction");

    let (every, last) = tokio::join!(
        score_reports::queue_examination(&mut all, examination),
        async {
            wait_for_locks(pool, 1).await;
            let last = score_reports::queue(&mut each, &ids[1..2]).await;
            each.commit().await.expect("the changes commit");
            last
        }
    );

    last.expect("the second entry is queued");
    every.expect("both entries are queued");
}

/// Of three keys whose last does not open, as one sealed under a key lost
/// since, the newer of the others signs.
#[tokio::test]
async fn the_newest_key_that_opens_signs_when_the_last_does_not() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let now = database_now(&instance.database.pool).await;
    let lost = SealingKeys::from(SealingKey::new([7; 32]));
    let (mut transaction, _) = transaction_of_the_organization(&instance).await;
    let mut stored = Vec::new();
    for (sealing, days) in [(sealing_key(), 3), (sealing_key(), 2), (lost, 1)] {
        let created_at = now - Duration::days(days);
        let key = keys::insert(&mut transaction, &sealing, organization, created_at)
            .await
            .expect("a report key");
        stored.push(key.id);
    }

    let signing = keys::load_signing(&mut transaction, &sealing_key(), organization, now)
        .await
        .expect("a key signs");

    assert_eq!(signing.id, stored[1]);
}

/// platform/score-reports#Key whose reports are erased
#[tokio::test]
async fn an_earlier_key_stays_published_while_no_report_it_signed_is_held() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let now = database_now(&instance.database.pool).await;
    let (mut transaction, _) = transaction_of_the_organization(&instance).await;
    let mut stored = Vec::new();
    for days in [2, 1] {
        let created_at = now - Duration::days(days);
        let key = keys::insert(&mut transaction, &sealing_key(), organization, created_at)
            .await
            .expect("a report key");
        stored.push(key.id.to_string());
    }
    transaction.commit().await.expect("the keys are stored");

    let published: Value = instance
        .request(Method::GET, &format!("/v1/report-keys/{organization}"))
        .send_checked()
        .await
        .json();

    let kids: Vec<&Value> = (published["keys"].as_array().expect("the keys").iter())
        .map(|key| &key["kid"])
        .collect();
    assert_eq!(kids, [stored[1].as_str(), stored[0].as_str()]);
    assert_eq!(published["organization_name"], "Northfield");
}

/// platform/audit#Report key replaced after a leak
#[tokio::test]
async fn a_rotation_and_a_revocation_of_a_report_key_each_leave_an_audit_record() {
    let (instance, organization, _, _) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    let sealing = sealing_key();
    let leaked = keys::rotate(pool, &sealing, organization)
        .await
        .expect("a report key");
    keys::revoke(pool, &sealing, organization, leaked)
        .await
        .expect_err("the key that signs is not revoked");
    keys::rotate(pool, &sealing, organization)
        .await
        .expect("a second report key");
    // Two rotations 2 minutes old, which no test may wait for.
    sqlx::query("UPDATE report_keys SET created_at = created_at - interval '2 minutes'")
        .execute(pool)
        .await
        .expect("the rotations made earlier");

    keys::revoke(pool, &sealing, organization, leaked)
        .await
        .expect("the key is revoked");

    let by_operator = |action: &str| {
        (
            "operator".to_owned(),
            action.to_owned(),
            organization.to_string(),
        )
    };
    let trail = audit_trail(&instance).await;
    assert_eq!(
        trail,
        [
            "organization.create",
            "organization.rotate_report_key",
            "organization.rotate_report_key",
            "organization.revoke_report_key",
        ]
        .map(by_operator)
    );
}
