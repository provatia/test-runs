//! The queue of work no request triggers: what queues it, what is left of
//! it, and how it is claimed; and one kind of it, the deletion of expired
//! records.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, CandidateId, QtiValue, ResourceId};
use provatia_platform::access::Role;
use provatia_platform::admission::entry_tokens::{self, Standing};
use provatia_platform::api::idempotency;
use provatia_platform::candidates::{erasures, photos};
use provatia_platform::configuration;
use provatia_platform::content::{self, previews};
use provatia_platform::database::{Database, directory_transaction, organization_transaction};
use provatia_platform::examinations::kernel_requests::{self, Asked};
use provatia_platform::examinations::{closing, entries, publication};
use provatia_platform::expiry;
use provatia_platform::id::{
    CandidateRecordId, EntryId, ExaminationId, ItemId, OrganizationId, TestId,
};
use provatia_platform::invigilation::interventions::{self, Act};
use provatia_platform::marking::corrections::{self, NewCorrection};
use provatia_platform::marking::marks::{self, NewMark};
use provatia_platform::marking::{self, NewResponse};
use provatia_platform::queue::{self, Kind};
use provatia_platform::records::{Actor, AuditRecord, StaffActor, unconfirmed};
use provatia_platform::results::ranks;
use provatia_platform::results::rescorings::{self, Replacement};
use provatia_platform::staff::{self, NewStaffMember, device_cookies, links};
use provatia_platform::worker::process_due;
use provatia_service::Background;
use provatia_service::transactions::Transaction;
use provatia_service_testing::{FreezingProxy, StandIn, database_now};
use reqwest::StatusCode;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::instance::exports::{collector, latest_once};
use crate::instance::{Instance, PlatformDatabase, Served, kernel_at, sealing_key, wait_for_locks};
use crate::support::{KERNEL, published_entries};

/// Runs `statement`, with `value` bound as `$1`, on `pool` as the table
/// owner for `organization`, as a test moves a row's times, which no grant
/// of the application lets it.
async fn as_owner(
    pool: &PgPool,
    organization: OrganizationId,
    statement: &'static str,
    value: &str,
) {
    let mut transaction = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT set_config('provatia_platform.organization', $1, true)")
        .bind(organization.uuid().to_string())
        .execute(&mut *transaction)
        .await
        .expect("the organisation is set");
    sqlx::query(statement)
        .bind(value)
        .execute(&mut *transaction)
        .await
        .expect("the statement runs");
    transaction.commit().await.expect("the transaction commits");
}

/// The count of `organization`'s rows `statement` returns.
async fn count(pool: &PgPool, organization: OrganizationId, statement: &'static str) -> i64 {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query_scalar(statement)
        .fetch_one(&mut *transaction)
        .await
        .expect("the rows are counted")
}

/// Issues two entry tokens of `entry`, of `organization` on `instance`,
/// and moves the first's expiry to 2 hours ago.
async fn expired_and_live_tokens(
    instance: &Instance,
    organization: OrganizationId,
    entry: EntryId,
) {
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let mut issued = Vec::new();
    for _ in 0..2 {
        issued.push(
            entry_tokens::insert(&mut transaction, organization, entry, Standing::Reading)
                .await
                .expect("an entry token"),
        );
    }
    let expired = &issued[0];
    transaction.commit().await.expect("the tokens are stored");
    // An entry token expires after 12 hours, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE entry_tokens SET expires_at = now() - interval '2 hours'
         WHERE secret_digest = sha256(convert_to($1, 'UTF8'))",
        expired,
    )
    .await;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    assert!(
        entry_tokens::load(&mut transaction, expired)
            .await
            .expect("the token is read")
            .is_none(),
        "the first token has expired"
    );
}

/// platform/operations#Expired records deleted
#[tokio::test]
async fn expired_records_are_deleted_and_live_ones_kept() {
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let (entry, _) = entries[0].clone();
    let pool = &instance.database.pool;
    expired_and_live_tokens(&instance, organization, entry).await;
    instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    instance
        .staff_session(organization, "budi@example.org", &[Role::Invigilator])
        .await;
    // A staff session ends after 12 hours, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE staff_sessions SET started_at = now() - interval '13 hours'
         WHERE staff_member_id = (SELECT staff_member_id FROM staff_members
                                  WHERE email_address = $1)",
        "budi@example.org",
    )
    .await;
    instance
        .invite(organization, "dewi@example.org", &[Role::Marker])
        .await;
    instance
        .invite(organization, "wayan@example.org", &[Role::Marker])
        .await;
    // An invitation expires after 72 hours, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE sign_in_links SET expires_at = now() - interval '2 hours'
         WHERE staff_member_id = (SELECT staff_member_id FROM staff_members
                                  WHERE email_address = $1)",
        "wayan@example.org",
    )
    .await;

    expiry::delete_expired(pool, organization)
        .await
        .expect("the expired records are deleted");

    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM entry_tokens").await,
        1
    );
    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM staff_sessions").await,
        1
    );
    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM sign_in_links").await,
        1
    );
}

#[tokio::test]
async fn an_expired_reset_link_is_deleted_and_a_live_one_kept() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    for email_address in ["dewi@example.org", "wayan@example.org"] {
        let invited = staff::invite(
            &mut transaction,
            organization,
            &NewStaffMember {
                email_address: &email_address.parse().expect("an email address"),
                display_name: &"Dewi Lestari".parse().expect("a display name"),
                roles: &[Role::Marker],
            },
        )
        .await
        .expect("the staff member is created");
        links::issue_reset(&mut transaction, organization, invited.0.id)
            .await
            .expect("the reset is issued")
            .expect("the staff member exists");
    }
    transaction.commit().await.expect("the resets are stored");
    // A reset link expires after 24 hours, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE sign_in_links SET expires_at = now() - interval '1 minute'
         WHERE staff_member_id = (SELECT staff_member_id FROM staff_members
                                  WHERE email_address = $1)",
        "wayan@example.org",
    )
    .await;

    expiry::delete_expired(pool, organization)
        .await
        .expect("the expired records are deleted");

    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM sign_in_links").await,
        1
    );
}

#[tokio::test]
async fn an_expired_device_cookie_is_deleted_and_a_live_one_kept() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let (member, _) = staff::invite(
        &mut transaction,
        organization,
        &NewStaffMember {
            email_address: &"dewi@example.org".parse().expect("an email address"),
            display_name: &"Dewi Lestari".parse().expect("a display name"),
            roles: &[Role::Marker],
        },
    )
    .await
    .expect("the staff member is created");
    let expired = device_cookies::insert(&mut transaction, organization, member.id)
        .await
        .expect("a device cookie");
    device_cookies::insert(&mut transaction, organization, member.id)
        .await
        .expect("a device cookie");
    transaction
        .commit()
        .await
        .expect("the device cookies are stored");
    // A device cookie expires after 90 days, longer than a test may wait.
    as_owner(
        pool,
        organization,
        "UPDATE sign_in_counts SET expires_at = now() - interval '1 minute'
         WHERE device_cookie_digest = sha256(convert_to($1, 'UTF8'))",
        &expired,
    )
    .await;

    expiry::delete_expired(pool, organization)
        .await
        .expect("the expired records are deleted");

    assert_eq!(
        count(pool, organization, "SELECT count(*) FROM sign_in_counts").await,
        1
    );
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
    let days = seconds_from_stored(pool, due).await / 86_400.0;
    assert!((0.9..=1.0).contains(&days), "{days}");
}

/// Each kind of work queued for `organization`, with when it is due.
async fn queued(pool: &PgPool, organization: OrganizationId) -> Vec<(String, OffsetDateTime)> {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query_as("SELECT kind, due_at FROM queued_work ORDER BY kind")
        .fetch_all(&mut *transaction)
        .await
        .expect("the queued work")
}

/// Queues the work `kind` of `organization`, due now.
async fn queue_now(pool: &PgPool, organization: OrganizationId, kind: Kind) {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    queue::insert(&mut transaction, kind, OffsetDateTime::now_utc())
        .await
        .expect("the work is queued");
    transaction.commit().await.expect("the work is stored");
}

/// The worker of an instance on `database`, which looks for due work as
/// soon as it starts, and then every 15 seconds.
async fn worker(database: &PlatformDatabase) -> Background {
    let outbox = Database::open(database.pool.clone()).await;
    Background::start(process_due(outbox.expect("an outbox"), kernel_at(KERNEL)))
}

/// Returns the work queued for `organization` once `ready` holds for it,
/// which it must within 10 seconds.
async fn queued_once(
    pool: &PgPool,
    organization: OrganizationId,
    ready: impl Fn(&[(String, OffsetDateTime)]) -> bool,
) -> Vec<(String, OffsetDateTime)> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let queued = queued(pool, organization).await;
            if ready(&queued) {
                return queued;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the work is queued as awaited")
}

/// The seconds from now until `due_at`, which the platform counted from its
/// own clock.
fn seconds_until(due_at: OffsetDateTime) -> f64 {
    (due_at - OffsetDateTime::now_utc()).as_seconds_f64()
}

/// The seconds from now until `due_at`, which the platform counted from a
/// time that the database of `pool` stored.
async fn seconds_from_stored(pool: &PgPool, due_at: OffsetDateTime) -> f64 {
    (due_at - database_now(pool).await).as_seconds_f64()
}

/// Stores, as a request of `asker` does before it asks the kernel, each
/// thing the kernel is asked for of an examination and an entry of it, and
/// of content.
async fn ask_the_kernel(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry): (ExaminationId, EntryId),
    asker: StaffActor,
) {
    let actor = Actor::from_staff(asker);
    previews::insert(transaction, organization, None)
        .await
        .expect("a preview");
    content::deletion::insert_deletion(
        transaction,
        organization,
        &ResourceId::from("itm_01m92px12tetsrnqd61a3davm3".to_owned()),
        asker,
    )
    .await
    .expect("a deletion of content");
    for asked in [Asked::End, Asked::Deletion] {
        kernel_requests::insert(transaction, organization, examination, asked, actor)
            .await
            .expect("a request of the kernel");
    }
    publication::insert(
        transaction,
        organization,
        examination,
        TestId::from(Uuid::from_u128(2)),
    )
    .await
    .expect("a publication");
    let attempt = AttemptId::from("att_1".to_owned());
    interventions::insert(
        transaction,
        organization,
        (entry, &attempt),
        &Act::Suspend,
        actor,
        "suspension",
    )
    .await
    .expect("an intervention");
    rescorings::insert(
        transaction,
        organization,
        examination,
        Replacement::Item {
            item: ItemId::from(Uuid::from_u128(3)),
            version: 2,
        },
        actor,
        "rescoring",
    )
    .await
    .expect("a rescoring");
    let import = AuditRecord::new("content.import_unconfirmed", &organization);
    unconfirmed::insert(transaction, organization, asker, "import", &import)
        .await
        .expect("a record of an import");
}

/// Stores a response of `entry` to mark, with a pending mark and a pending
/// correction of `marker`.
async fn mark_and_correct(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry): (ExaminationId, EntryId),
    marker: StaffActor,
) {
    let attempt = AttemptId::from("att_1".to_owned());
    let outcomes = ["SCORE".to_owned()];
    let response = marking::insert(
        transaction,
        organization,
        &[NewResponse {
            examination,
            entry,
            attempt: &attempt,
            key: "ESSAY",
            title: "Red planet, essay",
            number: Some(3),
            outcomes: &outcomes,
        }],
    )
    .await
    .expect("a response to mark")[0]
        .expect("the response is created");
    let value = QtiValue(json!({ "base": { "float": 4.0 } }));
    marks::insert(
        transaction,
        organization,
        &NewMark {
            response,
            marker,
            values: &[("SCORE".to_owned(), value.clone())].into(),
            comment: None,
            comment_shown: false,
            pending: true,
        },
    )
    .await
    .expect("a pending mark");
    corrections::insert_pending(
        transaction,
        organization,
        &NewCorrection {
            response,
            corrector: marker,
            outcome: "SCORE",
            value: &value,
            reason: "The key was wrong",
        },
    )
    .await
    .expect("a pending correction");
}

/// Turns photos on for a year in `organization`, which `transaction` acts
/// for, and stores one of `record`.
async fn hold_a_photo(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    record: CandidateRecordId,
) {
    photos::update_retention(transaction, Some(365))
        .await
        .expect("photos turned on");
    photos::upsert(
        transaction,
        &sealing_key(),
        organization,
        record,
        b"photo",
        365,
    )
    .await
    .expect("a photo");
}

/// Gives `entry`, whose attempt is completed, a score from elsewhere.
async fn give_a_score(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    entry: EntryId,
) {
    sqlx::query(
        "INSERT INTO entry_attempts
           (organization_id, attempt_id, entry_id, started_at, completed_at)
         VALUES ($1, 'att_1', $2, now(), now())",
    )
    .bind(organization.uuid())
    .bind(entry.uuid())
    .execute(&mut *transaction)
    .await
    .expect("a completed attempt");
    let score = json!({
        "SKD": { "value": { "base": { "float": 398.0 } }, "given_by": "stf_01m9tjr2q8e4yv5s0w7n3xkc6b" },
    });
    let score = serde_json::from_value(score).expect("a score from elsewhere");
    entries::update_given_scores(transaction, &[(entry, score)], OffsetDateTime::now_utc())
        .await
        .expect("the entry holds the score");
}

/// Every record of work, stored in the transaction that creates it, queues
/// its kind, due when it is.
#[tokio::test]
async fn work_is_queued_by_the_transaction_that_creates_it() {
    const MINUTE: f64 = 60.0;
    const HOUR: f64 = 60.0 * MINUTE;
    const DAY: f64 = 24.0 * HOUR;
    let (instance, organization, _, entries) = published_entries(KERNEL, 1).await;
    let (entry, _) = entries[0].clone();
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let held = entries::load(&mut transaction, entry)
        .await
        .expect("the entry is read")
        .expect("the entry");
    let examination = held.examination;
    let (member, _) = staff::invite(
        &mut transaction,
        organization,
        &NewStaffMember {
            email_address: &"dewi@example.org".parse().expect("an email address"),
            display_name: &"Dewi Lestari".parse().expect("a display name"),
            roles: &[Role::Administrator],
        },
    )
    .await
    .expect("the staff member is created");
    let marker = StaffActor::StaffMember(member.id);
    entry_tokens::insert(&mut transaction, organization, entry, Standing::Reading)
        .await
        .expect("an entry token");
    ask_the_kernel(&mut transaction, organization, (examination, entry), marker).await;
    mark_and_correct(&mut transaction, organization, (examination, entry), marker).await;
    hold_a_photo(&mut transaction, organization, held.candidate_record).await;
    erasures::insert(
        &mut transaction,
        organization,
        held.candidate_record,
        CandidateId::from("candidate-7f3a".to_owned()),
    )
    .await
    .expect("an erasure");
    // The examination closed, with a cohort score to compute, the results
    // its candidates did not choose to release, and a rank.
    sqlx::query(
        r#"UPDATE examinations SET cohort_scores = '[{"method": "standardised",
             "source": "SCORE", "mean": 500, "standard_deviation": 100, "target": "PU_STD"}]',
             candidates_read = 'score', results_released = 'at_completion',
             candidates_may_cancel = true, score_reports = true,
             rank = '{"outcomes": ["SCORE"], "shown_to_candidates": false}'
           WHERE examination_id = $1"#,
    )
    .bind(examination.uuid())
    .execute(&mut *transaction)
    .await
    .expect("the examination is changed");
    closing::record(&mut transaction, examination)
        .await
        .expect("the examination is closed");
    // A change since the ranks were computed at the close.
    ranks::make_due(&mut transaction, &[examination])
        .await
        .expect("the ranks are due");
    // A released entry of an examination with score reports.
    entries::update_released(&mut transaction, &[entry], None)
        .await
        .expect("the entry is released");
    give_a_score(&mut transaction, organization, entry).await;
    transaction.commit().await.expect("the work is stored");

    let due: Vec<(String, f64)> = queued(pool, organization)
        .await
        .into_iter()
        .map(|(kind, due_at)| (kind, seconds_until(due_at)))
        .collect();
    let expected = [
        // The erased candidate's attempt may have been the last one open.
        ("closes", 0.0),
        ("cohort_scores", 0.0),
        ("content_deletions", 2.0 * MINUTE),
        ("corrections", 2.0 * MINUTE),
        ("deletions", 2.0 * MINUTE),
        ("ends", 2.0 * MINUTE),
        ("erasures", MINUTE),
        ("expired_records", 12.0 * HOUR),
        ("given_scores", 0.0),
        ("interventions", 2.0 * MINUTE),
        ("marks", 2.0 * MINUTE),
        ("photos", 365.0 * DAY),
        ("previews", 23.0 * HOUR),
        ("publications", 25.0 * HOUR),
        ("ranks", 15.0),
        ("releases", 0.0),
        ("reports", 0.0),
        ("rescorings", 2.0 * MINUTE),
        ("unconfirmed_records", 2.0 * MINUTE),
    ];
    assert_eq!(due.len(), Kind::ALL.len(), "{due:?}");
    for ((kind, seconds), (named, after)) in due.iter().zip(expected) {
        assert_eq!(kind, named);
        assert!(
            (after - 30.0..=after).contains(seconds),
            "{kind} in {seconds} s"
        );
    }
}

/// A publication queues the end of its examination's admission, and an
/// earlier `closes_at` brings it forward.
#[tokio::test]
async fn the_end_of_admission_is_queued_with_the_window() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    let closes = async || {
        let queued = queued(pool, organization).await;
        let closes = queued.iter().find(|(kind, _)| kind == "closes");
        seconds_until(closes.expect("the end of admission is queued").1)
    };
    let published = closes().await;
    assert!((3_580.0..=3_610.0).contains(&published), "in {published} s");

    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let closes_at = (OffsetDateTime::now_utc() + time::Duration::minutes(30))
        .format(&Rfc3339)
        .expect("a time");
    let changed = instance
        .patch(
            &format!("/v1/examinations/{examination}"),
            &session,
            &json!({ "closes_at": closes_at }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let moved = closes().await;
    assert!((1_780.0..=1_810.0).contains(&moved), "in {moved} s");
}

/// An erasure asked of the kernel long after it was accepted would be asked
/// again after as long; one whose completion may be lost is asked at once.
#[tokio::test]
async fn an_erasure_whose_completion_may_be_lost_is_asked_again_at_once() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    // An erasure asked of a kernel, which this suite runs without, 100 days ago.
    as_owner(
        pool,
        organization,
        "INSERT INTO erasures (organization_id, erasure_id, candidate_record_id, candidate,
                               accepted_at, asked_at, kernel_erasure_id, settled)
         SELECT organization_id, organization_id, organization_id, $1,
                now() - interval '100 days', now() - interval '1 day', 'ers_1', true
         FROM organizations",
        "candidate-7f3a",
    )
    .await;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    let now = OffsetDateTime::now_utc();
    let due = erasures::list(&mut transaction, now).await;
    assert_eq!(due.expect("the erasures due").len(), 0);

    erasures::queue_again(&mut transaction)
        .await
        .expect("the erasures are queued");

    let due = erasures::list(&mut transaction, now).await;
    assert_eq!(due.expect("the erasures due").len(), 1);
    transaction.commit().await.expect("the work is stored");
    let queued = queued(pool, organization).await;
    let erasures = queued.iter().find(|(kind, _)| kind == "erasures");
    assert!(seconds_until(erasures.expect("the work is queued").1) <= 0.0);
}

/// An organisation without work has no row in the queue, whatever work it
/// had, but the one for the events it records from now on.
#[tokio::test]
async fn a_row_goes_once_none_of_its_work_is_left() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    queue_now(&database.pool, organization, Kind::Previews).await;

    let _worker = worker(&database).await;

    let left = queued_once(&database.pool, organization, |queued| queued.len() == 1).await;
    assert_eq!(left[0].0, "expired_records");
    let days = seconds_until(left[0].1) / 86_400.0;
    assert!((89.9..=90.0).contains(&days), "in {days} days");
}

/// A transaction that finds its work queued adds no row, and the worker that
/// has processed the row waits for it before it looks for work that is left.
#[tokio::test]
async fn work_created_while_its_row_is_processed_stays_queued() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::ExpiredRecords).await;
    let mut creating = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    idempotency::insert(&mut creating, organization, "key-1", b"request")
        .await
        .expect("an idempotency key");
    idempotency::update_resource(&mut creating, "key-1", "resource")
        .await
        .expect("the request ends");

    let _worker = worker(&database).await;
    wait_for_locks(pool, 1).await;
    creating.commit().await.expect("the key is stored");

    let queued = queued_once(pool, organization, |queued| {
        queued
            .iter()
            .any(|(_, due_at)| seconds_until(*due_at) > 60.0)
    })
    .await;
    let seconds = seconds_from_stored(pool, queued[0].1).await;
    assert!((86_340.0..=86_400.0).contains(&seconds), "in {seconds} s");
}

/// The work looks for what has ended as it begins, and as it is done for what
/// ends next.
///
/// platform/admission#End of a room's hours beside another close
#[tokio::test]
async fn an_end_of_admission_while_its_row_is_processed_stays_queued() {
    let (instance, organization, ..) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    queue_now(pool, organization, Kind::Closes).await;
    let mut closing = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    queue::insert(&mut closing, Kind::Closes, OffsetDateTime::now_utc())
        .await
        .expect("the row is held");

    let _worker = worker(&instance.database).await;
    wait_for_locks(pool, 1).await;
    // An end is due 10 seconds after it, and this one since a moment ago.
    let ended_at = OffsetDateTime::now_utc() - time::Duration::seconds(10);
    as_owner(
        pool,
        organization,
        "UPDATE examinations
         SET room_hours = jsonb_build_array(jsonb_build_object(
             'room', 'Lab 2', 'opens_at', opens_at, 'closes_at', $1))",
        &ended_at.format(&Rfc3339).expect("a time"),
    )
    .await;
    closing.commit().await.expect("the row is let go");

    let left = queued_once(pool, organization, |queued| {
        (queued.iter()).any(|(kind, due_at)| kind == "closes" && seconds_until(*due_at) > 0.0)
    })
    .await;
    let closes = left.iter().find(|(kind, _)| kind == "closes");
    let seconds = seconds_until(closes.expect("the end is queued").1);
    assert!(seconds <= 15.0, "in {seconds} s");
}

/// Stores a publication of a test that does not exist, which the API
/// refuses, for `organization`: the processing of its row fails.
async fn store_unreadable_publication(pool: &PgPool, organization: OrganizationId) {
    as_owner(
        pool,
        organization,
        "INSERT INTO publications
         SELECT organization_id, organization_id, organization_id, $1, now() - interval '2 days'
         FROM organizations",
        "no test's identifier",
    )
    .await;
}

/// A row whose work cannot be read is held back, and the worker goes on with
/// the next.
#[tokio::test]
async fn a_row_whose_processing_panics_keeps_no_other_from_its_own() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    store_unreadable_publication(pool, organization).await;
    for kind in [Kind::Publications, Kind::Previews] {
        queue_now(pool, organization, kind).await;
    }

    let _worker = worker(&database).await;

    queued_once(pool, organization, |queued| {
        queued.iter().all(|(kind, _)| kind != "previews")
    })
    .await;
    let failures = "SELECT failures::bigint FROM queued_work WHERE kind = 'publications'";
    assert_eq!(count(pool, organization, failures).await, 1);
}

/// platform/operations#Queued work that fails
#[tokio::test]
async fn a_failure_of_a_queued_row_is_exported_with_its_kind() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    store_unreadable_publication(&database.pool, organization).await;
    queue_now(&database.pool, organization, Kind::Publications).await;
    let collector = collector().await;

    let _served = Served::exporting(
        &database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &collector,
    )
    .await;

    let failures = latest_once(
        &collector,
        "provatia.queue.failures",
        Some(("provatia.queue", "publications")),
        1.0,
    )
    .await;
    assert_eq!(failures, Some(1.0));
}

/// A queued row one instance is claiming is skipped by another, which
/// claims the next one, the organisation's other kind of work, at once
/// rather than waiting; once the first claim's lease has ended, the row is
/// claimed again.
#[tokio::test]
async fn a_due_row_another_instance_is_claiming_is_skipped() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    for kind in [Kind::ExpiredRecords, Kind::Previews] {
        queue_now(&database.pool, organization, kind).await;
    }
    let now = OffsetDateTime::now_utc();

    let mut claiming = directory_transaction(&database.pool)
        .await
        .expect("a transaction");
    let claimed = queue::update_claim(&mut claiming, now, false)
        .await
        .expect("the queue is read")
        .expect("a due row");
    let mut other = directory_transaction(&database.pool)
        .await
        .expect("a transaction");
    let skipped = tokio::time::timeout(
        Duration::from_secs(5),
        queue::update_claim(&mut other, now, false),
    )
    .await
    .expect("the second claim does not wait for the first")
    .expect("the queue is read")
    .expect("the other due row");
    other.commit().await.expect("the second claim commits");
    claiming.commit().await.expect("the first claim commits");

    // The organisation's rows are due in the order they were queued.
    assert_eq!(
        [
            (claimed.organization, claimed.kind),
            (skipped.organization, skipped.kind)
        ],
        [
            (organization, Kind::ExpiredRecords),
            (organization, Kind::Previews)
        ]
    );
    let mut later = directory_transaction(&database.pool)
        .await
        .expect("a transaction");
    let again = queue::update_claim(&mut later, now + time::Duration::minutes(2), false)
        .await
        .expect("the queue is read");
    assert!(again.is_some(), "a row whose lease ended is claimed again");
}

/// Holds the row of `kind` of `organization` until the transaction ends, as
/// one that creates such work does, so that a worker that has carried out
/// the work waits, as one whose work is long.
async fn hold(pool: &PgPool, organization: OrganizationId, kind: Kind) -> Transaction {
    let mut holder = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query("SELECT FROM queued_work WHERE kind = $1 FOR KEY SHARE")
        .bind(kind.name())
        .execute(&mut *holder)
        .await
        .expect("the row is held");
    holder
}

/// While long work of two organisations holds an instance, the instance
/// begins the close of a third, and leaves the other work of the first,
/// though it was due before the second's.
///
/// platform/examinations#Long work of two other organisations
#[tokio::test]
async fn long_work_of_two_organisations_holds_up_no_close_of_a_third() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    let first = database.store_organization("Northfield").await;
    let second = database.store_organization("Southgate").await;
    let closing = database.store_organization("Westbrook").await;
    let long = Kind::ExpiredRecords;
    for (organization, kind) in [
        (first, long),
        (first, Kind::Previews),
        (second, long),
        (closing, Kind::Closes),
    ] {
        queue_now(pool, organization, kind).await;
    }
    let holders = [
        hold(pool, first, long).await,
        hold(pool, second, long).await,
    ];

    let _worker = worker(&database).await;
    wait_for_locks(pool, 2).await;

    queued_once(pool, closing, |queued| {
        queued.iter().all(|(kind, _)| kind != "closes")
    })
    .await;
    let unclaimed =
        "SELECT count(*) FROM queued_work WHERE kind = 'previews' AND claimed_until IS NULL";
    assert_eq!(count(pool, first, unclaimed).await, 1);
    for holder in holders {
        holder.rollback().await.expect("the row is released");
    }
    for organization in [first, second] {
        queued_once(pool, organization, |queued| {
            (queued.iter()).all(|(_, due_at)| *due_at > OffsetDateTime::now_utc())
        })
        .await;
    }
}

/// platform/examinations#Long work of the same organisation
#[tokio::test]
async fn long_work_of_an_organisation_holds_up_no_close_of_its_own() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    let organization = database.store_organization("Northfield").await;
    let long = Kind::ExpiredRecords;
    for kind in [long, Kind::Closes] {
        queue_now(pool, organization, kind).await;
    }
    let holder = hold(pool, organization, long).await;

    let _worker = worker(&database).await;
    wait_for_locks(pool, 1).await;

    queued_once(pool, organization, |queued| {
        queued.iter().all(|(kind, _)| kind != "closes")
    })
    .await;
    holder.rollback().await.expect("the row is released");
}

/// The worker and the follower of the only organisation each wait on the
/// database as its server goes, the worker for the queue and the follower
/// for its position.
///
/// platform/operations#Database server replaced
#[tokio::test]
async fn queued_work_and_the_following_go_on_after_a_server_gone_without_closing() {
    let database = PlatformDatabase::create().await;
    database.store_organization("Northfield").await;
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        r#"{"data": [], "position": "1"}"#,
    )
    .await;
    // The organisation's first work is due in 90 days, longer than a test may wait.
    sqlx::query("UPDATE queued_work SET due_at = $1")
        .bind(OffsetDateTime::now_utc())
        .execute(&database.pool)
        .await
        .expect("the organisation's work is due");
    let (proxy, url) = FreezingProxy::before(database.url()).await;
    let mut holder = database.pool.begin().await.expect("the transaction opens");
    sqlx::query("LOCK TABLE queued_work, kernel_positions")
        .execute(&mut *holder)
        .await
        .expect("the tables are locked");
    let _served = Served::start(
        &database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        kernel.url().as_str(),
        &[(configuration::DATABASE_URL, &url)],
    )
    .await;
    wait_for_locks(&database.pool, 2).await;
    proxy.freeze();
    holder.rollback().await.expect("the tables are released");
    proxy.thaw();

    tokio::time::timeout(Duration::from_secs(120), async {
        loop {
            let (processed, followed): (bool, bool) = sqlx::query_as(
                "SELECT (SELECT bool_and(due_at > $1 AND claimed_until IS NULL AND failures = 0)
                         FROM queued_work),
                        EXISTS (SELECT FROM kernel_positions)",
            )
            .bind(OffsetDateTime::now_utc())
            .fetch_one(&database.pool)
            .await
            .expect("the work is read");
            if processed && followed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("the work is processed and the event log followed within 2 minutes");
}
