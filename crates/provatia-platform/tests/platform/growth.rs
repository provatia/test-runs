//! What a request sends to the database, at two sizes of the collection it
//! reads or writes, as `docs/platform.md` states it.

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::retention;
use provatia_platform::id::{
    CandidateRecordId, ExaminationId, GroupId, OrganizationId, StaffMemberId, TestId,
};
use provatia_service_testing::StandIn;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::examinations::draft;
use crate::instance::document::Read;
use crate::instance::{Answer, Instance, PASSWORD, PlatformDatabase, SendChecked};
use crate::score_reports::{listed as without_report, reports_of};
use crate::support::{KERNEL, enrolled_administrator, move_codes_back, published_on};

/// The elements of a collection compared with one: a page of a list.
const MANY: usize = 100;

/// An instance whose statements are read, with an examination of `entries`
/// entries published in an organisation, and an administrator's staff session
/// in it.
pub(crate) async fn logged(entries: usize) -> (Instance, String, ExaminationId) {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, entries).await;
    let session = instance
        .staff_session(
            organization,
            "rina@example.org",
            &[Role::Administrator, Role::Invigilator],
        )
        .await;
    (instance, session, examination)
}

/// The answer to `request`, which must have the status `status`, and the
/// statements it sends.
async fn send(
    instance: &Instance,
    request: RequestBuilder,
    status: StatusCode,
) -> (Answer, Vec<String>) {
    let (answer, statements) = instance
        .database
        .statements_of(request.send_checked())
        .await;
    assert_eq!(answer.status(), status, "{}", answer.text());
    (answer, statements)
}

/// The answer to a GET of `path` with `session`, which succeeds, and the
/// statements it sends.
async fn read(instance: &Instance, session: &str, path: &str) -> (Value, Vec<String>) {
    let request = instance.with_session(Method::GET, path, session);
    let (answer, statements) = send(instance, request, StatusCode::OK).await;
    (answer.json(), statements)
}

/// When the only staff session of `instance` made its last request, as
/// recorded.
async fn last_request(instance: &Instance) -> OffsetDateTime {
    sqlx::query_scalar("SELECT last_request_at FROM staff_sessions")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the staff session")
}

#[tokio::test]
async fn a_transaction_is_opened_for_its_organization_in_one_statement() {
    let (instance, session, _) = logged(1).await;
    let (_, statements) = read(&instance, &session, "/v1/groups").await;
    // The transaction that authenticates the request, and the one that
    // authorises it and reads, whose statements are the roles and the groups.
    let opened = |sql: &str| statements.iter().filter(|sent| *sent == sql).count();
    assert_eq!(opened("BEGIN as an organisation"), 2, "{statements:#?}");
    assert_eq!(opened("COMMIT"), 2, "{statements:#?}");
    assert_eq!(statements.len(), 7, "{statements:#?}");
}

/// A staff session that asks each few seconds writes nothing for most of
/// its requests.
#[tokio::test]
async fn a_staff_session_records_its_last_request_once_a_minute() {
    let (instance, session, _) = logged(1).await;
    sqlx::query("UPDATE staff_sessions SET last_request_at = now() - interval '61 seconds'")
        .execute(&instance.database.pool)
        .await
        .expect("the last request a minute ago");
    let before = last_request(&instance).await;
    read(&instance, &session, "/v1/groups").await;
    let recorded = last_request(&instance).await;
    assert!(recorded > before + time::Duration::MINUTE);
    for _ in 0..3 {
        read(&instance, &session, "/v1/groups").await;
    }
    assert_eq!(last_request(&instance).await, recorded);
}

/// What a sign-in sends in each way that it ends: one that names nobody
/// reads that alone, and one that fails is counted.
#[tokio::test]
async fn a_sign_in_sends_what_its_end_needs() {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let rina = enrolled_administrator(&instance, "rina@example.org").await;
    let sign_in = async |email_address: &str, password: &str| {
        move_codes_back(&instance, "rina@example.org").await;
        let request = instance
            .request(Method::POST, "/v1/sign-in")
            .json(&json!({
                "email_address": email_address, "password": password, "code": rina.code(0),
            }))
            .send_checked();
        let (answer, statements) = instance.database.count_of(request).await;
        (answer.status(), statements)
    };

    let unknown = sign_in("no@example.org", PASSWORD).await;
    let failed = sign_in("rina@example.org", "not the password of rina").await;
    let accepted = sign_in("rina@example.org", PASSWORD).await;

    assert_eq!(unknown, (StatusCode::UNAUTHORIZED, 3));
    assert_eq!(failed, (StatusCode::UNAUTHORIZED, 15));
    assert_eq!(accepted, (StatusCode::NO_CONTENT, 21));
}

/// What stores elements of a list for the organisation of an examination,
/// the number of them `$1`.
const ELEMENTS: [&str; 10] = [
    "INSERT INTO candidate_groups (organization_id, group_id, name)
     SELECT organization_id, gen_random_uuid(), 'Class ' || number
     FROM organizations, generate_series(1, $1) AS number",
    "INSERT INTO group_members (organization_id, group_id, candidate_record_id)
     SELECT organization_id, (SELECT min(group_id::text)::uuid FROM candidate_groups),
            candidate_record_id
     FROM candidate_records LIMIT $1",
    "INSERT INTO examinations
         (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
          attempt_limit, markers, candidates_read, context_values)
     SELECT organization_id, gen_random_uuid(), title, test_id, test_version, opens_at, closes_at,
            attempt_limit, markers, candidates_read, context_values
     FROM examinations, generate_series(1, $1) AS number",
    "INSERT INTO staff_members
         (organization_id, staff_member_id, email_address, display_name, roles)
     SELECT organization_id, gen_random_uuid(), number || '@example.org', 'Rina', '{marker}'
     FROM organizations, generate_series(1, $1) AS number",
    "INSERT INTO platform_credentials
         (organization_id, platform_credential_id, name, scopes, secret_digest)
     SELECT organization_id, gen_random_uuid(), 'Registry', '{results:read}', number::text::bytea
     FROM organizations, generate_series(1, $1) AS number",
    "INSERT INTO incidents
         (organization_id, incident_id, examination_id, entry_id, text, recorder, recorder_id,
          occurred_at, recorded_at)
     SELECT organization_id, gen_random_uuid(), examination_id, entry_id, 'Talking',
            'staff_member', gen_random_uuid(), now(), now()
     FROM entries LIMIT $1",
    "INSERT INTO responses
         (organization_id, response_id, examination_id, entry_id, attempt_id, item_key, item_title,
          outcomes)
     SELECT organization_id, gen_random_uuid(), examination_id, entry_id, entry_id::text,
            entry_id::text, 'Red planet, essay', '{SCORE}'
     FROM entries LIMIT $1",
    r#"WITH marked AS (
         INSERT INTO responses
             (organization_id, response_id, examination_id, entry_id, attempt_id, item_key,
              item_title, outcomes, state)
         SELECT organization_id, gen_random_uuid(), examination_id, entry_id, entry_id::text,
                'ESSAY', 'Red planet, essay', '{SCORE}', 'awaiting_second'
         FROM entries LIMIT $1
         RETURNING organization_id, response_id, examination_id)
     INSERT INTO marks
         (organization_id, mark_id, response_id, examination_id, marked_by, marked_by_id,
          outcome_values, marked_at)
     SELECT organization_id, gen_random_uuid(), response_id, examination_id, 'staff_member',
            staff_member_id,
            '{"SCORE": {"base": {"float": 3}}}', now()
     FROM marked JOIN staff_members USING (organization_id)
     WHERE email_address = 'rina@example.org'"#,
    "INSERT INTO audit_records
         (organization_id, audit_record_id, recorded_at, actor, actor_id, action, resource)
     SELECT organization_id, gen_random_uuid(), now(), 'staff_member', gen_random_uuid(),
            'group.create', 'grp_' || number
     FROM organizations, generate_series(1, $1) AS number",
    "INSERT INTO events (organization_id, type, actor, resource, state)
     SELECT organization_id, 'candidate.created', 'candidate', 'cnd_' || number, '{}'
     FROM organizations, generate_series(1, $1) AS number",
];

/// A list that names no attempt in the kernel.
struct List {
    name: &'static str,
    path: String,
    /// The member that holds its elements.
    members: &'static str,
    /// The bytes of the texts an element of it holds for its screens, each
    /// at its bound in characters of 4 bytes, as [`AT_BOUNDS`] makes them.
    texts: usize,
}

/// Each list in an organisation of `examination` and `group`.
fn lists(examination: ExaminationId, group: GroupId) -> Vec<List> {
    let list = |name, path: &str, members, texts| List {
        name,
        path: path.to_owned(),
        members,
        texts,
    };
    // A name, a title, or a display name of 200 characters, a reference of
    // 100, an email address of 254 bytes, an incident's text of 2,000 and
    // its code of 100, and an item's title of 1,024.
    let (name, reference) = (800, 400);
    vec![
        list("groups", "/v1/groups", "data", name),
        list(
            "candidate records",
            "/v1/candidate-records",
            "data",
            name + reference,
        ),
        list(
            "the members of a group",
            &format!("/v1/candidate-records?group={group}"),
            "data",
            name + reference,
        ),
        list("examinations", "/v1/examinations", "data", name + 4_096),
        list(
            "the examinations that await something",
            "/v1/examinations?awaiting=true",
            "data",
            name + 4_096,
        ),
        list("staff members", "/v1/staff-members", "data", name + 254),
        list(
            "platform credentials",
            "/v1/platform-credentials",
            "data",
            name,
        ),
        list("the audit trail", "/v1/audit-records", "data", 0),
        list("events", "/v1/events", "data", 0),
        list(
            "entries",
            &format!("/v1/examinations/{examination}/entries"),
            "data",
            name + reference,
        ),
        list(
            "an observation",
            &format!("/v1/examinations/{examination}/observation"),
            "data",
            name + reference,
        ),
        list(
            "incidents",
            &format!("/v1/examinations/{examination}/incidents"),
            "data",
            8_000 + 400 + name + reference,
        ),
        list(
            "examinations to mark",
            "/v1/examinations-to-mark",
            "data",
            name,
        ),
        list(
            "the progress of marking",
            &format!("/v1/examinations/{examination}/marking-progress"),
            "items",
            4_096,
        ),
    ]
}

/// Each list that names no attempt in the kernel: the same statements for
/// one element as for a page of them.
#[tokio::test]
async fn a_page_of_a_list_sends_the_same_statements_for_one_element_as_for_a_hundred() {
    let mut sent: Vec<BTreeMap<String, Vec<String>>> = Vec::new();
    for count in [1, MANY] {
        let (instance, session, examination) = logged(count).await;
        for statement in ELEMENTS {
            sqlx::query(statement)
                .bind(i64::try_from(count).expect("a count"))
                .execute(&instance.database.pool)
                .await
                .unwrap_or_else(|error| panic!("{statement}: {error}"));
        }
        let group: Uuid = sqlx::query_scalar("SELECT DISTINCT group_id FROM group_members")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the group with members");
        let mut of_lists = BTreeMap::new();
        for list in lists(examination, GroupId::from(group)) {
            let (listed, statements) = read(&instance, &session, &list.path).await;
            assert!(listed[list.members].is_array(), "{}: {listed}", list.name);
            of_lists.insert(list.name.to_owned(), statements);
        }
        sent.push(of_lists);
    }
    assert_eq!(sent[0], sent[1]);
}

/// What makes each text of the elements [`ELEMENTS`] stores as long as it
/// may be, in characters of 4 bytes.
const AT_BOUNDS: [&str; 7] = [
    "UPDATE candidate_groups SET name = rpad(group_id::text, 200, '𝄞')",
    "UPDATE candidate_records
     SET name = rpad(name, 200, '𝄞'), reference = rpad(reference, 100, '𝄞'),
         pnp_document = repeat('a', 65536)",
    r#"UPDATE examinations
       SET title = rpad(title, 200, '𝄞'),
           context_values = '{"V":{"base":{"string":"' || repeat('a', 65000) || '"}}}'"#,
    "UPDATE staff_members
     SET display_name = rpad(display_name, 200, '𝄞'), email_address = rpad(email_address, 254, 'x')",
    "UPDATE platform_credentials SET name = rpad(name, 200, '𝄞')",
    "UPDATE incidents SET text = rpad(text, 2000, '𝄞'), code = repeat('𝄞', 100)",
    "UPDATE responses SET item_title = rpad(item_title, 1024, '𝄞')",
];

/// A page of a list carries only the members its screens show: those of
/// an element take its texts and 512 bytes for its identifiers, numbers,
/// and times.
#[tokio::test]
async fn a_page_of_a_list_carries_the_texts_of_its_screens_and_512_bytes_an_element() {
    let (instance, session, examination) = logged(MANY).await;
    for &statement in ELEMENTS.iter().chain(&AT_BOUNDS) {
        sqlx::query(statement)
            .bind(i64::try_from(MANY).expect("a count"))
            .execute(&instance.database.pool)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    sqlx::query(
        "INSERT INTO test_outlines (organization_id, test_id, version, outline)
         SELECT organization_id, $1, 1, jsonb_build_object('title', repeat('𝄞', 1024))
         FROM organizations",
    )
    .bind(TestId::from(Uuid::from_u128(2)).to_string())
    .execute(&instance.database.pool)
    .await
    .expect("the title of the test");
    let group: Uuid = sqlx::query_scalar("SELECT DISTINCT group_id FROM group_members")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the group with members");
    for list in lists(examination, GroupId::from(group)) {
        let (listed, _) = read(&instance, &session, &list.path).await;
        let elements = listed[list.members].as_array().map_or(0, Vec::len);
        assert!(elements > 0, "{}: {listed}", list.name);
        let each = listed.to_string().len() / elements;
        assert!(
            each <= list.texts + 512,
            "{}: {each} bytes an element",
            list.name
        );
    }
}

/// The request that chooses `count` new markers for `examination`.
async fn choosing_markers(
    instance: &Instance,
    session: &str,
    examination: ExaminationId,
    count: usize,
) -> RequestBuilder {
    let markers: Vec<String> = sqlx::query_scalar(
        "INSERT INTO staff_members
             (organization_id, staff_member_id, email_address, display_name, roles)
         SELECT organization_id, gen_random_uuid(), 'marker-' || n || '@example.org',
                'Dewi Lestari', '{marker}'
         FROM organizations, generate_series(1, $1) AS n RETURNING staff_member_id",
    )
    .bind(i32::try_from(count).expect("a few"))
    .fetch_all(&instance.database.pool)
    .await
    .expect("the markers")
    .into_iter()
    .map(|marker: Uuid| StaffMemberId::from(marker).to_string())
    .collect();
    let path = format!("/v1/examinations/{examination}/markers");
    let nobody = instance.tag_of(&path, session).await.expect("a tag");
    instance
        .with_session(Method::PUT, &path, session)
        .header(IF_MATCH, nobody)
        .json(&json!({ "markers": markers }))
}

/// Each change of a collection a request names writes it whole.
#[tokio::test]
async fn a_change_of_a_collection_sends_the_same_statements_for_one_element_as_for_a_hundred() {
    let mut sent: Vec<BTreeMap<&str, Vec<String>>> = Vec::new();
    for count in [1, MANY] {
        // The entries' candidate records are entered in a second examination.
        let (instance, session, first) = logged(count).await;
        let of = async |statement: &'static str| -> Vec<Uuid> {
            sqlx::query_scalar(statement)
                .fetch_all(&instance.database.pool)
                .await
                .expect("the identifiers")
        };
        sqlx::query(ELEMENTS[0])
            .bind(1_i64)
            .execute(&instance.database.pool)
            .await
            .expect("a group");
        sqlx::query(ELEMENTS[2])
            .bind(1_i64)
            .execute(&instance.database.pool)
            .await
            .expect("a draft");
        let records: Vec<String> = of("SELECT candidate_record_id FROM candidate_records")
            .await
            .into_iter()
            .map(|record| CandidateRecordId::from(record).to_string())
            .collect();
        let group = GroupId::from(of("SELECT group_id FROM candidate_groups").await[0]);
        let draft = of("SELECT examination_id FROM examinations WHERE state = 'draft'").await[0];
        let draft = ExaminationId::from(draft);
        sqlx::query(r#"UPDATE entries SET additional_seconds = '{"P1": 600}'"#)
            .execute(&instance.database.pool)
            .await
            .expect("the additional time");
        let named = json!({ "candidate_records": records });
        let as_in_the_first = json!({
            "candidate_records": records, "take_along_from": first, "preview": true,
        });
        let listed: Vec<Value> = (0..count)
            .map(|number| {
                json!({
                    "reference": format!("2029-{number:04}"), "name": "Dewi Lestari", "room": "Lab 2",
                })
            })
            .collect();
        let listed = json!({ "candidates": listed });
        let file: String = std::iter::once("reference,name,groups\n".to_owned())
            .chain((0..count).map(|number| format!("2028-{number:04},Dewi Lestari,\n")))
            .collect();
        let staff: String =
            std::iter::once("name,email_address,roles,examination,room\n".to_owned())
                .chain((0..count).map(|number| {
                    format!(
                        "Dewi Lestari,dewi-{number}@example.org,invigilator,{draft},Lab {number}\n"
                    )
                }))
                .collect();
        let choosing = choosing_markers(&instance, &session, draft, count).await;
        let post = |path: &str| instance.with_session(Method::POST, path, &session);
        let mut of_changes = BTreeMap::new();
        for (change, request) in [
            (
                "members added to a group",
                post(&format!("/v1/groups/{group}/members")).json(&named),
            ),
            ("markers chosen for an examination", choosing),
            (
                "candidate records entered as in the first, in a preview",
                post(&format!("/v1/examinations/{draft}/entries")).json(&as_in_the_first),
            ),
            (
                "candidate records entered",
                post(&format!("/v1/examinations/{draft}/entries")).json(&named),
            ),
            (
                "candidates of a list entered",
                post(&format!("/v1/examinations/{draft}/entries/import")).json(&listed),
            ),
            (
                "candidate records imported",
                post("/v1/candidate-records/import")
                    .header(CONTENT_TYPE, "text/csv")
                    .body(file),
            ),
            (
                "staff members imported",
                post("/v1/staff-members/import?new_links=true")
                    .header(CONTENT_TYPE, "text/csv")
                    .body(staff),
            ),
        ] {
            let (_, statements) = send(&instance, request, StatusCode::OK).await;
            of_changes.insert(change, statements);
        }
        sent.push(of_changes);
    }
    assert_eq!(sent[0], sent[1]);
}

/// Everyone of a room given another, and that room's report read and signed.
#[tokio::test]
async fn a_room_takes_the_same_statements_for_one_entry_as_for_a_hundred() {
    let mut sent = Vec::new();
    for count in [1, MANY] {
        let (instance, session, examination) = logged(count).await;
        let path = format!("/v1/examinations/{examination}");
        let run = async |change: &'static str| {
            sqlx::query(change)
                .execute(&instance.database.pool)
                .await
                .expect("the change");
        };
        run("UPDATE entries SET room = 'Lab 2'").await;
        let post = |path: &str, body: Value| {
            instance
                .with_session(Method::POST, path, &session)
                .json(&body)
        };
        let rooms = json!({ "from": "Lab 2", "to": [{ "room": "Lab 3", "entries": count }] });
        let change = post(&format!("{path}/room-change"), rooms).header(IF_MATCH, "*");
        let (changed, of_change) = send(&instance, change, StatusCode::OK).await;
        assert_eq!(
            changed.json::<Value>(),
            json!({ "changed": count, "left": 0 })
        );
        run("UPDATE examinations SET state = 'closed', closed_at = now()").await;
        let report = format!("{path}/report?room=Lab%203");
        let (of_room, of_report) = read(&instance, &session, &report).await;
        assert_eq!(of_room["attendance"].as_array().map(Vec::len), Some(count));
        let signature = post(
            &format!("{path}/report/signatures"),
            json!({ "room": "Lab 3" }),
        )
        .header(IF_MATCH, "*");
        let (_, of_signature) = send(&instance, signature, StatusCode::OK).await;
        sent.push([of_change, of_report, of_signature]);
    }
    assert_eq!(sent[0], sent[1]);
}

/// An examination renamed, whose score reports show its title.
#[tokio::test]
async fn an_examination_is_renamed_with_so_many_statements_however_many_its_entries() {
    let mut sent = Vec::new();
    for count in [1, MANY] {
        let (instance, session, examination) = logged(count).await;
        let renaming = instance
            .with_session(
                Method::PATCH,
                &format!("/v1/examinations/{examination}"),
                &session,
            )
            .header(CONTENT_TYPE, "application/merge-patch+json")
            .header(IF_MATCH, "*")
            .body(json!({ "title": "Planets, February" }).to_string());
        let (_, statements) = send(&instance, renaming, StatusCode::OK).await;
        sent.push(statements.len());
    }
    assert_eq!(sent, [25; 2]);
}

/// Stores an examination closed now in every organisation of `pool`, and
/// gives closed examinations a retention of a year.
async fn keep_closed_examinations(pool: &PgPool) {
    let organizations: Vec<Uuid> = sqlx::query_scalar(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, state, delivery_id, context_values,
              closed_at)
         SELECT organization_id, organization_id, 'Planets', 'tst_01m92px12yf8qvgv88322cfnjs', 1,
                now() - interval '2 hours', now() - interval '1 hour', 1, 1, 'nothing',
                'closed', 'dlv_1', '{}', now()
         FROM organizations
         RETURNING organization_id",
    )
    .fetch_all(pool)
    .await
    .expect("the closed examinations");
    for organization in organizations {
        let mut transaction = organization_transaction(pool, organization.into())
            .await
            .expect("a transaction");
        let given = retention::update(&mut transaction, Some(365), StaffMemberId::generate())
            .await
            .expect("the retention is given");
        assert!(given);
        transaction.commit().await.expect("the retention stored");
    }
}

/// The followers of 20 organisations, whose kernel has no event for them,
/// and the queue, which holds no work of them, send no statement for any:
/// an instance reads only what it reads of none, the queue's due work and
/// the organisations. So does an examination whose retention is yet to pass.
#[tokio::test]
async fn an_organization_with_nothing_to_do_costs_no_statement() {
    const ORGANIZATIONS: usize = 20;
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        r#"{"data": [], "position": "1"}"#,
    )
    .await;
    let database = PlatformDatabase::create_logged().await;
    for number in 0..ORGANIZATIONS {
        database
            .store_organization(&format!("Organisation {number}"))
            .await;
    }
    keep_closed_examinations(&database.pool).await;
    let instance = Instance::on(database, kernel.url().as_str()).await;
    let reads = async |count: usize| {
        let before = kernel.requests().len();
        tokio::time::timeout(Duration::from_secs(30), async {
            while kernel.requests().len() < before + count {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the followers read their logs");
    };
    // Each follower has read its position, which the last to start under a
    // load writes late, and then its log, several times.
    tokio::time::timeout(Duration::from_secs(30), async {
        let count = "SELECT count(*) FROM kernel_positions";
        loop {
            let positions: i64 = sqlx::query_scalar(count)
                .fetch_one(&instance.database.pool)
                .await
                .expect("the positions");
            if usize::try_from(positions) == Ok(ORGANIZATIONS) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("every follower has a position");
    reads(10 * ORGANIZATIONS).await;

    let ((), transactions) = instance
        .database
        .transactions_of(reads(10 * ORGANIZATIONS))
        .await;

    assert_eq!(transactions, [] as [Vec<String>; 0]);
}

/// Enters `others` more candidates in `examination`, in `room` if any, as
/// rows, which the API would take minutes to write. The organisation writes
/// them, so that what the entries set off finds its records by their index.
async fn enter_others(
    instance: &Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    others: i64,
    room: Option<&str>,
) {
    let pool = &instance.database.pool;
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    sqlx::query(
        "WITH made AS (
             INSERT INTO candidate_records
                 (organization_id, candidate_record_id, name, reference, candidate)
             SELECT provatia_current_organization(), gen_random_uuid(), 'Other ' || n,
                    'O-' || n, gen_random_uuid()::text
             FROM generate_series(1, $1) AS n
             RETURNING candidate_record_id)
         INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id, room)
         SELECT provatia_current_organization(), gen_random_uuid(), $2, candidate_record_id, $3
         FROM made",
    )
    .bind(others)
    .bind(examination.uuid())
    .bind(room)
    .execute(&mut *transaction)
    .await
    .expect("the other entries");
    transaction.commit().await.expect("the entries stored");
    sqlx::raw_sql("ANALYZE")
        .execute(pool)
        .await
        .expect("the statistics");
}

/// The candidate records an invigilator assigned to the room "Lab 2", and to
/// another examination whole, lists, and the rows the list's statements
/// read, in an organisation whose examination has 20 entries in "Lab 2" and
/// `others` in "Lab 3".
async fn records_of_a_room(others: i64) -> (Vec<Value>, u64) {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, examination, entries) = published_on(instance, 20).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let sari = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    for (entry, _) in &entries {
        let path = format!("/v1/examinations/{examination}/entries/{entry}");
        let given = instance
            .patch(&path, &administrator, &json!({ "room": "Lab 2" }))
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    // An examination of no entry, which she is assigned to whole.
    let resit = instance
        .post(
            "/v1/examinations",
            &administrator,
            &json!({
                "title": "Planets, resit",
                "test": "tst_01m92px12yf8qvgv88322cfnjs",
                "test_version": 1,
                "opens_at": "2047-01-11T08:00:00Z",
                "closes_at": "2047-01-11T10:00:00Z",
                "attempt_limit": 1,
            }),
        )
        .await
        .json::<Value>()["id"]
        .clone();
    let member = crate::support::staff_member_id(&instance, "sari@example.org").await;
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            &administrator,
            &json!({ "assignments": [
                { "examination": examination, "room": "Lab 2" },
                { "examination": resit, "room": null },
            ] }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());
    // Of random identifiers among those of "Lab 2".
    enter_others(&instance, organization, examination, others, Some("Lab 3")).await;

    let request = instance.with_session(Method::GET, "/v1/candidate-records?limit=100", &sari);
    let (answer, read) = instance
        .database
        .rows_read_of(organization, "candidate_records", request.send_checked())
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let listed = answer.json::<Value>()["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|record| record["reference"].clone())
        .collect();
    (listed, read)
}

/// platform/assignments#Candidate records of another room
#[tokio::test]
async fn a_page_of_candidate_records_within_assignments_reads_no_record_of_another_room() {
    let (fewer, read_of_fewer) = records_of_a_room(2_000).await;
    let (more, read_of_more) = records_of_a_room(20_000).await;

    assert_eq!(fewer.len(), 20);
    assert_eq!(fewer, more);
    assert!(read_of_fewer > 0, "the page reads no record");
    assert_eq!(read_of_fewer, read_of_more);
}

/// The rows that a page of an organisation's 20 candidate records reads for
/// an invigilator who has created 5 examinations without rooms, and entered
/// in each the first `entered` of the candidates.
async fn read_by_who_entered(entered: usize) -> u64 {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, _, _) = published_on(instance, 20).await;
    let sari = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let page = "/v1/candidate-records?limit=100";
    let listed = instance.read(page, &sari).await;
    let records: Vec<&Value> = listed["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|record| &record["id"])
        .take(entered)
        .collect();
    assert_eq!(records.len(), entered);
    for _ in 0..5 {
        let own = draft(&instance, &sari).await;
        let added = instance
            .post(
                &format!("/v1/examinations/{own}/entries"),
                &sari,
                &json!({ "candidate_records": records }),
            )
            .await;
        assert_eq!(added.status(), StatusCode::OK, "{}", added.text());
    }
    sqlx::raw_sql("ANALYZE")
        .execute(&instance.database.pool)
        .await
        .expect("the statistics");

    let (again, read) = instance
        .database
        .rows_read_of(
            organization,
            "candidate_records",
            instance.read(page, &sari),
        )
        .await;
    assert_eq!(again, listed);
    read
}

/// Creating an examination assigns the invigilator to it, and she reads the
/// candidates of one without rooms as everyone does.
#[tokio::test]
async fn a_page_of_candidate_records_reads_no_entry_of_ones_own_examinations_without_rooms() {
    let read_of_one = read_by_who_entered(1).await;
    let read_of_each = read_by_who_entered(20).await;

    assert!(read_of_one > 0, "the page reads no record");
    assert_eq!(read_of_one, read_of_each);
}

/// The first examination that awaits something, as an administrator lists
/// it, and the rows of entries the list reads, in an organisation of
/// `waiting` examinations, each with an entry that waits for admission.
async fn first_awaiting(waiting: i64) -> (usize, u64) {
    let (instance, session, _) = logged(1).await;
    sqlx::query(
        "WITH made AS (
             INSERT INTO examinations
                 (organization_id, examination_id, title, test_id, test_version, opens_at,
                  closes_at, attempt_limit, markers, candidates_read, context_values)
             SELECT organization_id, gen_random_uuid(), title, test_id, test_version, opens_at,
                    closes_at, attempt_limit, markers, candidates_read, context_values
             FROM examinations, generate_series(1, $1)
             RETURNING organization_id, examination_id)
         INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id, state)
         SELECT organization_id, gen_random_uuid(), examination_id,
                (SELECT candidate_record_id FROM candidate_records LIMIT 1), 'waiting'
         FROM made",
    )
    .bind(waiting)
    .execute(&instance.database.pool)
    .await
    .expect("the examinations that wait");
    sqlx::raw_sql("ANALYZE")
        .execute(&instance.database.pool)
        .await
        .expect("the statistics");
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");

    let request = instance.with_session(
        Method::GET,
        "/v1/examinations?awaiting=true&limit=1",
        &session,
    );
    let (answer, read) = instance
        .database
        .rows_read_of(organization.into(), "entries", request.send_checked())
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let listed = answer.json::<Value>()["data"]
        .as_array()
        .map_or(0, Vec::len);
    (listed, read)
}

#[tokio::test]
async fn a_page_of_the_examinations_that_await_something_reads_the_entries_of_its_page() {
    let (fewer, read_of_fewer) = first_awaiting(2_000).await;
    let (more, read_of_more) = first_awaiting(20_000).await;

    assert_eq!((fewer, more), (1, 1));
    assert!(read_of_fewer > 0, "the page reads no entry");
    assert_eq!(read_of_fewer, read_of_more);
}

/// How many entries a request adds that enters one candidate record in a
/// draft of `held` entries, and the rows of entries its statements read.
async fn added_to_a_draft(held: i64) -> (usize, u64) {
    let (instance, session, _) = logged(1).await;
    let entered: Uuid = sqlx::query_scalar("SELECT candidate_record_id FROM candidate_records")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the candidate record");
    sqlx::query(ELEMENTS[2])
        .bind(1_i64)
        .execute(&instance.database.pool)
        .await
        .expect("a draft");
    let (organization, draft): (Uuid, Uuid) = sqlx::query_as(
        "SELECT organization_id, examination_id FROM examinations WHERE state = 'draft'",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the draft");
    let draft = ExaminationId::from(draft);
    enter_others(&instance, organization.into(), draft, held, None).await;

    let path = format!("/v1/examinations/{draft}/entries");
    let request = instance
        .with_session(Method::POST, &path, &session)
        .json(&json!({ "candidate_records": [CandidateRecordId::from(entered).to_string()] }));
    let (answer, read) = instance
        .database
        .rows_read_of(organization.into(), "entries", request.send_checked())
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    let added = answer.json::<Value>()["added"]
        .as_array()
        .map_or(0, Vec::len);
    (added, read)
}

#[tokio::test]
async fn an_addition_to_a_draft_reads_none_of_the_entries_it_holds() {
    let (to_fewer, read_of_fewer) = added_to_a_draft(2_000).await;
    let (to_more, read_of_more) = added_to_a_draft(20_000).await;

    assert_eq!((to_fewer, to_more), (1, 1));
    assert_eq!(read_of_fewer, read_of_more);
}

/// The rows read to give `others` entries of an examination more time, and
/// then a room, by each statement and by what it sets off, in a session that
/// gave them to another entry first.
async fn read_to_change(others: i64) -> [u64; 2] {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, 1).await;
    enter_others(&instance, organization, examination, others, None).await;
    let database = &instance.database;
    let mut transaction = organization_transaction(&database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let mut read = [0; 2];
    // The published entry alone has a number.
    for (read, [of_one, of_others]) in read.iter_mut().zip([
        [
            r#"UPDATE entries SET additional_seconds = '{"P1": 600}' WHERE number IS NOT NULL"#,
            r#"UPDATE entries SET additional_seconds = '{"P1": 600}' WHERE number IS NULL"#,
        ],
        [
            "UPDATE entries SET room = 'Lab 2' WHERE number IS NOT NULL",
            "UPDATE entries SET room = 'Lab 2' WHERE number IS NULL",
        ],
    ]) {
        sqlx::raw_sql(of_one)
            .execute(&mut *transaction)
            .await
            .expect("the change of one entry");
        *read = database
            .rows_read_with_triggers(&mut transaction, of_others)
            .await;
    }
    read
}

/// A session keeps the plans of a trigger's statements as it made them for
/// the first rows, those of one entry where a candidate arrived.
#[tokio::test]
async fn a_change_of_many_entries_reads_each_as_often_after_one_of_a_single_entry() {
    let of_some = read_to_change(1_000).await;
    let of_twice_as_many = read_to_change(2_000).await;

    for (some, twice_as_many) in of_some.into_iter().zip(of_twice_as_many) {
        assert!(some >= 1_000, "{some} rows read of 1,000 entries");
        assert!(
            twice_as_many <= 2 * some,
            "{some} rows read of 1,000 entries, and {twice_as_many} of 2,000"
        );
    }
}

/// Whom the document of the score reports of the room "Lab 3", of 20 entries,
/// lists, in an examination of `others` more in rooms of 40, and the rows of
/// entries its statements read.
async fn listed_of_a_room(others: i64) -> (usize, u64) {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, 20).await;
    let results = instance
        .staff_session(organization, "tuti@example.org", &[Role::Results])
        .await;
    let database = &instance.database;
    enter_others(&instance, organization, examination, others, None).await;
    let mut transaction = organization_transaction(&database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    for change in [
        "UPDATE entries SET room = 'Lab 3' WHERE number IS NOT NULL",
        "UPDATE entries AS entry SET number = 20 + other.place, room = 'Room ' || other.place / 40
         FROM (SELECT entry_id, row_number() OVER () AS place FROM entries
               WHERE number IS NULL) AS other
         WHERE entry.entry_id = other.entry_id",
    ] {
        sqlx::raw_sql(change)
            .execute(&mut *transaction)
            .await
            .unwrap_or_else(|error| panic!("{change}: {error}"));
    }
    transaction.commit().await.expect("the rooms stored");
    sqlx::raw_sql("ANALYZE")
        .execute(&database.pool)
        .await
        .expect("the statistics");
    database.issue_reports(organization, examination).await;

    let asked = reports_of(&instance, &results, examination, Some("Lab 3"));
    let (answer, read) = database.rows_read_of(organization, "entries", asked).await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    (without_report(&Read::each(answer.body())).len(), read)
}

/// PostgreSQL reads an examination of fewer entries whole.
#[tokio::test]
async fn the_reports_of_a_room_are_printed_without_reading_the_entries_of_the_others() {
    let (of_fewer, read_of_fewer) = listed_of_a_room(30_000).await;
    let (of_more, read_of_more) = listed_of_a_room(40_000).await;

    assert_eq!((of_fewer, of_more), (20, 20));
    assert!(read_of_fewer > 0, "the document reads no entry");
    assert_eq!(read_of_fewer, read_of_more);
}

/// An organisation as [`beside_given_up`] measures it.
#[derive(Debug, Clone, Copy)]
struct Past {
    /// The responses of the open examination that await their first mark.
    to_mark: i64,
    /// Those of a closed one whose result is given up.
    given_up: i64,
    /// Those of the closed one that are settled.
    settled: i64,
}

/// An instance of `past`, in which every entry has one completed attempt with
/// an essay, with the open examination.
async fn with_past(past: Past) -> (Instance, OrganizationId, ExaminationId) {
    let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
    let (instance, organization, examination, _) = published_on(instance, 1).await;
    let pool = &instance.database.pool;
    let closed: Uuid = sqlx::query_scalar(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, context_values, state, closed_at,
              delivery_id)
         SELECT organization_id, lpad('1', 32, '0')::uuid, 'Planets, last year', test_id,
                test_version, opens_at - interval '1 year', closes_at - interval '1 year',
                attempt_limit, markers, candidates_read, context_values, 'closed',
                closes_at - interval '1 year', 'dlv_past'
         FROM examinations RETURNING examination_id",
    )
    .fetch_one(pool)
    .await
    .expect("the closed examination");
    let others = past.given_up + past.settled;
    enter_others(&instance, organization, closed.into(), others, None).await;
    sqlx::raw_sql("UPDATE candidate_records SET reference = 'P' || reference")
        .execute(pool)
        .await
        .expect("the references of the past");
    enter_others(&instance, organization, examination, past.to_mark, None).await;

    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction of the organisation");
    for statement in [
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_' || entry_id, entry_id, now(), now() FROM entries"
            .to_owned(),
        "INSERT INTO responses
             (organization_id, response_id, examination_id, entry_id, attempt_id, item_key,
              item_title, outcomes)
         SELECT organization_id, gen_random_uuid(), examination_id, entry_id, 'att_' || entry_id,
                'ESSAY', 'Red planet, essay', '{SCORE}'
         FROM entries"
            .to_owned(),
        "UPDATE entries SET state = 'completed'".to_owned(),
        format!(
            "UPDATE entries SET state = 'withdrawn'
             WHERE entry_id IN (SELECT entry_id FROM entries WHERE examination_id = '{closed}'
                                ORDER BY entry_id LIMIT {})",
            past.given_up
        ),
        format!(
            "UPDATE responses SET state = 'settled', scored = true
             FROM entries
             WHERE entries.entry_id = responses.entry_id AND entries.state = 'completed'
               AND responses.examination_id = '{closed}'"
        ),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(statement.clone()))
            .execute(&mut *transaction)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {error}"));
    }
    transaction.commit().await.expect("the essays stored");
    sqlx::raw_sql("VACUUM ANALYZE")
        .execute(pool)
        .await
        .expect("the statistics");
    (instance, organization, examination)
}

/// The lists of what is to be marked, each with the rows its statements read
/// and the milliseconds it takes, in an organisation of `past`.
async fn beside_given_up(past: Past) -> Vec<(&'static str, u64, u128)> {
    let (instance, organization, examination) = with_past(past).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let marker = instance
        .staff_session(organization, "ani@example.org", &[Role::Marker])
        .await;
    let progress = format!("/v1/examinations/{examination}/marking-progress");

    let mut lists = Vec::new();
    for (name, session, path) in [
        (
            "that await something",
            &administrator,
            "/v1/examinations?awaiting=true&limit=10",
        ),
        ("to mark", &marker, "/v1/examinations-to-mark"),
        ("all", &administrator, "/v1/examinations?limit=10"),
        ("progress", &marker, progress.as_str()),
    ] {
        let mut times = Vec::new();
        for _ in 0..9 {
            let started = std::time::Instant::now();
            let answer = instance.get(path, session).await;
            times.push(started.elapsed().as_millis());
            assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        }
        times.sort_unstable();
        let request = instance.with_session(Method::GET, path, session);
        let (_, plans) = instance
            .database
            .plans_of(
                organization,
                "responses AS response",
                request.send_checked(),
            )
            .await;
        println!("{past:?}, {name}:\n{}", plans.join("\n"));
        let request = instance.with_session(Method::GET, path, session);
        let (_, read) = instance
            .database
            .rows_read_of(
                organization,
                "responses AS response",
                request.send_checked(),
            )
            .await;
        lists.push((name, read, times[4]));
    }
    lists
}

/// It prints, and holds nothing.
#[tokio::test]
async fn what_the_lists_take_beside_the_responses_given_up() {
    let mut measured = Vec::new();
    for (to_mark, given_up, settled) in [
        (5_000, 0, 50_000),
        (5_000, 1_000, 50_000),
        (5_000, 20_000, 50_000),
    ] {
        let past = Past {
            to_mark,
            given_up,
            settled,
        };
        measured.push((past, beside_given_up(past).await));
    }
    for (past, lists) in &measured {
        println!("given up, [(list, rows read, milliseconds)]: {past:?}: {lists:?}");
    }
}

/// What each question to the responses takes, by how each is asked whether its
/// result is given up. It prints, and holds nothing.
#[tokio::test]
async fn what_the_question_whether_a_result_is_given_up_costs() {
    let (instance, organization, examination) = with_past(Past {
        to_mark: 5_000,
        given_up: 1_000,
        settled: 50_000,
    })
    .await;
    let forms = [
        ("not asked", "false"),
        (
            "a subquery of one row",
            "((SELECT attempt.chosen = 'cancelled' OR entry.state = 'withdrawn'
               FROM entry_attempts AS attempt
               JOIN entries AS entry USING (organization_id, entry_id)
               WHERE attempt.attempt_id = response.attempt_id) IS TRUE)",
        ),
        (
            "one EXISTS",
            "(EXISTS (SELECT FROM entry_attempts AS attempt
                      JOIN entries AS entry USING (organization_id, entry_id)
                      WHERE attempt.attempt_id = response.attempt_id
                        AND (attempt.chosen = 'cancelled' OR entry.state = 'withdrawn')))",
        ),
        (
            "two EXISTS",
            "(EXISTS (SELECT FROM entry_attempts AS attempt
                      WHERE attempt.attempt_id = response.attempt_id
                        AND attempt.chosen = 'cancelled')
              OR EXISTS (SELECT FROM entries AS entry
                         WHERE entry.entry_id = response.entry_id
                           AND entry.state = 'withdrawn'))",
        ),
    ];
    for (form, given_up) in forms {
        let lacks = "(response.state <> 'settled' AND response.state <> 'settling')";
        let of = examination.uuid();
        for (what, statement) in [
            (
                "next",
                format!(
                    "SELECT response.response_id FROM responses AS response
                     WHERE response.examination_id = '{of}' AND response.item_key = 'ESSAY'
                       AND response.state = ANY('{{awaiting_first,awaiting_second}}')
                       AND NOT {given_up}
                     ORDER BY random() LIMIT 1 FOR UPDATE SKIP LOCKED"
                ),
            ),
            (
                "progress",
                format!(
                    "SELECT item_key, state, count(*) FROM responses AS response
                     WHERE examination_id = ANY(ARRAY['{of}'::uuid]) AND NOT ({lacks} AND {given_up})
                     GROUP BY item_key, state"
                ),
            ),
            (
                "examinations to mark",
                format!(
                    "SELECT DISTINCT response.examination_id FROM responses AS response
                     WHERE {lacks} AND NOT {given_up}"
                ),
            ),
        ] {
            let mut times = Vec::new();
            for _ in 0..9 {
                let mut transaction =
                    organization_transaction(&instance.database.pool, organization)
                        .await
                        .expect("a transaction of the organisation");
                let explained = format!("EXPLAIN (ANALYZE, BUFFERS, TIMING OFF) {statement}");
                let lines: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(explained))
                    .fetch_all(&mut *transaction)
                    .await
                    .expect("the plan");
                transaction.commit().await.expect("the end");
                let time = lines.last().expect("the time").clone();
                times.push(time.replace("Execution Time: ", "").replace(" ms", ""));
                if times.len() == 9 {
                    println!("plan of {what}, {form}:\n{}", lines.join("\n"));
                }
            }
            let mut sorted: Vec<f64> = times.iter().filter_map(|time| time.parse().ok()).collect();
            sorted.sort_by(f64::total_cmp);
            println!("the question, {what}, {form}: {:?} ms", sorted.get(4));
        }
    }
}
