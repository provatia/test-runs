//! The deletion of an examination: for every reader at once, and of its rows
//! some at a time. What the kernel deletes with it is tested against the
//! kernel.

use axum::Router;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::deletion;
use provatia_platform::id::{EntryId, ExaminationId, OrganizationId};
use provatia_platform::results::releases;
use provatia_service_testing::{LocalServer, database_now, rows_by_table};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::growth::logged;
use crate::instance::{Instance, PlatformDatabase, SendChecked, wait_for_locks};
use crate::kernel::refusal;
use crate::organization_removal::FILLED;
use crate::support::{KERNEL, publish, published_entries};

/// A closed examination of two entries, on an instance whose kernel holds its
/// delivery no more, and the session of an administrator.
struct Closed {
    instance: Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    entries: Vec<(EntryId, String)>,
    session: String,
    /// The kernel, for as long as the instance asks it.
    kernel: LocalServer,
}

impl Closed {
    async fn new() -> Self {
        let app = Router::new().fallback(async || refusal(StatusCode::NOT_FOUND, "not_found"));
        let kernel = LocalServer::start(std::future::ready(app)).await;
        let (instance, organization, examination, entries) =
            published_entries(kernel.url().as_str(), 2).await;
        let session = instance
            .staff_session(organization, "dewi@example.org", &[Role::Administrator])
            .await;
        // Reports follow the results of a kernel, which this suite runs
        // without: one withdrawn needs no key to sign it.
        sqlx::raw_sql(
            "UPDATE examinations SET state = 'closed', closed_at = now();
             INSERT INTO score_reports
                 (organization_id, report_number, entry_id, attempt_id, issued_at, withdrawn_at)
             SELECT organization_id, '7K3M9QX2T4HW8RNC', min(entry_id::text)::uuid, 'att_1', now(),
                    now()
             FROM entries GROUP BY organization_id;
             INSERT INTO staff_assignments (organization_id, staff_member_id, examination_id, room)
             SELECT organization_id, staff_member_id, examination_id, ''
             FROM staff_members JOIN examinations USING (organization_id)",
        )
        .execute(&instance.database.pool)
        .await
        .expect("a report and an assignment");
        Self {
            instance,
            organization,
            examination,
            entries,
            session,
            kernel,
        }
    }

    fn path(&self) -> String {
        format!("/v1/examinations/{}", self.examination)
    }

    /// The answer to its deletion.
    async fn delete(&self) -> StatusCode {
        let deleted = self.instance.delete(&self.path(), &self.session).await;
        deleted.status()
    }

    /// The answers to who asks for the examination, its entries, one of them,
    /// its results, a score report of it, and with an access code of it.
    async fn answers(&self) -> [StatusCode; 6] {
        let path = self.path();
        let read = async |path: &str| self.instance.get(path, &self.session).await.status();
        [
            read(&path).await,
            read(&format!("{path}/entries")).await,
            read(&format!("{path}/entries/{}", self.entries[0].0)).await,
            read(&format!("{path}/results")).await,
            read("/v1/reports/7K3M9QX2T4HW8RNC").await,
            self.instance.enter(&self.entries[1].1).await.status(),
        ]
    }

    /// When the queue deletes next, and when it is to once it has.
    async fn due(&self) -> (OffsetDateTime, Option<OffsetDateTime>) {
        let mut transaction =
            organization_transaction(&self.instance.database.pool, self.organization)
                .await
                .expect("a transaction");
        let queued = sqlx::query_scalar("SELECT due_at FROM queued_work WHERE kind = 'deletions'")
            .fetch_one(&mut *transaction)
            .await
            .expect("the deletion is queued");
        let left = deletion::load_due(&mut transaction)
            .await
            .expect("the database answers");
        (queued, left)
    }

    /// Removes what is left, as the queue does.
    async fn remove_left(&self) {
        let tenant = self
            .instance
            .database
            .tenant(self.organization, self.kernel.url().as_str())
            .await;
        deletion::delete_due(&tenant)
            .await
            .expect("the rows are removed");
    }

    /// The audit records and the events of its deletion.
    async fn recorded(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM audit_records WHERE action = 'examination.delete'),
                    (SELECT count(*) FROM events WHERE type = 'examination.deleted')",
        )
        .fetch_one(&self.instance.database.pool)
        .await
        .expect("the records")
    }
}

/// The tables that hold a row of `examination`.
async fn tables_with(pool: &PgPool, examination: ExaminationId) -> Vec<String> {
    let owner = examination.uuid().to_string();
    let rows = rows_by_table(pool, "examination_id", &owner).await;
    rows.into_iter()
        .filter(|(_, rows)| *rows > 0)
        .map(|(table, _)| table)
        .collect()
}

/// platform/examinations#Deletion cut off half-way
#[tokio::test]
async fn an_examination_is_deleted_for_every_reader_though_its_rows_are_left_to_the_queue() {
    let closed = Closed::new().await;
    let database = &closed.instance.database;
    let [read @ .., entered] = closed.answers().await;
    assert!(!read.contains(&StatusCode::NOT_FOUND), "{read:?}");
    assert_eq!(entered, StatusCode::CREATED);
    let entered = closed.instance.enter(&closed.entries[0].1).await;
    let entered: Value = entered.json_with(StatusCode::CREATED);
    let entry_token = entered["entry_token"].as_str().expect("an entry token");

    database.fail_commits_writing("entries").await;
    let deleted = closed.delete().await;

    assert_eq!(deleted, StatusCode::NO_CONTENT);
    let left = tables_with(&database.pool, closed.examination).await;
    assert_eq!(left, ["entries", "examination_deletions", "examinations"]);
    let [of_examination @ .., of_code] = closed.answers().await;
    assert_eq!(of_examination, [StatusCode::NOT_FOUND; 5]);
    assert_eq!(of_code, StatusCode::UNPROCESSABLE_ENTITY);
    let followed = closed
        .instance
        .request(Method::GET, "/v1/entry")
        .bearer_auth(entry_token)
        .send_checked()
        .await;
    assert_eq!(followed.status(), StatusCode::UNAUTHORIZED);
    let read = async |path: &str| closed.instance.read(path, &closed.session).await;
    assert_eq!(read("/v1/examinations").await["data"], json!([]));
    let staff = read("/v1/staff-members").await;
    assert_eq!(staff["data"][0]["assignments"], json!([]));
    assert_eq!(closed.delete().await, StatusCode::NOT_FOUND);
    let (queued, due) = closed.due().await;
    let now = database_now(&database.pool).await;
    assert!(queued <= now && due.is_some_and(|due| due <= now));

    database.allow_commits_writing("entries").await;
    closed.remove_left().await;

    let left = tables_with(&database.pool, closed.examination).await;
    assert_eq!(left, Vec::<String>::new());
    assert_eq!(closed.due().await.1, None);
    assert_eq!(closed.recorded().await, (1, 1));
}

/// [`FILLED`] deletes each examination for every reader, with a row in every
/// table that names one: at a request the first, and as its retention passed
/// the second. A publication outlives its examination, until the queue settles
/// it.
///
/// platform/examinations#Closed examination
#[tokio::test]
async fn a_deleted_examination_leaves_a_row_in_no_table_but_that_of_publications() {
    let database = PlatformDatabase::create().await;
    let (asked, examination, _) = publish(&database, 1).await;
    let (expired, passed, _) = publish(&database, 1).await;
    sqlx::raw_sql(FILLED)
        .execute(&database.pool)
        .await
        .expect("a row of each organisation in every table");
    sqlx::query("UPDATE examination_deletions SET expired = true WHERE examination_id = $1")
        .bind(passed)
        .execute(&database.pool)
        .await
        .expect("a retention that passed");

    for (organization, examination) in [(asked, examination), (expired, passed)] {
        let held = tables_with(&database.pool, examination).await;
        assert!(
            held.iter().any(|table| table == "cohort_scales"),
            "{held:?}"
        );
        deletion::delete_due(&database.tenant(organization, KERNEL).await)
            .await
            .expect("the examination is removed");
        let left = tables_with(&database.pool, examination).await;
        assert_eq!(left, ["publications"]);
    }
}

/// Both found it before either deleted it.
#[tokio::test]
async fn an_examination_deleted_twice_at_once_is_deleted_once() {
    let closed = Closed::new().await;
    let pool = &closed.instance.database.pool;
    let mut holding = pool.begin().await.expect("a transaction");
    sqlx::query("SELECT FROM examinations FOR UPDATE")
        .execute(&mut *holding)
        .await
        .expect("the examination is held");

    let (first, second, ()) = tokio::join!(closed.delete(), closed.delete(), async {
        wait_for_locks(pool, 2).await;
        holding.commit().await.expect("the examination is let go");
    });

    let mut answers = [first, second];
    answers.sort_unstable();
    assert_eq!(answers, [StatusCode::NO_CONTENT, StatusCode::NOT_FOUND]);
    assert_eq!(closed.recorded().await, (1, 1));
}

/// The queue found the examination before its deletion was stored.
#[tokio::test]
async fn a_release_at_completion_that_waits_for_a_deletion_releases_nothing() {
    let closed = Closed::new().await;
    let pool = &closed.instance.database.pool;
    sqlx::raw_sql(
        "UPDATE examinations SET results_released = 'at_completion';
         UPDATE entries SET state = 'completed';
         UPDATE entries SET released_at = now(), released_by = 'assessment_platform'
         WHERE entry_id = (SELECT min(entry_id::text)::uuid FROM entries)",
    )
    .execute(pool)
    .await
    .expect("one result released, and one that awaits it");
    let tenant = (closed.instance.database)
        .tenant(closed.organization, closed.kernel.url().as_str())
        .await;
    let mut deleting = pool.begin().await.expect("a transaction");
    sqlx::raw_sql(
        "SELECT FROM examinations FOR NO KEY UPDATE;
         INSERT INTO examination_deletions
             (organization_id, examination_id, expired, actor, actor_id)
         SELECT organization_id, examination_id, false, 'staff_member', gen_random_uuid()
         FROM examinations",
    )
    .execute(&mut *deleting)
    .await
    .expect("the deletion");

    let (run, ()) = tokio::join!(releases::release_due(&tenant), async {
        wait_for_locks(pool, 1).await;
        deleting.commit().await.expect("the deletion commits");
    });

    run.expect("the queue's work ends");
    let released: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM entries WHERE released_at IS NOT NULL),
                (SELECT count(*) FROM events WHERE type = 'results.released')",
    )
    .fetch_one(pool)
    .await
    .expect("what is released");
    assert_eq!(released, (1, 0));
}

/// A draft of 1,000 entries is deleted with as many statements as one of a
/// single entry, and each 1,000 more take one transaction more.
///
/// platform/examinations#Large examination deleted
#[tokio::test]
async fn the_entries_of_a_deleted_examination_are_removed_a_thousand_a_transaction() {
    let mut sent = Vec::new();
    for entries in [1, 1_000, 2_001] {
        let (instance, session, examination) = logged(entries).await;
        let pool = &instance.database.pool;
        sqlx::query("UPDATE examinations SET state = 'draft', delivery_id = NULL")
            .execute(pool)
            .await
            .expect("a draft, which no kernel is asked to delete");
        let path = format!("/v1/examinations/{examination}");

        let (deleted, statements) = instance
            .database
            .statements_of(instance.delete(&path, &session))
            .await;

        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
        assert_eq!(tables_with(pool, examination).await, Vec::<String>::new());
        let count = |start: &str| {
            let sent = statements.iter().filter(|sent| sent.starts_with(start));
            sent.count()
        };
        sent.push([
            statements.len(),
            count("DELETE FROM entries"),
            count("COMMIT"),
        ]);
    }
    let [one, thousand, more] = sent[..] else {
        panic!("three deletions: {sent:?}");
    };
    assert_eq!(one[..2], [33, 1]);
    assert_eq!(thousand, one);
    assert_eq!(more[1..], [3, one[2] + 2]);
}
