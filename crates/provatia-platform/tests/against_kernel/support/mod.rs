//! The executable the tests run, the scopes an organisation's API
//! credential carries, an instance with an organisation of a tenant of its
//! own, the requests that publish an examination of the planets test, and a
//! command's output read as text.

mod packages;
mod preview_attempt;
mod published;
pub(crate) mod questions_of_each_kind;

use std::future::Future;
use std::process::Output;
use std::sync::Arc;
use std::time::{Duration, Instant};

use provatia_kernel_client::{
    ApiCredential, AttemptId, Client, EventPosition, EventQuery, KernelUrl,
};
use provatia_kernel_testing::IssuedCredential;
use provatia_kernel_testing::recording::{Held, RecordingProxy};
use provatia_platform::access::Role;
use provatia_platform::database::Database;
use provatia_platform::examinations::{changes, closing};
use provatia_platform::following::{Following, follow_every_organization};
use provatia_platform::id::{EntryId, OrganizationId};
use provatia_platform::invigilation::interventions;
use provatia_platform::metrics::Lags;
use provatia_service::Background;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::sync::Notify;
use uuid::Uuid;

use crate::instance::{Answer, Instance, PlatformDatabase, SendChecked, kernel_at, wait_for_locks};

pub(crate) use packages::{
    SUBJECTS_TAKEN, adaptive_package, chosen_subjects, essay_package, essay_worth,
    examination_package, numbered_package, package_of, planets_with_solutions,
    second_stage_package, section_scores, sectioned, timed_package, with_document, with_test,
    with_test_parts,
};
pub(crate) use preview_attempt::{PreviewAttempt, item_identifier, respond, respond_to_each};
pub(crate) use published::{MISCONDUCT, Published};

/// The assessment platform's executable.
pub(crate) const EXECUTABLE: &str = env!("CARGO_BIN_EXE_provatia-platform");

/// A key other than the one the secrets of the tests are sealed under.
pub(crate) const OTHER_KEY: &str = "ICEiIyQlJicoKSorLC0uLzAxMjM0NTY3ODk6Ozw9Pj8=";

/// The names of the scopes an organisation's API credential carries.
pub(crate) const SCOPES: [&str; 9] = [
    "content:read",
    "content:write",
    "deliveries:read",
    "deliveries:write",
    "attempts:read",
    "attempts:write",
    "results:read",
    "results:score",
    "events:read",
];

/// An instance as a client of the kernel under test, with an organisation
/// bound to a tenant of its own through the credential returned, and a
/// staff session of a staff member with `roles` in it.
pub(crate) async fn signed_in(roles: &[Role]) -> (Instance, String, IssuedCredential) {
    let kernel_url = provatia_kernel_testing::kernel_url();
    signed_in_to(Unserved::new(kernel_url.as_str()).await, roles).await
}

/// An instance not served yet, so that its organisation is there first: an
/// instance follows at once the organisations it finds as it starts, and one
/// created later within 10 seconds, all the time the specs give what
/// follows a completion.
pub(crate) struct Unserved {
    pub(crate) database: PlatformDatabase,
    pub(crate) kernel_url: String,
    /// Whether its clock moves only by [`Instance::advance`].
    pub(crate) test_clock: bool,
}

impl Unserved {
    /// One on a database of its own, a client of the kernel at `kernel_url`.
    pub(crate) async fn new(kernel_url: &str) -> Self {
        Self::on(PlatformDatabase::create().await, kernel_url)
    }

    /// One on `database`, a client of the kernel at `kernel_url`.
    pub(crate) fn on(database: PlatformDatabase, kernel_url: &str) -> Self {
        Self {
            database,
            kernel_url: kernel_url.to_owned(),
            test_clock: false,
        }
    }

    async fn serve(self) -> Instance {
        if self.test_clock {
            Instance::on_with_test_clock(self.database, &self.kernel_url).await
        } else {
            Instance::on(self.database, &self.kernel_url).await
        }
    }
}

/// As [`signed_in`], with `instance`, served once the organisation is bound.
pub(crate) async fn signed_in_to(
    instance: Unserved,
    roles: &[Role],
) -> (Instance, String, IssuedCredential) {
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let organization = instance
        .database
        .bind_organization("Northfield Examinations Board", &credential.secret)
        .await;
    let instance = instance.serve().await;
    let session = instance
        .staff_session(organization, "rina@example.org", roles)
        .await;
    (instance, session, credential)
}

/// The one organisation of `instance`.
pub(crate) async fn organization_of(instance: &Instance) -> OrganizationId {
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    OrganizationId::from(organization)
}

/// A staff session of an invigilator, whom `administrator` assigns to `room`
/// of `examination` alone.
pub(crate) async fn invigilator_of(
    instance: &Instance,
    administrator: &str,
    (examination, room): (&str, &str),
) -> String {
    let organization = organization_of(instance).await;
    let session = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let me = instance.read("/v1/me", &session).await;
    let member = me["id"].as_str().expect("an identifier");
    let assignments = json!([{ "examination": examination, "room": room }]);
    instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            administrator,
            &json!({ "assignments": assignments }),
        )
        .await
        .json_with(StatusCode::OK);
    session
}

/// The times of an examination open from 2047-01-11T08:00:00Z to 12:00
/// that ends at 12:30, far enough ahead to be published.
pub(crate) fn written_window() -> Value {
    json!({
        "opens_at": "2047-01-11T08:00:00Z",
        "closes_at": "2047-01-11T12:00:00Z",
        "ends_at": "2047-01-11T12:30:00Z",
    })
}

/// The times of an examination open from a minute ago for 4 hours, with
/// no end.
pub(crate) fn open_window() -> Value {
    json!({
        "opens_at": from_now(-time::Duration::MINUTE),
        "closes_at": from_now(time::Duration::hours(4)),
    })
}

/// The time `after` from now, to the second, as the API writes it.
pub(crate) fn from_now(after: time::Duration) -> String {
    (OffsetDateTime::now_utc() + after)
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time")
        .format(&Rfc3339)
        .expect("an RFC 3339 time")
}

/// Passes `time` on the assessment platform's clock, which no test may wait
/// for: moves every time of its examinations and their rooms, and of its
/// queue, that much earlier, and none in the kernel.
pub(crate) async fn pass(instance: &Instance, time: time::Duration) {
    for statement in [
        "UPDATE examinations
         SET opens_at = opens_at - $1, closes_at = closes_at - $1, ends_at = ends_at - $1,
             suspended_at = suspended_at - $1,
             rooms = (
                 SELECT COALESCE(jsonb_agg(jsonb_strip_nulls(room || jsonb_build_object(
                     'opens_at', (room->>'opens_at')::timestamptz - $1,
                     'closes_at', (room->>'closes_at')::timestamptz - $1))), '[]')
                 FROM jsonb_array_elements(rooms) AS room)",
        "UPDATE queued_work SET due_at = due_at - $1",
    ] {
        sqlx::query(statement)
            .bind(Duration::try_from(time).expect("a time that passes"))
            .execute(&instance.database.pool)
            .await
            .expect("the times moved");
    }
}

/// Makes the work `kind` of every organisation due now, as once the time of
/// what a test has moved back, or stored as a request that failed left it,
/// has come, so that the queue's next look finds it due.
///
/// Work due already is left alone, since a test that waits for it calls
/// this at each turn: were its time moved to that of each call, a look that
/// had taken its own time just before would find nothing due, and the next
/// comes 15 seconds later. A run at work, which would give the work its next
/// time after this, is changed too, or waited for where it ends.
pub(crate) async fn work_due(instance: &Instance, kind: &str) {
    sqlx::query(
        "WITH queued AS (
             UPDATE queued_work SET due_at = now()
             WHERE kind = $1 AND (due_at > now() OR claimed_until > now()))
         INSERT INTO queued_work (organization_id, kind, due_at)
         SELECT organization_id, $1, now() FROM organizations
         ON CONFLICT (organization_id, kind) DO NOTHING",
    )
    .bind(kind)
    .execute(&instance.database.pool)
    .await
    .expect("the work is due");
}

/// Has the queue find what was asked of the kernel with its outcome unknown as
/// if it had been asked `minutes` earlier, for which no test may wait.
pub(crate) async fn asked_earlier(instance: &Instance, minutes: i32) {
    sqlx::query(
        "UPDATE unconfirmed_records
         SET recorded_at = recorded_at - make_interval(mins => $1),
             due_at = due_at - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(&instance.database.pool)
    .await
    .expect("the records are moved back");
    work_due(instance, "unconfirmed_records").await;
}

/// Has the queue do the work `kind` of every organisation, and returns once
/// it has without a failure, so that a test may assert what it left undone.
/// A run at work already, which may have passed over what the test asks of,
/// is waited for first.
pub(crate) async fn work_done(instance: &Instance, kind: &str) {
    let pool = &instance.database.pool;
    let deadline = Instant::now() + Duration::from_secs(60);
    let due: OffsetDateTime = loop {
        let due = sqlx::query_scalar(
            "WITH made AS (
                 INSERT INTO queued_work (organization_id, kind, due_at)
                 SELECT organization_id, $1, now() FROM organizations
                 ON CONFLICT (organization_id, kind) DO UPDATE SET due_at = now()
                 WHERE queued_work.claimed_until IS NULL OR queued_work.claimed_until <= now()
                 RETURNING organization_id)
             SELECT now()
             WHERE (SELECT count(*) FROM made) = (SELECT count(*) FROM organizations)",
        )
        .bind(kind)
        .fetch_optional(pool)
        .await
        .expect("the work is due");
        if let Some(due) = due {
            break due;
        }
        assert!(Instant::now() < deadline, "a run of {kind} does not end");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    within(Duration::from_secs(30), || async {
        sqlx::query_scalar(
            "SELECT NOT EXISTS (SELECT FROM queued_work
                                WHERE kind = $1 AND (due_at <= $2 OR failures > 0))",
        )
        .bind(kind)
        .bind(due)
        .fetch_one(pool)
        .await
        .expect("the work of the queue")
    })
    .await;
}

/// The identifier of an examination of the test of the package of
/// `files`, with the times of `window`, and `entries` candidate records
/// entered in it, whose references, which an organisation holds once each,
/// are numbered after the records it holds already.
pub(crate) async fn examination_with_entries(
    instance: &Instance,
    session: &str,
    (files, entries): (&[(String, Vec<u8>)], usize),
    window: &Value,
) -> String {
    let imported = import_package(instance, session, files).await;
    let imported: Value = imported.json();
    let test = &imported["content"][0];
    assert_eq!(test["kind"], "test", "{imported}");
    examination_of(instance, session, (test, entries), window).await
}

/// As [`examination_with_entries`], of the test version `test`. The Browser
/// Exam Keys among the members of `window` are listed as staff list them.
pub(crate) async fn examination_of(
    instance: &Instance,
    session: &str,
    (test, entries): (&Value, usize),
    window: &Value,
) -> String {
    let mut members = examination_members(test, window);
    let keys = members
        .as_object_mut()
        .and_then(|members| members.remove("browser_exam_keys"));
    let examination = instance
        .post("/v1/examinations", session, &members)
        .await
        .json_with(StatusCode::CREATED);
    let held = instance
        .get("/v1/candidate-records", session)
        .await
        .json_with(StatusCode::OK)["data"]
        .as_array()
        .map_or(0, Vec::len);
    let mut records = Vec::new();
    for number in held + 1..=held + entries {
        let record = instance.post("/v1/candidate-records", session, &json!({ "name": format!("Candidate {number}"), "reference": format!("2027-{number:04}") })).await.json_with(StatusCode::CREATED);
        records.push(record["id"].clone());
    }
    let id = examination["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    // A request that enters candidates names one at least.
    if !records.is_empty() {
        instance
            .post(
                &format!("/v1/examinations/{id}/entries"),
                session,
                &json!({ "candidate_records": records }),
            )
            .await
            .json_with(StatusCode::OK);
    }
    if let Some(keys) = keys {
        download_configuration(instance, session, &id).await;
        list_keys(instance, session, &id, &keys)
            .await
            .json_with(StatusCode::OK);
    }
    id
}

/// The configuration of Safe Exam Browser of `examination`, as staff download
/// it.
pub(crate) async fn download_configuration(
    instance: &Instance,
    session: &str,
    examination: &str,
) -> Answer {
    let path = format!("/v1/examinations/{examination}/safe-exam-browser-configuration");
    let downloaded = instance.get(&path, session).await;
    assert_eq!(downloaded.status(), StatusCode::OK, "{}", downloaded.text());
    downloaded
}

/// The answer to the change that lists `keys` as the Browser Exam Keys of
/// `examination`.
pub(crate) async fn list_keys(
    instance: &Instance,
    session: &str,
    examination: &str,
    keys: &Value,
) -> Answer {
    instance
        .patch(
            &format!("/v1/examinations/{examination}"),
            session,
            &json!({ "browser_exam_keys": keys }),
        )
        .await
}

/// The answer to the publication of `examination`.
pub(crate) async fn publish(instance: &Instance, session: &str, examination: &str) -> Answer {
    instance
        .post(
            &format!("/v1/examinations/{examination}/publication"),
            session,
            None,
        )
        .await
}

/// A client of the kernel with the organisation's API credential.
pub(crate) fn kernel(credential: &IssuedCredential) -> Client {
    Client::new(
        KernelUrl::new(provatia_kernel_testing::kernel_url()).expect("a kernel URL"),
        ApiCredential::new(credential.secret.clone()).expect("an API credential"),
    )
}

/// Each entry of `examination` that is not withdrawn, in order of
/// reference, with its access code, as `session` discloses them.
pub(crate) async fn access_codes(
    instance: &Instance,
    session: &str,
    examination: &str,
) -> Vec<(EntryId, String)> {
    let mut codes = Vec::new();
    let mut path = format!("/v1/examinations/{examination}/access-codes");
    loop {
        let page = instance.get(&path, session).await.json_with(StatusCode::OK);
        codes.extend(
            page["data"]
                .as_array()
                .expect("the access codes")
                .iter()
                .map(|disclosed| {
                    let text = |member: &str| disclosed[member].as_str().unwrap_or_default();
                    (
                        text("reference").to_owned(),
                        text("entry").parse().expect("an entry"),
                        text("access_code").to_owned(),
                    )
                }),
        );
        let Some(cursor) = page["next_cursor"].as_str() else {
            // The pages run in order of identifier.
            codes.sort();
            return codes
                .into_iter()
                .map(|(_, entry, code)| (entry, code))
                .collect();
        };
        path = format!("/v1/examinations/{examination}/access-codes?cursor={cursor}");
    }
}

/// The members of "Planets, January", an examination of `test`, as an
/// import answers with it, at the times of `window`.
pub(crate) fn examination_members(test: &Value, window: &Value) -> Value {
    let mut members = json!({
        "title": "Planets, January",
        "test": test["id"],
        "test_version": test["version"],
        "attempt_limit": 1,
        "candidates_read": "score",
    });
    for (name, time) in window.as_object().expect("the times") {
        members[name] = time.clone();
    }
    members
}

/// A published examination of the essay package with `entries` entries,
/// each of whose candidates has written the essay and ended the attempt,
/// once each response to mark exists; with a marker's staff session.
pub(crate) async fn marked_by_one(entries: usize) -> (Published, String) {
    let published = essays_written(entries, &essay_package(), &json!({ "markers": 1 })).await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    (published, marker)
}

/// A published examination with the marking settings `marking` of the essay
/// package of `files` with `entries` entries, each of whose candidates has
/// written the essay and ended the attempt, once each response to mark
/// exists.
pub(crate) async fn essays_written(
    entries: usize,
    files: &[(String, Vec<u8>)],
    marking: &Value,
) -> Published {
    let kernel_url = provatia_kernel_testing::kernel_url();
    essays_written_through(kernel_url.as_str(), (files, entries), marking).await
}

/// As [`essays_written`], on an instance that reaches the kernel at
/// `kernel_url`, as through a proxy.
pub(crate) async fn essays_written_through(
    kernel_url: &str,
    (files, entries): (&[(String, Vec<u8>)], usize),
    marking: &Value,
) -> Published {
    let mut members = open_window();
    members["marking"] = marking.clone();
    let instance = Unserved::new(kernel_url).await;
    let published = Published::on(instance, (files, entries), &members).await;
    write_essays(&published).await;
    published
}

/// As [`essays_written`], of an examination whose creation, by an
/// administrator, gives it `members`, its window among them.
pub(crate) async fn essays_written_under(
    members: &Value,
    content: (&[(String, Vec<u8>)], usize),
) -> Published {
    let published = Published::by_administrator(content, members).await;
    write_essays(&published).await;
    published
}

/// Has each candidate of `published` write the essay and end the attempt, and
/// waits until each response to mark exists.
async fn write_essays(published: &Published) {
    let mut entry_tokens = Vec::new();
    for (entry, _) in &published.codes {
        entry_tokens.push(published.enter(*entry).await);
    }
    for (entry, _) in &published.codes {
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
    }
    for entry_token in &entry_tokens {
        write_essay_and_end(published, entry_token).await;
    }
    let created = i64::try_from(published.codes.len()).expect("a count");
    within(Duration::from_secs(30), || async {
        published.responses().await == created
    })
    .await;
}

/// An examination of the essay package with 4 entries, of which 3 wrote
/// the essay and ended their attempt, and the last made no attempt.
pub(crate) async fn three_essays() -> Published {
    let published = Published::of_package(&essay_package(), 4).await;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes[..3] {
        tokens.push(published.enter(*entry).await);
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
    }
    for token in &tokens {
        write_essay_and_end(&published, token).await;
    }
    within(Duration::from_secs(30), || async {
        published.responses().await == 3
    })
    .await;
    published
}

/// The closed examination of 3 essays, each marked 4, whose candidates read
/// `candidates_read`, with an administrator's staff session.
pub(crate) async fn three_final(candidates_read: &str) -> (Published, String) {
    let published = three_essays().await;
    let changed = published
        .change(&json!({ "candidates_read": candidates_read }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK);
    published.mark_essays(3).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    (published, administrator)
}

/// Whether `text` names a resource whose identifiers start with `prefix`,
/// such as `ent_`: the prefix at the start of a word, since a member such as
/// `comment_shown` holds the same letters within one.
pub(crate) fn names_any(text: &str, prefix: &str) -> bool {
    text.match_indices(prefix)
        .any(|(start, _)| !text[..start].ends_with(char::is_alphanumeric))
}

/// The attempt of the only entry of `published`.
pub(crate) async fn the_attempt(published: &Published) -> AttemptId {
    let attempt: String = sqlx::query_scalar("SELECT attempt_id FROM entries")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the attempt");
    AttemptId::from(attempt)
}

/// The attempt of each entry, in the order of `published.codes`.
pub(crate) async fn attempts(published: &Published) -> Vec<AttemptId> {
    let mut attempts = Vec::new();
    for (entry, _) in &published.codes {
        let attempt: String =
            sqlx::query_scalar("SELECT attempt_id FROM entries WHERE entry_id = $1")
                .bind(entry.uuid())
                .fetch_one(&published.instance.database.pool)
                .await
                .expect("the attempt");
        attempts.push(AttemptId::from(attempt));
    }
    attempts
}

/// A published examination of the examination package with one entry,
/// whose candidate has written the essay, commented on it, uploaded a
/// drawing, and ended the attempt, once both responses to mark exist.
pub(crate) async fn written_and_drawn() -> Published {
    let package = examination_package(&[(
        r#"<qti-assessment-item-ref identifier="ESSAY" href="items/essay.xml"/>"#,
        r#"<qti-assessment-item-ref identifier="ESSAY" href="items/essay.xml">
        <qti-item-session-control allow-comment="true"/>
      </qti-assessment-item-ref>"#,
    )]);
    let published = Published::of_package(&package, 1).await;
    let entry_token = published.enter(published.entry()).await;
    let admitted = published.admit(published.entry()).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    write_essay_upload_drawing_and_end(&published, &entry_token).await;
    within(Duration::from_secs(30), || async {
        published.responses().await == 2
    })
    .await;
    published
}

/// The candidate of the admitted entry of `entry_token` takes the attempt,
/// writes the essay, and ends the attempt.
pub(crate) async fn write_essay_and_end(published: &Published, entry_token: &str) {
    let (token, attempt) = taken_attempt(published, entry_token).await;
    write_essay(&token, &attempt).await;
    end(&token, &attempt).await;
}

/// The candidate of the admitted entry of `entry_token` takes the attempt
/// of the examination package's test, writes the essay with the comment
/// "Check the dust", uploads the drawing `orbits.png`, and ends the
/// attempt.
async fn write_essay_upload_drawing_and_end(published: &Published, entry_token: &str) {
    let (token, attempt) = taken_attempt(published, entry_token).await;
    let saved = write_essay(&token, &attempt).await;
    provatia_kernel_testing::send_as_candidate(
        &token,
        Method::POST,
        &["v1", "attempts", &attempt, "items", "ESSAY", "comment"],
        Some(json!({
            "save": "comment-1",
            "revision": saved["revision"],
            "comment": "Check the dust",
        })),
    )
    .await;
    let drawing = provatia_kernel_testing::move_to_item(&token, &attempt, "DRAWING").await;
    provatia_kernel_testing::upload_as_candidate(
        &token,
        &attempt,
        ("DRAWING", &drawing["revision"], "RESPONSE"),
        ("orbits.png", "image/png", drawing_bytes()),
    )
    .await;
    end(&token, &attempt).await;
}

/// The bytes of the drawing a candidate uploads, the planets package's picture
/// of Mars.
pub(crate) fn drawing_bytes() -> Vec<u8> {
    provatia_service_testing::content::file("images/mars.png")
}

/// The candidate session token of the admitted entry of `entry_token`, and
/// its attempt, which the candidate starts unless it is open.
pub(crate) async fn taken_attempt(published: &Published, entry_token: &str) -> (String, String) {
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", entry_token)
        .await
        .json();
    let text = |member: &str| access[member].as_str().expect("a member").to_owned();
    (text("candidate_session_token"), text("attempt"))
}

/// Saves the essay of `attempt` as its candidate, who holds `token`, and
/// returns the kernel's answer.
pub(crate) async fn write_essay(token: &str, attempt: &str) -> Value {
    let essay = provatia_kernel_testing::move_to_item(token, attempt, "ESSAY").await;
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "items", "ESSAY", "responses"],
        Some(json!({
            "save": "essay-1",
            "revision": essay["revision"],
            "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } },
        })),
    )
    .await
}

/// Ends `attempt` as its candidate, who holds `token`.
pub(crate) async fn end(token: &str, attempt: &str) {
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::POST,
        &["v1", "attempts", attempt, "end"],
        None,
    )
    .await;
}

/// The answer to an import, with `session`, of the package of `files`, whose
/// documents are new versions of the content with their QTI identifiers.
pub(crate) async fn import_package(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> Answer {
    instance
        .with_session(Method::POST, "/v1/packages?new_versions=true", session)
        .header(CONTENT_TYPE, "application/zip")
        .body(provatia_service_testing::content::archive(files))
        .send_checked()
        .await
}

/// Every row of every table of the database, each as its JSON text, in
/// which a column of bytes is written in hexadecimal.
pub(crate) async fn every_row(instance: &Instance) -> String {
    rows_of_each_table(instance)
        .await
        .into_iter()
        .map(|(_, rows)| rows)
        .collect()
}

/// The name of each table of the database, with its rows as [`every_row`]
/// writes them.
pub(crate) async fn rows_of_each_table(instance: &Instance) -> Vec<(String, String)> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the tables");
    let mut rows = Vec::new();
    for table in tables {
        let texts: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT row_to_json(row)::text FROM \"{table}\" AS row"
        )))
        .fetch_all(&instance.database.pool)
        .await
        .expect("the rows of a table");
        rows.push((table, texts.join("\n").to_lowercase()));
    }
    rows
}

/// The seconds left in the timed unit `unit` that `body` reports.
pub(crate) fn left(body: &Value, unit: &str) -> f64 {
    body["remaining_times"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|time| time["identifier"] == unit)
        .and_then(|time| time["seconds"].as_f64())
        .unwrap_or_else(|| panic!("{body} reports the time left in {unit}"))
}

/// Runs the queue's work of the examinations of `published` now.
pub(crate) async fn run_queue(published: &Published) {
    let tenant = published.tenant().await;
    closing::close_due(&tenant)
        .await
        .expect("the closes are carried out");
    changes::settle_each(&tenant)
        .await
        .expect("the ends are settled");
    interventions::settle_each(&tenant)
        .await
        .expect("the interventions are settled");
}

/// How soon an erasure the kernel answers completes: far above the queue's
/// work due at once, the 15 seconds between a worker's looks, twice, and
/// the kernel's removal, on a machine busy with other work.
const ERASURE_DEADLINE: Duration = Duration::from_secs(180);

/// Returns once an erasure is complete, each made to have been accepted
/// long enough ago for no admission to start an attempt, with the queue's
/// work for them due, rather than a minute after its last run or longer
/// after a failure: times no test may wait for.
pub(crate) async fn erasure_completed(instance: &Instance) {
    let pool = &instance.database.pool;
    sqlx::query("UPDATE erasures SET accepted_at = now() - interval '3 minutes'")
        .execute(pool)
        .await
        .expect("the erasure was accepted before");
    // Once: the kernel answers a request made after the removal with another
    // identifier, by which the event of the first would be passed over.
    sqlx::query("UPDATE erasures SET asked_at = NULL")
        .execute(pool)
        .await
        .expect("the erasure is asked for again");
    within(ERASURE_DEADLINE, || async {
        work_due(instance, "erasures").await;
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM events WHERE type = 'candidate.erased')")
            .fetch_one(pool)
            .await
            .expect("the events")
    })
    .await;
}

/// Returns once the follower reads the event log through `proxy`: an instance
/// follows an organisation up to 10 seconds after it is created.
pub(crate) async fn following(proxy: &RecordingProxy) {
    within(Duration::from_secs(30), async || {
        let requests = proxy.recorded();
        requests.iter().any(|request| request.path == "/v1/events")
    })
    .await;
}

/// Holds back the follower's next read of the event log through `proxy`, once
/// its first, which waits for an event, has reached the kernel.
pub(crate) async fn hold_next_page(proxy: &RecordingProxy) -> Held {
    following(proxy).await;
    proxy.hold("/events")
}

/// Answers the read of the event log that `page` holds back as `kernel` does
/// once it has deleted the events after the follower's position, and returns
/// the position the follower goes on from.
pub(crate) async fn answer_deleted(page: &Held, kernel: &Client) -> EventPosition {
    let log = kernel.read_events(&EventQuery::default()).await;
    let position = log.expect("the kernel's log").position;
    page.refuse(json!({
        "type": "about:blank", "title": "Gone", "status": 410, "code": "position_expired",
        "detail": "events after the position are deleted", "position": position,
    }));
    position
}

/// A follower of a second instance on the database of `instance`, which
/// reads each event the first does.
pub(crate) async fn second_follower(instance: &Instance) -> Background {
    follower(instance, provatia_kernel_testing::kernel_url()).await
}

/// A follower of a second instance on the database of `instance`, whose
/// first read of the event log waits until [`LateFollower::read`], so that
/// it reads the events that the first instance has applied by then.
pub(crate) struct LateFollower {
    proxy: RecordingProxy,
    first_read: Held,
    _follower: Background,
}

impl LateFollower {
    /// Starts the follower, and returns once its first read waits.
    pub(crate) async fn start(instance: &Instance) -> Self {
        let proxy = RecordingProxy::start().await;
        let first_read = proxy.hold("/events");
        let follower = follower(instance, proxy.url().clone()).await;
        first_read.arrived().await;
        Self {
            proxy,
            first_read,
            _follower: follower,
        }
    }

    /// Lets the first read go on, and returns once the follower has applied
    /// what it returned, or found it applied, and reads again.
    pub(crate) async fn read(&self) {
        self.first_read.release();
        // From the release to the next read took 0.1 to 3.1 s in 20 runs of
        // the two tests that use it, on a laptop.
        within(Duration::from_secs(10), async || {
            let reads = self.proxy.recorded();
            reads
                .iter()
                .filter(|read| read.path == "/v1/events")
                .count()
                > 1
        })
        .await;
    }
}

/// A follower of a second instance on the database of `instance`, which
/// reads the event log of the kernel at `kernel_url`.
async fn follower(instance: &Instance, kernel_url: Url) -> Background {
    Background::start(follow_every_organization(Following {
        database: Database::open(instance.database.pool.clone())
            .await
            .expect("the outbox of a second instance"),
        kernel: kernel_at(kernel_url.as_str()),
        descriptions: Arc::default(),
        numberings: Arc::default(),
        lags: Lags::default(),
    }))
}

/// The answer to `request` of `instance`, whose one examination `change`, a
/// statement, changes after the request has read it. The statement stands for
/// another request, which none can be timed to follow a read.
pub(crate) async fn overtaken_by(
    instance: &Instance,
    change: &'static str,
    request: impl Future<Output = Answer>,
) -> Answer {
    let pool = &instance.database.pool;
    let mut changing = pool.begin().await.expect("a transaction");
    sqlx::query(change)
        .execute(&mut *changing)
        .await
        .expect("the examination changed");
    let commit = async {
        wait_for_locks(pool, 1).await;
        changing.commit().await.expect("the change commits");
    };
    let (answer, ()) = tokio::join!(request, commit);
    answer
}

/// Makes a request twice with `send`, so that the second overtakes the first
/// in the kernel behind `proxy`, where the path of each ends in `path_end`:
/// the kernel carries out the second, and refuses the first, which is answered
/// before the kernel's answer to the second arrives.
pub(crate) async fn refuse_the_overtaken(
    proxy: &RecordingProxy,
    path_end: &str,
    send: impl AsyncFn() -> Answer,
) {
    let overtaken = proxy.hold_change(path_end);
    let answered = Notify::new();
    let first = async {
        let refused = send().await;
        answered.notify_one();
        refused
    };
    let second = async {
        overtaken.arrived().await;
        let answer = proxy.hold_answer(path_end);
        let (carried_out, ()) = tokio::join!(send(), async {
            answer.arrived().await;
            overtaken.refuse_once(json!({
                "type": "about:blank", "title": "Forbidden", "status": 403,
                "code": "missing_scope", "detail": "the credential lacks the scope",
            }));
            answered.notified().await;
            answer.release();
        });
        carried_out
    };
    let (refused, carried_out) = tokio::join!(first, second);
    assert!(!refused.status().is_success(), "{}", refused.text());
    assert!(carried_out.status().is_success(), "{}", carried_out.text());
}

/// Returns once `done` holds, which it must within `deadline`.
pub(crate) async fn within<F: Future<Output = bool>>(
    deadline: Duration,
    mut done: impl FnMut() -> F,
) {
    let started = Instant::now();
    while !done().await {
        assert!(started.elapsed() < deadline, "not done within {deadline:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What a command wrote to its standard output and its standard error.
pub(crate) fn written(output: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}
