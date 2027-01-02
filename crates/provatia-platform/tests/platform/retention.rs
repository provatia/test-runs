//! The retention of closed examinations: given and taken away by an
//! administrator, told with the first to be deleted, and queued, so that
//! nothing is looked for before its time. The deletions themselves are
//! tested against the kernel.

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::{closing, deletion, entries, retention};
use provatia_platform::id::{CandidateRecordId, ExaminationId, OrganizationId, StaffMemberId};
use provatia_service_testing::database_now;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use crate::instance::{Answer, Instance, PlatformDatabase, wait_for_locks};
use crate::support::{KERNEL, published_entries, published_on, signed_in};

/// The answer to giving closed examinations the retention `days`, or with
/// `None` taking it away, as `session`.
async fn retain(instance: &Instance, session: &str, days: Option<i32>) -> Answer {
    let change = json!({ "examination_retention_days": days });
    instance.patch("/v1/organization", session, &change).await
}

/// The organisation as `session` reads it.
async fn organization_of(instance: &Instance, session: &str) -> Value {
    let read = instance.get("/v1/organization", session).await;
    assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
    read.json()
}

/// The time `text`, in RFC 3339.
fn at(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("a time")
}

/// Stores a closed examination `title` closed `days` days ago.
async fn closed(instance: &Instance, title: &str, days: i32) {
    sqlx::query(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, state, delivery_id, context_values,
              closed_at)
         SELECT organization_id, gen_random_uuid(), $1, 'tst_01m92px12yf8qvgv88322cfnjs', 1,
                now() - interval '2 hours', now() - interval '1 hour', 1, 1, 'nothing',
                'closed', $1, '{}', now() - make_interval(days => $2)
         FROM organizations",
    )
    .bind(title)
    .bind(days)
    .execute(&instance.database.pool)
    .await
    .expect("the closed examination");
}

/// When the deletions of `organization` are queued to be looked at.
async fn queued(pool: &PgPool, organization: OrganizationId) -> Option<OffsetDateTime> {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    sqlx::query_scalar("SELECT due_at FROM queued_work WHERE kind = 'deletions'")
        .fetch_optional(&mut *transaction)
        .await
        .expect("the queued work")
}

/// The days from now until `time`.
async fn days_until(pool: &PgPool, time: OffsetDateTime) -> f64 {
    (time - database_now(pool).await).as_seconds_f64() / 86_400.0
}

/// platform/audit#Retention of closed examinations changed
/// platform/examinations#Retention of closed examinations out of range
#[tokio::test]
async fn an_administrator_gives_closed_examinations_a_retention_of_30_to_3650_days() {
    let (instance, administrator) = signed_in(&[Role::Administrator]).await;
    assert_eq!(
        organization_of(&instance, &administrator).await,
        json!({
            "photo_retention_days": null,
            "examination_retention_days": null,
            "next_examination_deletion": null,
        })
    );

    for days in [30, 3650] {
        let given = retain(&instance, &administrator, Some(days)).await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
        assert_eq!(given.json::<Value>()["examination_retention_days"], days);
    }
    let repeated = retain(&instance, &administrator, Some(3650)).await;
    assert_eq!(repeated.status(), StatusCode::OK, "{}", repeated.text());
    for days in [29, 3651] {
        let refused = retain(&instance, &administrator, Some(days)).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{days}");
        assert_eq!(
            refused.json::<Value>()["errors"][0]["field"],
            "/examination_retention_days"
        );
    }
    let taken_away = retain(&instance, &administrator, None).await;
    assert_eq!(
        taken_away.json::<Value>()["examination_retention_days"],
        Value::Null
    );

    // One for each change, and none for the repeat.
    let path = "/v1/audit-records?action=organization.set_examination_retention";
    let trail = instance.read(path, &administrator).await;
    let trail = trail["data"].as_array().expect("records");
    let changes: Vec<&Value> = trail.iter().map(|record| &record["changes"][0]).collect();
    let field = "/examination_retention_days";
    assert_eq!(
        changes,
        [
            &json!({ "field": field, "after": 30 }),
            &json!({ "field": field, "before": 30, "after": 3650 }),
            &json!({ "field": field, "before": 3650 }),
        ]
    );
}

/// platform/examinations#Old examinations told of
#[tokio::test]
async fn the_first_examination_to_be_deleted_is_told_with_its_day_and_how_many_follow() {
    let (instance, administrator) = signed_in(&[Role::Administrator]).await;
    let pool = &instance.database.pool;
    closed(&instance, "Planets 2025", 400).await;
    closed(&instance, "Planets 2024", 800).await;
    closed(&instance, "Planets 2025, resit", 370).await;
    // Deleted 1 day, less the time this test takes, after the first, and 2.
    closed(&instance, "Planets 2025, third", 357).await;
    closed(&instance, "Planets 2025, fourth", 356).await;
    closed(&instance, "Planets 2026", 1).await;

    let given = retain(&instance, &administrator, Some(365)).await;

    let next = given.json::<Value>()["next_examination_deletion"].clone();
    let deletes_at = at(next["deletes_at"].as_str().expect("a time"));
    assert!(
        (6.99..=7.0).contains(&days_until(pool, deletes_at).await),
        "{deletes_at}"
    );
    assert_eq!(
        (&next["title"], &next["count"]),
        (&json!("Planets 2024"), &json!(4))
    );

    // Lengthened, the first goes alone, after its days.
    let lengthened = retain(&instance, &administrator, Some(1000)).await;
    let next = lengthened.json::<Value>()["next_examination_deletion"].clone();
    let deletes_at = at(next["deletes_at"].as_str().expect("a time"));
    assert!(
        (199.9..=200.0).contains(&days_until(pool, deletes_at).await),
        "{deletes_at}"
    );
    assert_eq!(
        (&next["title"], &next["count"]),
        (&json!("Planets 2024"), &json!(1))
    );
    assert_eq!(
        organization_of(&instance, &administrator).await["next_examination_deletion"],
        next
    );
}

/// platform/examinations#Day of one examination
#[tokio::test]
async fn a_closed_examination_says_when_it_is_deleted() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let deletes_at = async || {
        let read = instance
            .get(&format!("/v1/examinations/{examination}"), &invigilator)
            .await;
        assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
        read.json::<Value>()["deletes_at"].clone()
    };
    retain(&instance, &administrator, Some(90)).await;
    assert_eq!(deletes_at().await, Value::Null, "while it is published");

    // Times that no test may wait for.
    for statement in [
        "UPDATE examinations SET state = 'closed', closed_at = '2027-03-01T12:00:00Z'",
        "UPDATE organizations SET examination_retention_set_at = '2027-02-01T00:00:00Z'",
    ] {
        sqlx::query(statement)
            .execute(&instance.database.pool)
            .await
            .expect("the times moved");
    }
    assert_eq!(deletes_at().await, "2027-05-30T12:00:00Z");

    retain(&instance, &administrator, None).await;
    assert_eq!(deletes_at().await, Value::Null, "without a retention");
}

/// The deletions are queued for when the first is due, at the close and at
/// each change of the retention, and not before there is one.
#[tokio::test]
async fn a_close_and_a_change_of_the_retention_queue_the_first_deletion() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let pool = &instance.database.pool;
    retain(&instance, &administrator, Some(90)).await;
    assert_eq!(queued(pool, organization).await, None);

    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    closing::record(&mut transaction, organization, examination)
        .await
        .expect("the examination is closed");
    transaction.commit().await.expect("the close committed");
    let due = queued(pool, organization)
        .await
        .expect("the first deletion");
    assert!(
        (89.9..=90.0).contains(&days_until(pool, due).await),
        "{due}"
    );

    closed(&instance, "Planets 2024", 800).await;
    retain(&instance, &administrator, Some(80)).await;
    let due = queued(pool, organization)
        .await
        .expect("the first deletion");
    assert!((6.9..=7.0).contains(&days_until(pool, due).await), "{due}");
}

/// An examination closed while an administrator gives the retention is
/// queued once both are stored, though neither saw the other begin.
#[tokio::test]
async fn an_examination_closed_while_the_retention_is_given_is_queued() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let pool = &instance.database.pool;
    let mut giving = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    retention::update(&mut giving, Some(90), StaffMemberId::generate())
        .await
        .expect("the retention given");
    let mut closing = organization_transaction(pool, organization)
        .await
        .expect("a transaction");

    let ((), ()) = tokio::join!(
        async {
            closing::record(&mut closing, organization, examination)
                .await
                .expect("the examination is closed");
        },
        async {
            wait_for_locks(pool, 1).await;
            giving.commit().await.expect("the retention committed");
        },
    );
    closing.commit().await.expect("the close committed");

    let due = queued(pool, organization)
        .await
        .expect("the first deletion");
    assert!(
        (89.9..=90.0).contains(&days_until(pool, due).await),
        "{due}"
    );
}

/// The rows of examinations that a look for what is due reads, in an
/// organisation of `held` closed examinations, of which the retention of
/// three has passed.
async fn read_to_find_the_passed(held: i32) -> (usize, u64) {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let pool = &instance.database.pool;
    for number in 0..3 {
        closed(&instance, &format!("Planets {number}"), 400 + number).await;
    }
    sqlx::query(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, state, delivery_id, context_values,
              closed_at)
         SELECT organization_id, gen_random_uuid(), title, test_id, test_version, opens_at,
                closes_at, attempt_limit, markers, candidates_read, state, 'dlv_' || n,
                context_values, now() - make_interval(secs => n)
         FROM examinations, generate_series(1, $1) AS n WHERE title = 'Planets 0'",
    )
    .bind(held)
    .execute(pool)
    .await
    .expect("the examinations held");
    sqlx::query(
        "UPDATE organizations SET examination_retention_days = 365,
             examination_retention_set_at = now() - interval '30 days',
             examination_retention_set_by = gen_random_uuid()",
    )
    .execute(pool)
    .await
    .expect("the retention");
    sqlx::raw_sql("ANALYZE")
        .execute(pool)
        .await
        .expect("the statistics");
    let look = async {
        let mut transaction = organization_transaction(pool, organization)
            .await
            .expect("a transaction");
        retention::load_due(&mut transaction)
            .await
            .expect("the first due")
            .expect("one is due");
        let passed = retention::list_passed(&mut transaction, 10)
            .await
            .expect("those passed");
        transaction.commit().await.expect("the look ends");
        passed.len()
    };
    instance
        .database
        .rows_read_of(organization, "examinations", Box::pin(look))
        .await
}

#[tokio::test]
async fn a_look_for_a_passed_retention_reads_as_much_of_2000_examinations_as_of_20000() {
    let (fewer, read_of_fewer) = read_to_find_the_passed(2_000).await;
    let (more, read_of_more) = read_to_find_the_passed(20_000).await;

    assert_eq!((fewer, more), (3, 3));
    assert!(read_of_fewer > 0, "the look reads no examination");
    assert_eq!(read_of_fewer, read_of_more);
}

/// A draft of the same test as the one examination of `pool`.
async fn draft_beside(pool: &PgPool) -> ExaminationId {
    let draft: Uuid = sqlx::query_scalar(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, context_values)
         SELECT organization_id, gen_random_uuid(), 'Planets, resit', test_id, test_version,
                opens_at, closes_at, attempt_limit, markers, candidates_read, context_values
         FROM examinations
         RETURNING examination_id",
    )
    .fetch_one(pool)
    .await
    .expect("the draft");
    draft.into()
}

/// The candidate records there are, in the order of their identifiers.
async fn candidate_records(pool: &PgPool) -> Vec<CandidateRecordId> {
    sqlx::query_scalar(
        "SELECT candidate_record_id FROM candidate_records ORDER BY candidate_record_id",
    )
    .fetch_all(pool)
    .await
    .expect("the candidate records")
}

/// Deletes `examination` for every reader, as at the end of its retention when
/// `expired`, and at a request otherwise, with every row of it left.
async fn delete_for_readers(pool: &PgPool, examination: ExaminationId, expired: bool) {
    sqlx::query(
        "INSERT INTO examination_deletions
             (organization_id, examination_id, expired, actor, actor_id)
         SELECT organization_id, examination_id, $2, 'staff_member', gen_random_uuid()
         FROM examinations WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(expired)
    .execute(pool)
    .await
    .expect("the deletion");
}

/// A candidate record that two deleted examinations leave goes with the one
/// whose retention passed, though entries of the other are left.
#[tokio::test]
async fn a_record_entered_in_deleted_examinations_alone_goes_with_the_expired_one() {
    let instance = Instance::start(KERNEL).await;
    let (instance, organization, expired, _) = published_on(instance, 1).await;
    let pool = &instance.database.pool;
    // Removed after the expired one, in the order of their identifiers.
    let deleted: ExaminationId = Uuid::max().into();
    sqlx::query("UPDATE examinations SET examination_id = $1 WHERE examination_id = $2")
        .bind(deleted)
        .bind(draft_beside(pool).await)
        .execute(pool)
        .await
        .expect("the draft renamed");
    let mut entering = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    let records = candidate_records(pool).await;
    entries::insert(&mut entering, organization, deleted, &records, None)
        .await
        .expect("the entry");
    entering.commit().await.expect("the entry committed");
    delete_for_readers(pool, expired, true).await;
    delete_for_readers(pool, deleted, false).await;

    deletion::delete_due(&instance.database.tenant(organization, KERNEL).await)
        .await
        .expect("the examinations are removed");

    assert_eq!(candidate_records(pool).await, []);
}

/// A candidate record entered in a draft while the examination it is left by
/// goes is found entered, and stays.
#[tokio::test]
async fn a_record_entered_elsewhere_as_its_examination_goes_stays() {
    let instance = Instance::start(KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, 1).await;
    let pool = &instance.database.pool;
    let records = candidate_records(pool).await;
    let draft = draft_beside(pool).await;
    let mut entering = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    entries::insert(&mut entering, organization, draft, &records, None)
        .await
        .expect("the entry");
    delete_for_readers(pool, examination, true).await;
    let tenant = instance.database.tenant(organization, KERNEL).await;

    let (deleted, ()) = tokio::join!(deletion::delete_due(&tenant), async {
        wait_for_locks(pool, 1).await;
        entering.commit().await.expect("the entry committed");
    });

    deleted.expect("the examination is removed");
    assert_eq!(candidate_records(pool).await, records);
}

/// A deletion that waits for one of its candidate records holds none that
/// an entry in another examination would wait for in turn.
#[tokio::test]
async fn a_record_is_entered_elsewhere_while_the_deletion_of_its_examination_waits() {
    let instance = Instance::start(KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, 2).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let pool = &instance.database.pool;
    let records = candidate_records(pool).await;
    let draft = draft_beside(pool).await;
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM candidate_records WHERE candidate_record_id = $1 FOR KEY SHARE")
        .bind(records[0])
        .execute(&mut *held)
        .await
        .expect("the first record held");
    delete_for_readers(pool, examination, true).await;
    let tenant = instance.database.tenant(organization, KERNEL).await;
    let path = format!("/v1/examinations/{draft}/entries");
    let body = json!({ "candidate_records": [records[1].to_string()] });

    let (deleted, added) = tokio::join!(deletion::delete_due(&tenant), async {
        wait_for_locks(pool, 1).await;
        let added = instance.post(&path, &session, &body).await;
        held.commit().await.expect("the first record let go");
        added
    });

    assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
    deleted.expect("the examination is removed");
    assert_eq!(candidate_records(pool).await, records[1..]);
}
