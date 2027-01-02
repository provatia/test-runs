//! The queue of work no request triggers: what queues it, what is left of
//! it, and how it is claimed.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use provatia_kernel_client::{AttemptId, CandidateId, ContentId};
use provatia_platform::access::Role;
use provatia_platform::admission::entry_tokens::{self, Standing};
use provatia_platform::api::idempotency;
use provatia_platform::candidates::{erasures, photos};
use provatia_platform::configuration;
use provatia_platform::content::{self, previews};
use provatia_platform::database::{Database, directory_transaction, organization_transaction};
use provatia_platform::examinations::kernel_requests::{self, Asked};
use provatia_platform::examinations::{closing, entries, publication};
use provatia_platform::id::{
    CandidateRecordId, EntryId, ExaminationId, ItemId, OrganizationId, TestId,
};
use provatia_platform::invigilation::interventions::{self, Act, Extent};
use provatia_platform::marking::{self, NewResponse, ResponseState};
use provatia_platform::queue::{self, Claim, Kind};
use provatia_platform::records::{Actor, AuditRecord, StaffActor, unconfirmed};
use provatia_platform::results::rescorings::{self, Replacement};
use provatia_platform::results::{ranks, right_answers};
use provatia_platform::staff::{self, NewStaffMember};
use provatia_platform::worker::process_due;
use provatia_service::transactions::Transaction;
use provatia_service::{Background, open_pool};
use provatia_service_testing::{
    Cut, CuttingProxy, FreezingProxy, StandIn, database_now, pass_time,
};
use reqwest::StatusCode;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::instance::exports::{collector, latest_once};
use crate::instance::{Instance, PlatformDatabase, Served, kernel_at, sealing_key, wait_for_locks};
use crate::kernel::{deletions_left, with_two_deletions};
use crate::support::{KERNEL, as_owner, count, published_entries};

/// Each kind of work queued for `organization`, with the seconds until it is
/// due.
async fn queued(pool: &PgPool, organization: OrganizationId) -> Vec<(String, f64)> {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query_as(
        "SELECT kind, extract(epoch FROM due_at - clock_timestamp())::float8
         FROM queued_work ORDER BY kind",
    )
    .fetch_all(&mut *transaction)
    .await
    .expect("the queued work")
}

/// Queues the work `kind` of `organization`, due now.
async fn queue_now(pool: &PgPool, organization: OrganizationId, kind: Kind) {
    queue_for(pool, organization, kind, database_now(pool).await).await;
}

/// Queues the work `kind` of `organization`, due at `due_at`.
async fn queue_for(
    pool: &PgPool,
    organization: OrganizationId,
    kind: Kind,
    due_at: OffsetDateTime,
) {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    queue::insert(&mut transaction, kind, due_at)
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
    ready: impl Fn(&[(String, f64)]) -> bool,
) -> Vec<(String, f64)> {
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
        (
            &ContentId::from("itm_01m92px12tetsrnqd61a3davm3".to_owned()),
            "mars",
        ),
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
        (&Act::Suspend(Extent::Entry), None),
        actor,
        "suspension",
    )
    .await
    .expect("an intervention");
    rescorings::insert(
        transaction,
        organization,
        examination,
        (
            Replacement::Item {
                item: ItemId::from(Uuid::from_u128(3)),
                version: 2,
            },
            "Wrong key",
        ),
        actor,
        "rescoring",
    )
    .await
    .expect("a rescoring");
    let import = AuditRecord::new("content.import_unconfirmed", &organization);
    let settling = time::Duration::minutes(12);
    unconfirmed::insert(
        transaction,
        organization,
        asker,
        "import",
        &import,
        settling,
    )
    .await
    .expect("a record of an import");
}

/// Stores a response of `entry` to mark, whose scores wait for the kernel.
async fn mark(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, entry): (ExaminationId, EntryId),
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
    marking::update_state(transaction, response, ResponseState::Settling)
        .await
        .expect("the scores wait for the kernel");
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
    entries::update_given_scores(transaction, &[(entry, score)], Duration::ZERO)
        .await
        .expect("the entry holds the score");
}

/// Makes the count of the right answers of `examination`, closed, due, which
/// is of the results that staff release.
async fn count_right_answers(transaction: &mut PgConnection, examination: ExaminationId) {
    sqlx::query(
        "UPDATE examinations SET results_released = 'by_staff', candidates_may_cancel = false",
    )
    .execute(&mut *transaction)
    .await
    .expect("the examination is changed");
    right_answers::make_due(transaction, examination)
        .await
        .expect("the count is due");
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
    mark(&mut transaction, organization, (examination, entry)).await;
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
    closing::record(&mut transaction, organization, examination)
        .await
        .expect("the examination is closed");
    count_right_answers(&mut transaction, examination).await;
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

    let due = queued(pool, organization).await;
    let expected = [
        // The erased candidate's attempt may have been the last one open.
        ("closes", 0.0),
        ("cohort_scores", 0.0),
        ("content_deletions", 2.0 * MINUTE),
        ("deletions", 2.0 * MINUTE),
        ("ends", 2.0 * MINUTE),
        ("erasures", MINUTE),
        ("expired_records", 12.0 * HOUR),
        ("given_scores", 0.0),
        ("interventions", 2.0 * MINUTE),
        ("marks", 0.5 * MINUTE),
        ("photos", 365.0 * DAY),
        ("previews", 23.0 * HOUR),
        ("publications", 25.0 * HOUR),
        ("ranks", 15.0),
        ("releases", 0.0),
        ("reports", 0.0),
        ("rescorings", 2.0 * MINUTE),
        ("right_answers", 0.0),
        ("unconfirmed_records", 12.0 * MINUTE),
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
        closes.expect("the end of admission is queued").1
    };
    let published = closes().await;
    assert!((3_580.0..=3_610.0).contains(&published), "in {published} s");

    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let closes_at = (database_now(pool).await + time::Duration::minutes(30))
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
    let due = erasures::list(&mut transaction).await;
    assert_eq!(due.expect("the erasures due").len(), 0);

    erasures::queue_again(&mut transaction)
        .await
        .expect("the erasures are queued");

    let due = erasures::list(&mut transaction).await;
    assert_eq!(due.expect("the erasures due").len(), 1);
    transaction.commit().await.expect("the work is stored");
    let queued = queued(pool, organization).await;
    let erasures = queued.iter().find(|(kind, _)| kind == "erasures");
    assert!(erasures.expect("the work is queued").1 <= 0.0);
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
    let days = left[0].1 / 86_400.0;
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
        queued.iter().any(|(_, seconds)| *seconds > 60.0)
    })
    .await;
    let seconds = queued[0].1;
    assert!((86_340.0..=86_400.0).contains(&seconds), "in {seconds} s");
}

/// Ends the hours of the room "Lab 2" of the examination of `organization`
/// `seconds` ago.
async fn end_hours_of_a_room(pool: &PgPool, organization: OrganizationId, seconds: i64) {
    let ended_at = database_now(pool).await - time::Duration::seconds(seconds);
    as_owner(
        pool,
        organization,
        "UPDATE examinations
         SET rooms = jsonb_build_array(jsonb_build_object(
             'name', 'Lab 2', 'opens_at', opens_at, 'closes_at', $1))",
        &ended_at.format(&Rfc3339).expect("a time"),
    )
    .await;
}

/// The seconds until the next end of admission of `organization` is looked
/// for, where `change` is made once a worker has looked for those due and
/// before it queues the next.
async fn seconds_to_the_next_end_after(
    database: &PlatformDatabase,
    organization: OrganizationId,
    change: impl Future<Output = ()>,
) -> f64 {
    let pool = &database.pool;
    queue_now(pool, organization, Kind::Closes).await;
    let mut closing = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    queue::insert(&mut closing, Kind::Closes, database_now(pool).await)
        .await
        .expect("the row is held");
    let _worker = worker(database).await;
    wait_for_locks(pool, 1).await;
    change.await;
    closing.commit().await.expect("the row is let go");
    let left = queued_once(pool, organization, |queued| {
        (queued.iter()).any(|(kind, seconds)| kind == "closes" && *seconds > 0.0)
    })
    .await;
    let closes = left.iter().find(|(kind, _)| kind == "closes");
    closes.expect("the end is queued").1
}

/// The work looks for what has ended as it begins, and as it is done for what
/// ends next.
///
/// platform/admission#End of a room's hours beside another close
#[tokio::test]
async fn an_end_of_admission_while_its_row_is_processed_stays_queued() {
    let (instance, organization, ..) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;

    // An end is due 10 seconds after it, and this one since a moment ago.
    let ending = end_hours_of_a_room(pool, organization, 10);
    let seconds = seconds_to_the_next_end_after(&instance.database, organization, ending).await;

    assert!(
        seconds <= 15.0,
        "the next end is looked for in {seconds} s, and not within the 15 s between two looks"
    );
}

/// An entry that waits in the room "Lab 3" of a published examination, whose
/// room "Lab 2" ended its hours a minute ago.
struct BesideEndedRoom {
    instance: Instance,
    organization: OrganizationId,
    /// An administrator's staff session.
    session: String,
    /// The path of the examination.
    path: String,
    entry: EntryId,
}

impl BesideEndedRoom {
    async fn new() -> Self {
        let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
        let session = instance
            .staff_session(organization, "dewi@example.org", &[Role::Administrator])
            .await;
        end_hours_of_a_room(&instance.database.pool, organization, 60).await;
        let (entry, code) = &entries[0];
        let beside = Self {
            organization,
            session,
            path: format!("/v1/examinations/{examination}"),
            entry: *entry,
            instance,
        };
        beside.give_room("entry", "Lab 3").await;
        let entered = beside.instance.enter(code).await;
        assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
        beside
    }

    /// Gives the entry `room` in the `way` named: with a change of the entry,
    /// of everyone in the room "Lab 3", or with a list of candidates.
    async fn give_room(&self, way: &str, room: &str) {
        let Self {
            instance,
            session,
            path,
            ..
        } = self;
        let given = match way {
            "entry" => {
                let path = format!("{path}/entries/{}", self.entry);
                instance
                    .patch(&path, session, &json!({ "room": room }))
                    .await
            }
            "room" => {
                let change = json!({ "from": "Lab 3", "to": [{ "room": room, "entries": 1 }] });
                instance.change_rooms(path, session, &change).await
            }
            _ => {
                let listed = json!({ "reference": "2027-0042", "room": room });
                let list = json!({ "candidates": [listed] });
                let path = format!("{path}/entries/import");
                instance.post(&path, session, Some(&list)).await
            }
        };
        assert_eq!(given.status(), StatusCode::OK, "{way}: {}", given.text());
    }
}

/// platform/admission#Room whose hours are over
#[tokio::test]
async fn an_entry_given_a_room_whose_hours_are_over_leaves_the_admission() {
    for way in ["entry", "room", "list"] {
        let beside = BesideEndedRoom::new().await;
        let pool = &beside.instance.database.pool;

        beside.give_room(way, "Lab 2").await;

        let _worker = worker(&beside.instance.database).await;
        queued_once(pool, beside.organization, |queued| {
            (queued.iter()).any(|(kind, seconds)| kind == "closes" && *seconds > 60.0)
        })
        .await;
        let refused = "SELECT count(*) FROM entries WHERE state = 'refused' AND room = 'Lab 2'";
        assert_eq!(count(pool, beside.organization, refused).await, 1, "{way}");
    }
}

/// The work has looked at the entry in the room it had.
#[tokio::test]
async fn an_entry_given_an_ended_room_while_the_row_is_processed_stays_queued() {
    let beside = BesideEndedRoom::new().await;
    let database = &beside.instance.database;

    let giving = beside.give_room("entry", "Lab 2");
    let seconds = seconds_to_the_next_end_after(database, beside.organization, giving).await;

    assert!(
        seconds <= 15.0,
        "the next end is looked for in {seconds} s, and not within the 15 s between two looks"
    );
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
async fn a_row_whose_processing_fails_keeps_no_other_from_its_own() {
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

/// platform/operations#One resource the kernel fails on
#[tokio::test]
async fn a_resource_the_kernel_fails_on_is_exported_as_a_failure_and_holds_up_no_other() {
    let database = PlatformDatabase::create().await;
    let (kernel, organization) =
        with_two_deletions(&database, StatusCode::INTERNAL_SERVER_ERROR).await;
    queue_now(&database.pool, organization, Kind::ContentDeletions).await;
    let collector = collector().await;

    let _served = Served::exporting(
        &database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        kernel.url().as_str(),
        &collector,
    )
    .await;

    let failures = latest_once(
        &collector,
        "provatia.queue.failures",
        Some(("provatia.queue", "content_deletions")),
        1.0,
    )
    .await;
    assert_eq!(failures, Some(1.0));
    // Within one run, since the next comes a minute later.
    let first = format!("itm_{:026}", 1);
    assert_eq!(deletions_left(&database.pool).await, [first]);
    let due = queued(&database.pool, organization).await;
    assert!(
        due.iter().any(|(kind, _)| kind == "content_deletions"),
        "{due:?}"
    );
}

/// The work of the row is done, and is done again each time its claim ends.
#[tokio::test]
async fn a_row_that_cannot_be_taken_off_the_queue_is_exported_as_a_failure_of_its_kind() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    queue_now(&database.pool, organization, Kind::Previews).await;
    sqlx::query("REVOKE ALL ON queued_work FROM provatia_platform_organization")
        .execute(&database.pool)
        .await
        .expect("the rights are taken");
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
        Some(("provatia.queue", "previews")),
        1.0,
    )
    .await;
    assert_eq!(failures, Some(1.0));
}

/// platform/operations#Rights lost in a restore
#[tokio::test]
async fn rights_lost_in_a_restore_are_counted_or_logged_as_an_error() {
    let database = PlatformDatabase::create().await;
    sqlx::query(
        "REVOKE ALL ON queued_work, organization_directory FROM provatia_platform_directory",
    )
    .execute(&database.pool)
    .await
    .expect("the rights are taken");
    let collector = collector().await;

    let served = Served::exporting(
        &database,
        env!("CARGO_BIN_EXE_provatia-platform"),
        KERNEL,
        &collector,
    )
    .await;

    // Counted once at the start, and again 15 seconds later.
    let claims = latest_once(
        &collector,
        "provatia.queue.failures",
        Some(("provatia.queue", "queued_work")),
        1.0,
    )
    .await;
    assert_eq!(claims, Some(1.0));
    let message = "the organisations cannot be read";
    served
        .logged(|record| record["message"] == message && record["level"] == "error")
        .await;
}

/// A queued row one instance is claiming is skipped by another, which
/// claims the next one, the organisation's other kind of work, at once
/// rather than waiting; once the first claim's lease has ended, the row is
/// claimed again.
#[tokio::test]
async fn a_due_row_another_instance_is_claiming_is_skipped() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let organization = database.store_organization("Northfield").await;
    for kind in [Kind::ExpiredRecords, Kind::Previews] {
        queue_now(&database.pool, organization, kind).await;
    }

    let mut claiming = directory_transaction(&database.pool)
        .await
        .expect("a transaction");
    let first = queue::update_claim(&mut claiming, false)
        .await
        .expect("the queue is read")
        .expect("a due row");
    let mut other = directory_transaction(&database.pool)
        .await
        .expect("a transaction");
    let skipped = tokio::time::timeout(
        Duration::from_secs(5),
        queue::update_claim(&mut other, false),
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
            (first.organization, first.kind),
            (skipped.organization, skipped.kind)
        ],
        [
            (organization, Kind::ExpiredRecords),
            (organization, Kind::Previews)
        ]
    );
    pass_time(&database.pool, LEASE).await;
    claimed(&database.pool).await;
}

/// Longer than a claim holds its row.
const LEASE: Duration = Duration::from_mins(2);

/// The claim of an instance on the row of `pool` due earliest.
async fn claimed(pool: &PgPool) -> Claim {
    let mut transaction = directory_transaction(pool).await.expect("a transaction");
    let claimed = queue::update_claim(&mut transaction, false)
        .await
        .expect("the queue is read")
        .expect("a due row");
    transaction.commit().await.expect("the claim is stored");
    claimed
}

#[tokio::test]
async fn a_claim_renewed_holds_its_row_for_as_long_again() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::CohortScores).await;
    let mut claim = claimed(pool).await;
    let next = async || {
        let mut transaction = directory_transaction(pool).await.expect("a transaction");
        let next = queue::update_claim(&mut transaction, false).await;
        next.expect("the queue is read")
    };

    pass_time(pool, Duration::from_secs(50)).await;
    assert!(queue::renew(pool, &mut claim).await.expect("the row"));

    pass_time(pool, Duration::from_secs(50)).await;
    assert!(next().await.is_none(), "another worker claims the row");
    assert!(queue::renew(pool, &mut claim).await.expect("the row"));
    pass_time(pool, LEASE).await;
    assert!(!queue::renew(pool, &mut claim).await.expect("the row"));
    assert!(next().await.is_some(), "no worker claims the row");
}

#[tokio::test]
async fn a_claim_is_renewed_after_a_renewal_whose_answer_was_lost() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    queue_now(&database.pool, organization, Kind::CohortScores).await;
    let mut claim = claimed(&database.pool).await;
    let (proxy, through) = CuttingProxy::before(database.url(), "BEGIN", None).await;
    let pool = PgPool::connect(&through).await.expect("the pool opens");

    for _ in 0..2 {
        proxy.cut(Cut::AfterCommit);
        let lost = queue::renew(&pool, &mut claim).await;
        assert!(proxy.stop(), "the connection is lost");
        lost.expect_err("the answer is lost");
    }

    assert!(queue::renew(&pool, &mut claim).await.expect("the row"));
}

/// platform/cohort-scoring#Mark during a computation that takes minutes
#[tokio::test]
async fn cohort_scores_hold_up_no_other_work_of_their_organisation() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::CohortScores).await;
    claimed(pool).await;

    queue_now(pool, organization, Kind::Marks).await;
    claimed(pool).await;

    queue_now(pool, organization, Kind::Reports).await;
    let mut transaction = directory_transaction(pool).await.expect("a transaction");
    let next = queue::update_claim(&mut transaction, false).await;
    assert!(next.expect("the queue is read").is_none());
}

#[tokio::test]
async fn work_due_later_puts_off_none_that_is_due_now() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::Previews).await;

    let later = database_now(pool).await + time::Duration::HOUR;
    queue_for(pool, organization, Kind::Previews, later).await;

    assert_eq!(claimed(pool).await.kind, Kind::Previews);
}

/// The later of the two waits for a row that it did not see when it began.
#[tokio::test]
async fn work_due_later_puts_off_none_due_now_that_is_queued_at_the_same_time() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    let now = database_now(pool).await;
    let mut first = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    queue::insert(&mut first, Kind::Previews, now)
        .await
        .expect("the work is queued");

    let later = queue_for(
        pool,
        organization,
        Kind::Previews,
        now + time::Duration::HOUR,
    );
    let stored = async {
        wait_for_locks(pool, 1).await;
        first.commit().await.expect("the work is stored");
    };
    tokio::join!(later, stored);

    assert_eq!(claimed(pool).await.kind, Kind::Previews);
}

/// A row that keeps failing waits longer each time, whatever work joins it
/// meanwhile, and begins anew after a success.
#[tokio::test]
async fn a_row_waits_longer_after_each_failure_in_a_row() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::Previews).await;
    let wait = async || {
        let seconds = "SELECT round(extract(epoch FROM due_at - clock_timestamp()))::bigint
                       FROM queued_work WHERE kind = 'previews'";
        count(pool, organization, seconds).await
    };
    let wait_after_failure = async || {
        // It is due by then, however long it waits.
        pass_time(pool, Duration::from_mins(5)).await;
        let claim = claimed(pool).await;
        queue::update_failure(pool, &claim)
            .await
            .expect("the failure is counted");
        wait().await
    };

    for seconds in [15, 30, 60, 120, 240, 240] {
        assert_eq!(wait_after_failure().await, seconds);
    }
    queue_now(pool, organization, Kind::Previews).await;
    assert_eq!(wait().await, 240);
    pass_time(pool, Duration::from_mins(5)).await;
    let claim = claimed(pool).await;
    let again = database_now(pool).await;
    queue::update_finished(pool, &claim, time::Duration::ZERO, async |_| {
        Ok(Some(again))
    })
    .await
    .expect("the row is queued again");
    assert_eq!(wait_after_failure().await, 15);
}

/// An instance that was held up for longer than its lease, as with its
/// machine, leaves the row to the one that has claimed it since.
#[tokio::test]
async fn a_claim_that_has_ended_changes_nothing_of_its_row() {
    let database = PlatformDatabase::create_with_clock_off("0 s").await;
    let organization = database.store_organization("Northfield").await;
    let pool = &database.pool;
    queue_now(pool, organization, Kind::Previews).await;
    let ended = claimed(pool).await;
    pass_time(pool, LEASE).await;
    claimed(pool).await;
    let row = async || -> String {
        sqlx::query_scalar("SELECT queued_work::text FROM queued_work WHERE kind = 'previews'")
            .fetch_one(pool)
            .await
            .expect("the row")
    };
    let held = row().await;

    queue::update_failure(pool, &ended)
        .await
        .expect("the claim is looked for");
    queue::update_finished(pool, &ended, time::Duration::ZERO, async |_| Ok(None))
        .await
        .expect("the claim is looked for");

    assert_eq!(row().await, held);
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
/// begins the close of another, and leaves what was due before it: the long
/// work of a third, and the other work of the first.
///
/// platform/examinations#Long work of two other organisations
#[tokio::test]
async fn long_work_of_other_organisations_holds_up_no_close() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    let first = database.store_organization("Northfield").await;
    let second = database.store_organization("Southgate").await;
    let third = database.store_organization("Eastleigh").await;
    let closing = database.store_organization("Westbrook").await;
    let long = Kind::ExpiredRecords;
    for (organization, kind) in [
        (first, long),
        (first, Kind::Previews),
        (second, long),
        (third, long),
        (closing, Kind::Closes),
    ] {
        queue_now(pool, organization, kind).await;
    }
    let holders = [
        hold(pool, first, long).await,
        hold(pool, second, long).await,
        hold(pool, third, long).await,
    ];

    let _worker = worker(&database).await;
    wait_for_locks(pool, 2).await;

    queued_once(pool, closing, |queued| {
        queued.iter().all(|(kind, _)| kind != "closes")
    })
    .await;
    let unclaimed = "SELECT count(*) FROM queued_work WHERE claimed_until IS NULL";
    for (organization, left) in [(first, 1), (second, 0), (third, 1)] {
        assert_eq!(count(pool, organization, unclaimed).await, left);
    }
    for holder in holders {
        holder.rollback().await.expect("the row is released");
    }
    for organization in [first, second, third] {
        queued_once(pool, organization, |queued| {
            queued.iter().all(|(_, seconds)| *seconds > 0.0)
        })
        .await;
    }
}

/// Nor what an invigilator does in an attempt, the change of an end, or a
/// rank.
///
/// platform/examinations#Long work of the same organisation
#[tokio::test]
async fn long_work_of_an_organisation_holds_up_no_close_of_its_own() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    let organization = database.store_organization("Northfield").await;
    let long = Kind::ExpiredRecords;
    let prompt = [Kind::Closes, Kind::Interventions, Kind::Ends, Kind::Ranks];
    for kind in [long].iter().chain(&prompt) {
        queue_now(pool, organization, *kind).await;
    }
    let holder = hold(pool, organization, long).await;

    let _worker = worker(&database).await;
    wait_for_locks(pool, 1).await;

    queued_once(pool, organization, |queued| {
        (queued.iter()).all(|(queued, _)| prompt.iter().all(|kind| kind.name() != queued))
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
    sqlx::query("UPDATE queued_work SET due_at = now()")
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
                "SELECT (SELECT bool_and(due_at > now() AND claimed_until IS NULL AND failures = 0)
                         FROM queued_work),
                        EXISTS (SELECT FROM kernel_positions)",
            )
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

/// The database server goes as a computation waits on it. Another connection
/// then renews its claim, for up to 30 minutes.
///
/// platform/operations#Database server replaced
#[tokio::test]
async fn a_computation_whose_server_went_without_closing_leaves_its_row_within_2_minutes() {
    let database = PlatformDatabase::create().await;
    let organization = database.store_organization("Northfield").await;
    queue_now(&database.pool, organization, Kind::CohortScores).await;
    let (proxy, url) = FreezingProxy::before(database.url()).await;
    let mut holder = database.pool.begin().await.expect("the transaction opens");
    sqlx::query("LOCK TABLE cohort_computations")
        .execute(&mut *holder)
        .await
        .expect("the table is locked");
    let pool = open_pool(&url, 8).await.expect("the pool opens");
    let outbox = Database::open(pool).await.expect("an outbox");
    let _worker = Background::start(process_due(outbox, kernel_at(KERNEL)));
    wait_for_locks(&database.pool, 1).await;
    proxy.freeze();
    holder.rollback().await.expect("the table is released");
    proxy.thaw();

    tokio::time::timeout(Duration::from_secs(120), async {
        let mut held = true;
        while held {
            tokio::time::sleep(Duration::from_millis(250)).await;
            held = sqlx::query_scalar(
                "SELECT EXISTS (SELECT FROM queued_work
                                WHERE kind = 'cohort_scores' AND failures = 0)",
            )
            .fetch_one(&database.pool)
            .await
            .expect("the row is read");
        }
    })
    .await
    .expect("the row is free for another try");
}

/// Four workers look 1,000 times each for a row of 10 organisations, hold what
/// they claim for a moment, and note it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_two_workers_hold_one_row() {
    let database = PlatformDatabase::create().await;
    let pool = &database.pool;
    for number in 0..10 {
        let organization = database
            .store_organization(&format!("Northfield {number}"))
            .await;
        for kind in [Kind::CohortScores, Kind::Marks, Kind::Closes] {
            queue_now(pool, organization, kind).await;
        }
    }
    let held = Mutex::new(HashSet::new());
    let doubles = AtomicU32::new(0);
    let of = |claim: &Claim| (claim.organization.to_string(), claim.kind.to_string());
    let work = async || {
        for _ in 0..1_000 {
            let mut transaction = directory_transaction(pool).await.expect("a transaction");
            let claimed = queue::update_claim(&mut transaction, false).await;
            transaction.commit().await.expect("the claim is stored");
            let Some(claim) = claimed.expect("the queue is read") else {
                continue;
            };
            let is_first = held.lock().expect("no panic").insert(of(&claim));
            if !is_first {
                doubles.fetch_add(1, Ordering::Relaxed);
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
            held.lock().expect("no panic").remove(&of(&claim));
            let due = database_now(pool).await;
            queue::update_finished(
                pool,
                &claim,
                time::Duration::ZERO,
                async |_: &mut PgConnection| Ok(Some(due)),
            )
            .await
            .expect("the row is queued again");
        }
    };
    tokio::join!(work(), work(), work(), work());
    assert_eq!(doubles.into_inner(), 0, "rows held by two workers");
}
