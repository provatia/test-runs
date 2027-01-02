//! The plans of the queries whose cost would grow with everything an
//! organisation ever stored, each the one its role has on the rows of a large
//! installation once a connection has sent the query often.

use std::collections::HashMap;

use axum::extract::Query;
use axum::routing::get;
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{ExaminationId, GroupId, StaffMemberId, TestId};
use provatia_platform::records::{self, Actor, AuditRecord};
use provatia_service_testing::{LocalServer, StandIn};
use reqwest::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Instance, PlatformDatabase};
use crate::support::KERNEL;

/// Fills an organisation with 100,000 audit records, 10,000 staff members,
/// each with an invitation and an assignment, 50,000 candidate records in 500
/// groups, seven tenths of them with a photo, and 100 examinations, two of
/// each of 50 tests, which the 200 staff members who came first are chosen to
/// mark, of 1,000 entries, each with an attempt, an incident, and a response
/// to mark, of which all but the last examination's are marked by one of 200
/// markers, settled, and released, and a tenth of these corrected, and
/// gathers the statistics of them. The first half of the examinations is
/// closed, of which all but the first three show their candidates nothing and
/// release nothing. The rows refer to others of the same numbers, and not to
/// a kernel's attempt.
const LARGE_INSTALLATION: [&str; 18] = [
    // A foreign key is checked by a trigger, which the owner's setting
    // turns off.
    "SET session_replication_role = replica",
    "INSERT INTO audit_records
         (organization_id, audit_record_id, recorded_at, actor, actor_id, action, resource)
     SELECT organization_id, gen_random_uuid(), now(), 'staff_member',
            lpad(to_hex(n % 200), 32, '0')::uuid, 'action.' || n % 50, 'res_' || n % 20000
     FROM organizations, generate_series(1, 100000) AS n",
    "INSERT INTO staff_members
         (organization_id, staff_member_id, email_address, display_name, roles)
     SELECT organization_id, gen_random_uuid(), 'marker-' || n || '@example.org', 'Marker ' || n,
            '{marker}'
     FROM organizations, generate_series(1, 10000) AS n",
    "INSERT INTO sign_in_links
         (organization_id, staff_member_id, kind, secret_digest, expires_at)
     SELECT organization_id, staff_member_id, 'invitation', uuid_send(staff_member_id),
            now() + interval '1 day'
     FROM staff_members",
    "INSERT INTO staff_assignments (organization_id, staff_member_id, examination_id, room)
     SELECT organization_id, staff_member_id, gen_random_uuid(), '' FROM staff_members",
    "INSERT INTO candidate_records
         (organization_id, candidate_record_id, name, reference, candidate)
     SELECT organization_id, lpad(to_hex(n), 32, '0')::uuid, 'Candidate ' || n, '2027-' || n,
            gen_random_uuid()
     FROM organizations, generate_series(1, 50000) AS n",
    "INSERT INTO candidate_groups (organization_id, group_id, name)
     SELECT organization_id, lpad(to_hex(n), 32, '0')::uuid, 'Class ' || n
     FROM organizations, generate_series(1, 500) AS n",
    "INSERT INTO candidate_photos
         (organization_id, candidate_record_id, photo, stored_at, due_at)
     SELECT organization_id, lpad(to_hex(n), 32, '0')::uuid, '', now(), now()
     FROM organizations, generate_series(1, 50000) AS n WHERE n % 10 < 7",
    "INSERT INTO group_members (organization_id, group_id, candidate_record_id)
     SELECT organization_id, lpad(to_hex(1 + n % 500), 32, '0')::uuid,
            lpad(to_hex(n), 32, '0')::uuid
     FROM organizations, generate_series(1, 50000) AS n",
    "INSERT INTO examinations
         (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
          attempt_limit, markers, candidates_read, state, delivery_id, context_values)
     SELECT organization_id, lpad(to_hex(n), 32, '0')::uuid, 'Planets ' || n,
            'tst_' || lpad((n % 50)::text, 26, '0'), 1, now(), now() + interval '1 hour', 1, 1,
            CASE WHEN n BETWEEN 4 AND 50 THEN 'nothing' ELSE 'score' END,
            CASE WHEN n <= 50 THEN 'closed' ELSE 'published' END, 'dlv_' || n, '{}'
     FROM organizations, generate_series(1, 100) AS n",
    "INSERT INTO examination_markers (organization_id, examination_id, marker, marker_id)
     SELECT organization_id, examination_id, 'staff_member', staff_member_id
     FROM examinations,
          LATERAL (SELECT staff_member_id FROM staff_members
                   ORDER BY created_at LIMIT 200) AS first",
    "INSERT INTO entries
         (organization_id, entry_id, examination_id, candidate_record_id, state, attempt_id,
          released_at, released_by, released_by_id)
     SELECT organization_id, lpad(to_hex(n), 32, '0')::uuid,
            lpad(to_hex(1 + (n - 1) / 1000), 32, '0')::uuid,
            lpad(to_hex(1 + n % 50000), 32, '0')::uuid, 'completed', 'att_' || lpad(n::text, 26, '0'),
            CASE WHEN released THEN now() END, CASE WHEN released THEN 'staff_member' END,
            CASE WHEN released THEN gen_random_uuid() END
     FROM organizations, generate_series(1, 100000) AS n,
          LATERAL (SELECT n <= 3000 OR n BETWEEN 50001 AND 99000 AS released) AS of_examination",
    "INSERT INTO entry_attempts
         (organization_id, attempt_id, entry_id, started_at, completed_at)
     SELECT organization_id, 'att_' || lpad(n::text, 26, '0'), lpad(to_hex(n), 32, '0')::uuid, now(), now()
     FROM organizations, generate_series(1, 100000) AS n",
    "INSERT INTO responses
         (organization_id, response_id, examination_id, entry_id, attempt_id, item_key, item_title,
          outcomes, state, scored)
     SELECT organization_id, gen_random_uuid(), lpad(to_hex(1 + (n - 1) / 1000), 32, '0')::uuid,
            lpad(to_hex(n), 32, '0')::uuid, 'att_' || lpad(n::text, 26, '0'), 'ESSAY', 'Red planet, essay',
            '{SCORE}',
            CASE WHEN n > 99000 THEN 'awaiting_first' ELSE 'settled' END, n <= 99000
     FROM organizations, generate_series(1, 100000) AS n",
    "INSERT INTO marks
         (organization_id, mark_id, response_id, examination_id, marked_by, marked_by_id,
          outcome_values, outcome_ranges, marked_at)
     SELECT organization_id, gen_random_uuid(), response_id, examination_id, 'staff_member',
            lpad(to_hex(row_number() OVER () % 200), 32, '0')::uuid, '{}', '{}', now()
     FROM responses WHERE state = 'settled'",
    "INSERT INTO corrections
         (organization_id, correction_id, response_id, corrected_by, corrected_by_id, outcome,
          value, outcome_ranges, reason, corrected_at)
     SELECT organization_id, gen_random_uuid(), response_id, 'staff_member', gen_random_uuid(),
            'SCORE', '{}', '{}', 'Appeal upheld', now()
     FROM responses WHERE state = 'settled' LIMIT 9900",
    "INSERT INTO incidents
         (organization_id, incident_id, examination_id, entry_id, text, recorder, recorder_id,
          occurred_at, recorded_at)
     SELECT organization_id, gen_random_uuid(), lpad(to_hex(1 + (n - 1) / 1000), 32, '0')::uuid,
            lpad(to_hex(n), 32, '0')::uuid, 'Talking', 'staff_member', gen_random_uuid(),
            now() - make_interval(secs => n % 5000), now()
     FROM organizations, generate_series(1, 100000) AS n",
    "ANALYZE",
];

/// Fills the organisation of `database` as [`LARGE_INSTALLATION`] says.
async fn fill(database: &PlatformDatabase) {
    execute_each(database, &LARGE_INSTALLATION).await;
}

/// Executes `statements` in order on a connection of their own to
/// `database`, as its owner and without the time limit of an instance's
/// statements, which the rows of a large installation pass on a busy server.
async fn execute_each(database: &PlatformDatabase, statements: &[&'static str]) {
    let mut owner = database
        .pool
        .acquire()
        .await
        .expect("a connection")
        .detach();
    let unlimited = "SET statement_timeout = 0";
    for statement in std::iter::once(&unlimited).chain(statements) {
        sqlx::query(*statement)
            .execute(&mut owner)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
}

/// The identifier of the large installation's row `number`.
fn numbered(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

/// The indexes through which the candidate records are found whose name or
/// reference begins with a text.
const BY_NAME_OR_REFERENCE: [&str; 2] = [
    "candidate_records_name",
    "candidate_records_reference_searched",
];

/// The indexes through which the entry of one reference is found.
const ENTRY_OF_REFERENCE: [&str; 2] = [
    "candidate_records_reference on",
    "entries_organization_id_examination_id_candidate_record_id_key",
];

/// A list, with the table its statements name and the indexes they read
/// through.
type FilteredList = (String, &'static str, &'static [&'static str]);

/// The lists of an organisation, for
/// [`each_filter_of_a_list_reads_through_its_index`].
fn lists_of_an_organization() -> Vec<FilteredList> {
    let actor = StaffMemberId::from(numbered(7));
    let group = GroupId::from(numbered(7));
    vec![
        (
            format!("/v1/audit-records?actor={actor}"),
            "audit_records",
            ["audit_records_actor"].as_slice(),
        ),
        (
            "/v1/audit-records?action=action.7".to_owned(),
            "audit_records",
            &["audit_records_action"],
        ),
        (
            "/v1/audit-records?resource=res_7".to_owned(),
            "audit_records",
            &["audit_records_resource"],
        ),
        (
            "/v1/audit-records?from=2027-01-11T00:00:00Z&to=2027-01-12T00:00:00Z".to_owned(),
            "audit_records",
            &["audit_records_pkey", "audit_record_id >= "],
        ),
        (
            "/v1/candidate-records?starts_with=candidate%204711".to_owned(),
            "candidate_records",
            &BY_NAME_OR_REFERENCE,
        ),
        (
            "/v1/candidate-records?reference=2027-4711".to_owned(),
            "reference = ",
            &["candidate_records_reference on", "candidate_records_pkey"],
        ),
        (
            "/v1/candidate-records?lacks_photo=true&limit=10".to_owned(),
            "examinations AS awaiting",
            &[
                "candidate_records_pkey",
                "candidate_photos_pkey",
                "entries_candidate_record",
            ],
        ),
        (
            "/v1/staff-members?starts_with=marker%204711".to_owned(),
            "staff_members",
            &["staff_members_name", "staff_members_email_address"],
        ),
        (
            format!("/v1/candidate-records?group={group}&limit=10"),
            "group_members",
            &["group_members_pkey", "candidate_records_pkey"],
        ),
        (
            "/v1/examinations?awaiting=true".to_owned(),
            "entries",
            &["entries_waiting", "entries_awaiting"],
        ),
        (
            "/v1/examinations?awaiting=true".to_owned(),
            "responses",
            &["responses_unsettled"],
        ),
        (
            "/v1/examinations?state=closed&limit=10".to_owned(),
            "examinations",
            &["examinations_state"],
        ),
        (
            format!("/v1/examinations?test={}&limit=10", TestId::generate()),
            "examinations",
            &["examinations_test"],
        ),
        (
            "/v1/examinations-to-mark".to_owned(),
            "responses",
            &["responses_unsettled", "responses_item"],
        ),
        (
            "/v1/examinations-marked".to_owned(),
            "FROM marks AS mark",
            &["marks_last", "responses_unsettled", "entries_awaiting"],
        ),
    ]
}

/// The lists of one examination, as [`lists_of_an_organization`].
fn lists_of_an_examination() -> Vec<FilteredList> {
    let examination = ExaminationId::from(numbered(100));
    let closed = ExaminationId::from(numbered(1));
    vec![
        (
            format!("/v1/examinations/{examination}/incidents?limit=10"),
            "FROM incidents",
            &["incidents_of_examination"],
        ),
        (
            format!("/v1/examinations/{examination}/marking-progress"),
            "responses",
            &["responses_item"],
        ),
        (
            format!("/v1/examinations/{examination}/own-marks"),
            "FROM marks AS mark",
            &["marks_last"],
        ),
        (
            format!("/v1/examinations/{closed}/markers/comparison"),
            "FROM marks WHERE",
            &["marks_last", "responses_item"],
        ),
        (
            format!("/v1/examinations/{closed}"),
            "FROM marks WHERE",
            &["marks_last"],
        ),
        (
            format!("/v1/examinations/{examination}"),
            "min(released_at)",
            &["entries_released"],
        ),
        (
            format!("/v1/examinations/{examination}/entries?limit=10"),
            "entries AS entry",
            &["entries_examination"],
        ),
        (
            format!("/v1/examinations/{examination}/access-codes?reference=2027-4711"),
            "reference = ",
            &ENTRY_OF_REFERENCE,
        ),
        (
            format!("/v1/examinations/{examination}/entries?reference=2027-4711"),
            "reference = ",
            &ENTRY_OF_REFERENCE,
        ),
        (
            format!("/v1/examinations/{examination}/observation?standing=absent&limit=10"),
            "entries AS entry",
            &["entries_state"],
        ),
        (
            format!("/v1/examinations/{examination}/observation?starts_with=candidate%204711"),
            "entries AS entry",
            &BY_NAME_OR_REFERENCE,
        ),
        (
            format!("/v1/examinations/{closed}/observation/counts"),
            "entries AS entry",
            &["entry_attempts_entry"],
        ),
    ]
}

/// `plans` without their scans of the tables whose rows are too few for an
/// index: the 100 examinations, and their rescorings, the counts of their right
/// answers, the computations of their cohort scores, the deletions of them
/// under way, and the credentials of the organisation, of which there is none,
/// and the queue, with a row for each kind of work of an organisation.
fn without_small_tables(plans: &[String]) -> String {
    let small = [
        "examinations",
        "rescorings",
        "right_answers",
        "cohort_computations",
        "examination_deletions",
        "platform_credentials",
        "queued_work",
    ];
    small.iter().fold(plans.join("\n"), |plan, table| {
        plan.replace(&format!("Seq Scan on {table}"), "")
    })
}

/// Each list reads the rows it returns or counts through an index that its
/// filter, and where it has one its order, uses, whatever the organisation
/// holds besides, for an administrator as for a marker who invigilates.
#[tokio::test]
async fn each_filter_of_a_list_reads_through_its_index() {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(
            organization,
            "rina@example.org",
            &[Role::Administrator, Role::Invigilator],
        )
        .await;
    let marker = instance
        .staff_session(
            organization,
            "ani@example.org",
            &[Role::Invigilator, Role::Marker],
        )
        .await;
    fill(&instance.database).await;
    // What waits is looked for by whoever is assigned to rooms, who are bound
    // by their assignments.
    let of_rooms: FilteredList = (
        "/v1/examinations?awaiting=true".to_owned(),
        "AS waiting",
        &["entries_waiting", "staff_assignments"],
    );
    let lists = [lists_of_an_organization(), lists_of_an_examination()].concat();
    let of_marker: Vec<_> = (lists.iter())
        .filter(|(_, table, _)| *table == "responses")
        .cloned()
        .chain([of_rooms])
        .collect();
    let lists = (lists.into_iter().map(|list| (&session, list)))
        .chain(of_marker.into_iter().map(|list| (&marker, list)));
    for (session, (path, table, indexes)) in lists {
        let (answer, plans) = instance
            .database
            .plans_of(organization, table, instance.get(&path, session))
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{path}: {}", answer.text());
        assert!(!plans.is_empty(), "{path} reads {table}");
        let plan = without_small_tables(&plans);
        for index in indexes {
            assert!(plan.contains(index), "{path} without {index}:\n{plan}");
        }
        assert!(!plan.contains("Seq Scan"), "{path}:\n{plan}");
        // A page whose rows are sorted reads every row of the list.
        assert!(
            !path.contains("limit=") || !plan.contains("Sort"),
            "{path}:\n{plan}"
        );
    }
}

/// Whether a question was read within the hour, which each answer with one
/// asks, is looked for among the records of its version alone.
#[tokio::test]
async fn a_reading_of_a_question_is_looked_for_through_the_index_of_its_version() {
    let database = PlatformDatabase::create_logged().await;
    let organization = database.store_organization("Northfield").await;
    execute_each(&database, &LARGE_INSTALLATION[..2]).await;
    execute_each(&database, &["ANALYZE audit_records"]).await;
    let actor = Actor::StaffMember(numbered(7).into());
    let record = AuditRecord::new("content.read", &"itm_7/versions/1");

    let (is_recorded, plans) = database
        .plans_of(
            organization,
            "audit_records",
            Box::pin(async {
                let mut transaction = organization_transaction(&database.pool, organization)
                    .await
                    .expect("a transaction of the organisation");
                let is_recorded =
                    records::is_recorded_already(&mut transaction, actor, &record).await;
                transaction.commit().await.expect("nothing was changed");
                is_recorded.expect("the audit trail")
            }),
        )
        .await;

    assert!(!is_recorded);
    let [plan] = &plans[..] else {
        panic!("one statement asks: {plans:?}");
    };
    assert!(plan.contains("audit_records_resource"), "{plan}");
    assert!(plan.contains("audit_record_id >= "), "{plan}");
}

/// platform/examinations#Items that many examinations can present
///
/// An examination read alone looks for its items among those of every
/// published examination through their index, and reads no row of an item it
/// does not hold.
#[tokio::test]
async fn the_20_last_examinations_that_share_items_are_found_through_the_items_index() {
    let items = json!([
        { "qti_identifier": "q7", "title": "Tides" },
        { "qti_identifier": "q8", "title": "Moons" },
    ]);
    let description = answer("ContentDescription", json!({ "items": items }));
    let kernel = StandIn::start(StatusCode::OK, "application/json", description.to_string()).await;
    let instance = Instance::on(
        PlatformDatabase::create_logged().await,
        kernel.url().as_str(),
    )
    .await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    fill(&instance.database).await;
    // Each of the 100 examinations can present 1,000 items, of which q7 and
    // q8 alone are this examination's.
    let items = [
        "INSERT INTO examination_items (organization_id, examination_id, qti_identifier)
         SELECT organization_id, examination_id, 'q' || n
         FROM examinations, generate_series(1, 1000) AS n",
        "ANALYZE examination_items",
        // The first of them, "Planets 1", opens last.
        "UPDATE examinations SET opens_at = opens_at - split_part(title, ' ', 2)::int * interval '1 minute'",
    ];
    execute_each(&instance.database, &items).await;
    let path = format!("/v1/examinations/{}", ExaminationId::from(numbered(100)));

    let (answer, plans) = instance
        .database
        .plans_of(
            organization,
            "examination_items",
            instance.get(&path, &session),
        )
        .await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let shared = answer.json::<Value>()["shared_items"].clone();
    let titles: Vec<&Value> = shared
        .as_array()
        .expect("a list")
        .iter()
        .map(|other| &other["title"])
        .collect();
    let last: Vec<Value> = (1..=20)
        .map(|number| json!(format!("Planets {number}")))
        .collect();
    assert_eq!(titles, last.iter().collect::<Vec<_>>());
    let plan = without_small_tables(&plans);
    assert!(plan.contains("examination_items_item"), "{plan}");
    assert!(!plan.contains("Seq Scan"), "{plan}");
}

/// A kernel whose item bank lists a test, among the tests, or a question
/// set, each at version 1.
async fn listing_a_test_or_a_question_set() -> LocalServer {
    let listed = async |Query(query): Query<HashMap<String, String>>| {
        let (kind, id) = match query.get("kind") {
            Some(_) => ("test", "tst_00000000000000000000000007"),
            None => ("section", "sec_00000000000000000000000007"),
        };
        Json(json!({
            "data": [{
                "id": id, "kind": kind, "qti_identifier": "mars", "title": "Mars", "version": 1,
                "root": "rot_00000000000000000000000001", "path": "mars.xml",
                "created_at": "2026-12-05T09:05:37Z", "external_scored": [],
            }],
            "next_cursor": null,
        }))
    };
    let app = Router::new().route("/v1/content", get(listed));
    LocalServer::start(std::future::ready(app)).await
}

/// What the assessment platform keeps of the tests and of the question sets
/// that a page lists, and of a question set that is read, is read through the
/// keys of its tables, whatever it keeps of others.
#[tokio::test]
async fn what_is_kept_of_the_content_of_a_page_reads_through_its_key() {
    let kernel = listing_a_test_or_a_question_set().await;
    let instance = Instance::on(
        PlatformDatabase::create_logged().await,
        kernel.url().as_str(),
    )
    .await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    let kept = [
        "INSERT INTO template_tests (organization_id, test_id, template)
         SELECT organization_id, 'tst_' || lpad(n::text, 26, '0'), 'korean-for-work'
         FROM organizations, generate_series(1, 100000) AS n",
        r#"INSERT INTO test_outlines (organization_id, test_id, version, outline)
         SELECT organization_id, 'tst_' || lpad(n::text, 26, '0'), 1,
                '{ "title": "Planets", "outcomes": [], "parts": [], "timed_units": [],
                   "candidate_needs": { "scores": [], "parts": [] }, "device_check": "none",
                   "shows_solutions": false, "draws_items": false }'
         FROM organizations, generate_series(1, 100000) AS n"#,
        r#"INSERT INTO question_sets (organization_id, section_id, version, qti_identifier,
                                      question_set, item_versions, points, answer_points)
         SELECT organization_id, 'sec_' || lpad(n::text, 26, '0'), 1, 'RATIOS',
                '{ "title": "Ratios", "items": [{ "item": "itm_00000000000000000000000001", "version": 1 }] }',
                '{}', 60, '[]'
         FROM organizations, generate_series(1, 100000) AS n"#,
        "INSERT INTO audit_records (organization_id, audit_record_id, recorded_at, actor, actor_id,
                                    action, resource)
         SELECT organization_id, gen_random_uuid(), now(), 'staff_member', staff_member_id,
                'content.assemble', 'tst_' || lpad(n::text, 26, '0') || '/versions/1'
         FROM staff_members, generate_series(1, 100000) AS n",
        "ANALYZE template_tests, test_outlines, question_sets, audit_records",
    ];
    execute_each(&instance.database, &kept).await;

    for (path, table, member) in [
        ("/v1/tests", "template_tests", "/data/0/template"),
        ("/v1/tests", "test_outlines", "/data/0/outcomes"),
        ("/v1/tests", "audit_records", "/data/0/created_by"),
        ("/v1/content", "question_sets", "/data/0/points"),
        (
            "/v1/question-sets/sec_00000000000000000000000007",
            "question_sets",
            "/question_set/title",
        ),
    ] {
        let (answer, plans) = instance
            .database
            .plans_of(organization, table, instance.get(path, &session))
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{path}: {}", answer.text());
        let read: Value = answer.json();
        assert!(read.pointer(member).is_some(), "{member} is kept: {read}");
        let plan = plans.join("\n");
        let by_key = ["pkey", "resource"].map(|key| plan.contains(&format!("{table}_{key}")));
        assert!(by_key.contains(&true), "{plan}");
        assert!(!plan.contains(&format!("Seq Scan on {table}")), "{plan}");
    }
}

/// The marks that a marker may still change are found without a reading of
/// those that they gave in other examinations, of the entries of one that
/// states cohort scores, nor of their marks in one where each stands at once.
#[tokio::test]
async fn the_marks_a_marker_may_change_are_found_whatever_else_they_gave() {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    fill(&instance.database).await;
    let (unmarked, stood) = (numbered(100), numbered(1));
    sqlx::query(
        r#"UPDATE examinations
           SET results_released = CASE WHEN examination_id = $2 THEN 'at_completion'
                                       ELSE results_released END,
               cohort_scores = CASE WHEN examination_id = $1
                 THEN '[{ "method": "standardised", "source": "SCORE", "mean": 500,
                          "standard_deviation": 100, "target": "PU_STD" }]'
                 ELSE cohort_scores END"#,
    )
    .bind(unmarked)
    .bind(stood)
    .execute(&instance.database.pool)
    .await
    .expect("the settings");

    let mut read = Vec::new();
    for (given, examination) in [(200, unmarked), (99_000, unmarked), (99_000, stood)] {
        sqlx::query(
            "UPDATE marks SET marked_by_id = (SELECT staff_member_id FROM staff_members
                                              WHERE email_address = 'ani@example.org')
             WHERE mark_id IN (SELECT mark_id FROM marks ORDER BY examination_id LIMIT $1)",
        )
        .bind(given)
        .execute(&instance.database.pool)
        .await
        .expect("the marks given");
        execute_each(&instance.database, &["VACUUM ANALYZE marks"]).await;
        let examination = ExaminationId::from(examination);
        let path = format!("/v1/examinations/{examination}/own-marks");
        let (answer, rows) = instance
            .database
            .rows_read_of(
                organization,
                "FROM marks AS mark JOIN responses",
                instance.get(&path, &marker),
            )
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        read.push(rows);
    }

    // That of the examination alone.
    assert_eq!(read, [1, 1, 1]);

    // The marker gave every mark. One is read of each of the 47 examinations
    // whose results are not released, and none of a released one.
    execute_each(&instance.database, &["DELETE FROM corrections"]).await;
    let (answer, rows) = instance
        .database
        .rows_read_of(
            organization,
            "FROM examinations AS listed",
            instance.get("/v1/examinations-marked", &marker),
        )
        .await;
    let listed: Value = answer.json();
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(47));
    assert!(rows < 1_000, "{rows} rows read");
}
