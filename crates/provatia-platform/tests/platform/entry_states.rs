//! The states of an entry that an invigilator changes: refused while it
//! waits, withdrawn, and reinstated, on an examination published without a
//! kernel.

use std::time::{Duration, Instant};

use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::closing;
use provatia_platform::id::{EntryId, ExaminationId, OrganizationId};
use provatia_platform::results::ranks;
use provatia_service_testing::database_now;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::waiting::told_of;
use crate::instance::{Answer, Instance, SendChecked, wait_for_locks};
use crate::support::{KERNEL, published_entries, rank_by_scores};

/// A published examination of one entry, with its access code and an
/// invigilator's staff session.
pub(crate) struct Room {
    pub(crate) instance: Instance,
    pub(crate) organization: OrganizationId,
    pub(crate) examination: ExaminationId,
    pub(crate) entry: EntryId,
    code: String,
    pub(crate) session: String,
}

impl Room {
    pub(crate) async fn new() -> Self {
        let (instance, organization, examination, mut entries) = published_entries(KERNEL, 1).await;
        let session = instance
            .staff_session(organization, "rina@example.org", &[Role::Invigilator])
            .await;
        let (entry, code) = entries.remove(0);
        Self {
            instance,
            organization,
            examination,
            entry,
            code,
            session,
        }
    }

    /// The path of `action` on the entry.
    pub(crate) fn path(&self, action: &str) -> String {
        format!(
            "/v1/examinations/{}/entries/{}/{action}",
            self.examination, self.entry
        )
    }

    /// Changes what the database holds by `statement`.
    async fn change(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.instance.database.pool)
            .await
            .expect("the change");
    }

    /// The answer to the invigilator's `action` on the entry.
    pub(crate) async fn act(&self, action: &str) -> Answer {
        self.instance
            .post(&self.path(action), &self.session, None)
            .await
    }

    /// The answer to entering the access code.
    pub(crate) async fn enter(&self) -> Answer {
        self.instance.enter(&self.code).await
    }

    /// The entry token of the access code, entered.
    async fn waits(&self) -> String {
        let entered = self.enter().await;
        assert_eq!(entered.status(), StatusCode::CREATED);
        entered.json::<Value>()["entry_token"]
            .as_str()
            .expect("an entry token")
            .to_owned()
    }

    /// The answer to following the entry with `token` and `query`.
    async fn follow(&self, token: &str, query: &str) -> Answer {
        self.instance
            .request(Method::GET, &format!("/v1/entry{query}"))
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .send_checked()
            .await
    }

    /// Makes the entry one admitted to an attempt, completed when
    /// `completed`. An attempt is made in a kernel, which this suite runs
    /// without.
    pub(crate) async fn admitted(&self, completed: bool) {
        for (statement, value) in [
            (
                "INSERT INTO entry_attempts
                     (organization_id, attempt_id, entry_id, started_at, completed_at)
                 SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hw', entry_id, now(), CASE WHEN $1 THEN now() END
                 FROM entries",
                completed,
            ),
            (
                "UPDATE entries SET attempt_id = 'att_01m92pkxv0e2gsdxbq5m1vj0hw',
                        state = CASE WHEN $1 THEN 'completed' ELSE 'admitted' END",
                completed,
            ),
        ] {
            sqlx::query(statement)
                .bind(value)
                .execute(&self.instance.database.pool)
                .await
                .expect("the entry admitted");
        }
    }

    /// The audit records of `action` and the events of the type `kind`, each
    /// with the resource and the state it left.
    async fn recorded(&self, action: &str, kind: &str) -> (i64, Vec<String>) {
        let pool = &self.instance.database.pool;
        let audited = sqlx::query_scalar(
            "SELECT count(*) FROM audit_records WHERE action = $1 AND resource = $2",
        )
        .bind(action)
        .bind(self.entry.to_string())
        .fetch_one(pool)
        .await
        .expect("the audit records");
        let states = sqlx::query_scalar("SELECT state->>'state' FROM events WHERE type = $1")
            .bind(kind)
            .fetch_all(pool)
            .await
            .expect("the events");
        (audited, states)
    }
}

/// What an entry token of the entry of a [`Room`] reads once it ended by a
/// refusal or a withdrawal, before the end of admission: nothing of the
/// candidate.
fn told_refused() -> Value {
    json!({
        "ended": "refused",
        "admission_closed": false,
        "candidates_read": "score",
        "safe_exam_browser": false,
        "organization_name": "Northfield",
        "interface_languages": [],
    })
}

/// platform/admission#Identity not confirmed
/// platform/admission#Refused before any attempt
#[tokio::test]
async fn a_refused_entry_is_reported_to_the_request_that_waits_and_enters_again() {
    let room = Room::new().await;
    let token = room.waits().await;

    let (reported, refused) = told_of(
        &room.instance.database.pool,
        room.follow(&token, "?seen=waiting&wait=30"),
        room.act("refusal"),
    )
    .await;

    assert_eq!(refused.status(), StatusCode::OK);
    assert_eq!(refused.json::<Value>()["state"], "refused");
    assert_eq!(reported.status(), StatusCode::OK);
    assert_eq!(reported.json::<Value>(), told_refused());
    assert_eq!(
        room.recorded("entry.refuse", "entry.refused").await,
        (1, vec!["refused".to_owned()])
    );
    let again = room.waits().await;
    assert_eq!(
        room.follow(&again, "").await.json::<Value>()["state"],
        "waiting"
    );
}

/// The entry token that a later access code replaced says that alone, and
/// nothing of the refusal that ended the later one.
///
/// platform/admission#Refused while the page asks nothing
/// platform/admission#Code entered on another device while the page asks nothing
/// platform/admission#Code entered again while waiting
#[tokio::test]
async fn a_refusal_that_no_request_waited_for_is_told_to_the_next_without_the_candidates_name() {
    let room = Room::new().await;
    let replaced = room.waits().await;
    let token = room.waits().await;
    assert_eq!(room.act("refusal").await.status(), StatusCode::OK);

    for query in ["", "?seen=waiting&wait=30"] {
        let told = room.follow(&token, query).await;

        assert_eq!(told.status(), StatusCode::OK, "{query}: {}", told.text());
        assert_eq!(told.json::<Value>(), told_refused(), "{query}");
    }
    let mut told = told_refused();
    told["ended"] = json!("replaced");
    assert_eq!(room.follow(&replaced, "").await.json::<Value>(), told);
    sqlx::query("UPDATE entry_tokens SET expires_at = now()")
        .execute(&room.instance.database.pool)
        .await
        .expect("the tokens issued 12 hours earlier");
    assert_eq!(
        room.follow(&token, "").await.status(),
        StatusCode::UNAUTHORIZED
    );
}

/// An entry token that ended is told so in any browser: the check of Safe
/// Exam Browser would suspend the attempt that the candidate may take by
/// then (`specs/platform/safe-exam-browser` "Requests of an entry checked").
#[tokio::test]
async fn an_entry_token_that_ended_is_told_so_outside_safe_exam_browser() {
    let room = Room::new().await;
    let refused = room.waits().await;
    room.act("refusal").await;
    let waiting = room.waits().await;
    sqlx::query(
        "UPDATE examinations
         SET safe_exam_browser = true, browser_exam_keys = ARRAY[repeat('0', 64)]",
    )
    .execute(&room.instance.database.pool)
    .await
    .expect("the examination is taken in Safe Exam Browser");

    let told = room.follow(&refused, "").await;

    assert_eq!(told.status(), StatusCode::OK, "{}", told.text());
    let told: Value = told.json();
    assert_eq!(told["ended"], "refused");
    assert_eq!(told["safe_exam_browser"], true);
    assert_eq!(
        room.follow(&waiting, "").await.status(),
        StatusCode::FORBIDDEN
    );
}

/// platform/admission#Entry not waiting
#[tokio::test]
async fn an_entry_that_is_not_waiting_is_neither_admitted_nor_refused() {
    let room = Room::new().await;
    let administrator = room
        .instance
        .staff_session(
            room.organization,
            "dewi@example.org",
            &[Role::Administrator],
        )
        .await;
    let issued: Value = room
        .instance
        .platform_credential(&administrator, &["admission:write"])
        .await;
    let secret = issued["secret"].as_str().expect("a secret");
    for action in ["admission", "refusal"] {
        let refused = room
            .instance
            .request(Method::POST, &room.path(action))
            .bearer_auth(secret)
            .send_checked()
            .await;
        assert_eq!(refused.conflict(), "entry_not_waiting", "{action}");
    }
    assert_eq!(
        room.recorded("entry.refuse", "entry.refused").await,
        (0, Vec::new())
    );
}

#[tokio::test]
async fn a_refused_entry_returns_to_the_state_its_attempts_give_it() {
    for (completed, state) in [(false, "admitted"), (true, "completed")] {
        let room = Room::new().await;
        room.admitted(completed).await;
        // Publishing with another attempt limit asks a kernel, which this suite runs without.
        sqlx::query("UPDATE examinations SET attempt_limit = 2")
            .execute(&room.instance.database.pool)
            .await
            .expect("the limit");
        room.waits().await;

        let refused = room.act("refusal").await;

        assert_eq!(refused.json::<Value>()["state"], state);
    }
}

/// platform/admission#Admitted after a refusal
/// platform/invigilation#Candidate refused at the door
/// platform/invigilation#Candidate refused and then admitted
#[tokio::test]
async fn the_report_and_the_record_tell_a_refusal_and_whether_the_candidate_came_back() {
    for (comes_back, state) in [(false, "refused"), (true, "completed")] {
        let room = Room::new().await;
        room.waits().await;
        assert_eq!(room.act("refusal").await.status(), StatusCode::OK);
        if comes_back {
            room.waits().await;
            let admitted = room.act("admission").await;
            assert_eq!(admitted.json::<Value>()["state"], "admitted");
            let record = room
                .instance
                .read(&room.path("record"), &room.session)
                .await;
            let recorded: Vec<&Value> = record["happenings"]
                .as_array()
                .expect("the happenings")
                .iter()
                .map(|happening| &happening["type"])
                .collect();
            assert_eq!(
                recorded,
                [
                    "entry.waiting",
                    "entry.refused",
                    "entry.waiting",
                    "entry.admitted"
                ]
            );
            room.admitted(true).await;
        }
        sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
            .execute(&room.instance.database.pool)
            .await
            .expect("the examination closed");

        let path = format!("/v1/examinations/{}/report", room.examination);
        let report = room.instance.read(&path, &room.session).await;

        assert_eq!(report["attendance"].as_array().map(Vec::len), Some(1));
        assert_eq!(report["attendance"][0]["state"], state);
        assert_eq!(report["happenings"].as_array().map(Vec::len), Some(1));
        let refusal = &report["happenings"][0];
        assert_eq!(refusal["type"], "entry.refused");
        assert_eq!(refusal["entry"], room.entry.to_string());
        assert!(
            refusal["actor"]
                .as_str()
                .is_some_and(|actor| actor.starts_with("stf_"))
        );
    }
}

/// platform/entries#Candidate who will not sit
#[tokio::test]
async fn a_withdrawn_entry_is_listed_so_and_its_access_code_is_refused_as_withdrawn() {
    let room = Room::new().await;

    let withdrawn = room.act("withdrawal").await;
    let repeated = room.act("withdrawal").await;

    assert_eq!(withdrawn.status(), StatusCode::OK);
    assert_eq!(withdrawn.json::<Value>()["state"], "withdrawn");
    assert_eq!(repeated.status(), StatusCode::OK);
    let read = async |path: &str| -> Value {
        room.instance
            .get(
                &format!("/v1/examinations/{}/{path}", room.examination),
                &room.session,
            )
            .await
            .json()
    };
    let listed = read("entries?state=withdrawn").await;
    assert_eq!(listed["data"][0]["id"], room.entry.to_string());
    assert_eq!(read("access-codes").await, json!({ "data": [] }));
    assert_eq!(room.enter().await.conflict(), "entry_withdrawn");
    assert_eq!(
        room.recorded("entry.withdraw", "entry.withdrawn").await,
        (1, vec!["withdrawn".to_owned()])
    );
}

/// An entry token that reads the entry after the end of admission ends with
/// the withdrawal too (`specs/platform/entries` "Withdrawing an entry").
#[tokio::test]
async fn a_withdrawal_ends_the_entry_token_that_reads_the_entry() {
    let room = Room::new().await;
    room.admitted(true).await;
    // Time ends the admission: through the API, the worker would ask the absent kernel to close.
    sqlx::query(
        "UPDATE examinations SET opens_at = opens_at - interval '65 minutes',
                                 closes_at = closes_at - interval '65 minutes'",
    )
    .execute(&room.instance.database.pool)
    .await
    .expect("the admission ended");
    let reading = room.waits().await;
    assert_eq!(room.follow(&reading, "").await.status(), StatusCode::OK);

    let withdrawn = room.act("withdrawal").await;

    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    let told: Value = room.follow(&reading, "").await.json();
    assert_eq!(told["ended"], "completed");
}

/// A draft like the only examination of the database of `pool`, of the version
/// `version` of its test: through the API, the kernel would be asked for it.
pub(crate) async fn make_up(pool: &PgPool, version: i32) -> ExaminationId {
    let drawn: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO examinations
         SELECT (jsonb_populate_record(NULL::examinations, to_jsonb(made) || jsonb_build_object(
                     'examination_id', gen_random_uuid(), 'title', 'TKA susulan',
                     'state', 'draft', 'delivery_id', NULL, 'test_version', $1))).*
         FROM examinations AS made
         RETURNING examination_id",
    )
    .bind(version)
    .fetch_one(pool)
    .await
    .expect("the make-up examination");
    drawn.into()
}

/// platform/entries#Other test that cannot be read
#[tokio::test]
async fn an_entry_stays_where_the_test_it_would_move_to_cannot_be_read() {
    let room = Room::new().await;
    room.change(r#"UPDATE entries SET additional_seconds = '{"P1": 1800}'"#)
        .await;
    let other = make_up(&room.instance.database.pool, 2).await;

    let moved = room
        .instance
        .post(
            &room.path("move"),
            &room.session,
            &json!({
                "examination": other,
                "reason": "Taken ill, 09:20",
                "attempt": null,
                "attempt_open": false,
            }),
        )
        .await;

    assert_eq!(moved.status(), StatusCode::SERVICE_UNAVAILABLE);
    let entries: Vec<(uuid::Uuid, bool)> =
        sqlx::query_as("SELECT entry_id, state = 'withdrawn' FROM entries")
            .fetch_all(&room.instance.database.pool)
            .await
            .expect("the entries");
    assert_eq!(entries, [(room.entry.uuid(), false)]);
}

/// A move withdraws its entry as a withdrawal does, the entry token that reads
/// the entry included (`specs/platform/entries` "Moving an entry to another
/// examination").
#[tokio::test]
async fn a_move_ends_the_entry_token_that_reads_the_entry() {
    let room = Room::new().await;
    room.admitted(true).await;
    // Time ends the admission.
    room.change(
        "UPDATE examinations SET opens_at = opens_at - interval '65 minutes',
                                 closes_at = closes_at - interval '65 minutes'",
    )
    .await;
    let make_up = make_up(&room.instance.database.pool, 1).await;
    let reading = room.waits().await;
    assert_eq!(room.follow(&reading, "").await.status(), StatusCode::OK);

    let moved = room
        .instance
        .post(
            &room.path("move"),
            &room.session,
            &json!({
                "examination": make_up,
                "reason": "Taken ill, 09:20",
                "attempt": "att_01m92pkxv0e2gsdxbq5m1vj0hw",
                "attempt_open": false,
            }),
        )
        .await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    let told: Value = room.follow(&reading, "").await.json();
    assert_eq!(told["ended"], "completed");
}

/// The entry that the move added goes with its examination.
#[tokio::test]
async fn an_entry_reinstated_after_a_move_is_in_no_other_examination() {
    let room = Room::new().await;
    let make_up = make_up(&room.instance.database.pool, 1).await;
    let request = json!({
        "examination": make_up,
        "reason": "Taken ill, 09:20",
        "attempt": null,
        "attempt_open": false,
    });
    let path = room.path("move");
    let moved = room.instance.post(&path, &room.session, &request).await;
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    room.change("DELETE FROM examinations WHERE state = 'draft'")
        .await;

    let reinstated = room.act("reinstatement").await;

    assert_eq!(reinstated.status(), StatusCode::OK, "{}", reinstated.text());
    room.change("UPDATE examinations SET state = 'closed', closed_at = now()")
        .await;
    let report = format!("/v1/examinations/{}/report", room.examination);
    let report = room.instance.read(&report, &room.session).await;
    assert_eq!(report["attendance"][0]["state"], "absent");
    assert_eq!(report["attendance"][0].get("moved_to"), None, "{report}");
}

/// platform/access#Move that ends an attempt
#[tokio::test]
async fn a_credential_ends_no_attempt_by_a_move_unless_it_invigilates_too() {
    let room = Room::new().await;
    room.admitted(false).await;
    let make_up = make_up(&room.instance.database.pool, 1).await;
    let administrator = room
        .instance
        .staff_session(
            room.organization,
            "dewi@example.org",
            &[Role::Administrator],
        )
        .await;
    let move_with = async |scopes: &[&str]| {
        let issued = room
            .instance
            .platform_credential(&administrator, scopes)
            .await;
        room.instance
            .request(Method::POST, &room.path("move"))
            .bearer_auth(issued["secret"].as_str().expect("a secret"))
            .json(&json!({
                "examination": make_up,
                "reason": "Taken ill, 09:20",
                "attempt": "att_01m92pkxv0e2gsdxbq5m1vj0hw",
                "attempt_open": true,
            }))
            .send_checked()
            .await
    };

    let refused = move_with(&["entries:write"]).await;
    let recorded = room.recorded("entry.move", "entry.withdrawn").await;
    let moved = move_with(&["entries:write", "invigilation:write"]).await;

    let refused = refused.json_with(StatusCode::FORBIDDEN);
    assert_eq!(refused["code"], "missing_scope");
    let detail = refused["detail"].as_str().expect("a detail");
    assert!(detail.contains("invigilation:write"), "{detail}");
    assert_eq!(recorded, (0, Vec::new()));
    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
}

/// platform/entries#Withdrawn by mistake
#[tokio::test]
async fn a_reinstated_entry_is_absent_and_its_access_code_is_accepted_again() {
    for refused_before in [false, true] {
        let room = Room::new().await;
        if refused_before {
            room.waits().await;
            room.act("refusal").await;
        }
        room.act("withdrawal").await;
        let while_withdrawn = room.enter().await;

        let reinstated = room.act("reinstatement").await;
        let repeated = room.act("reinstatement").await;

        assert_eq!(while_withdrawn.conflict(), "entry_withdrawn");
        assert_eq!(reinstated.status(), StatusCode::OK);
        assert_eq!(reinstated.json::<Value>()["state"], "absent");
        assert_eq!(repeated.json::<Value>()["state"], "absent");
        assert_eq!(
            room.recorded("entry.reinstate", "entry.reinstated").await,
            (1, vec!["absent".to_owned()])
        );
        assert_eq!(room.enter().await.status(), StatusCode::CREATED);
    }
}

/// platform/entries#Reinstated after an attempt
#[tokio::test]
async fn an_entry_reinstated_after_an_attempt_is_completed_and_keeps_it() {
    let room = Room::new().await;
    room.admitted(true).await;
    room.act("withdrawal").await;

    let reinstated: Value = room.act("reinstatement").await.json();

    assert_eq!(reinstated["state"], "completed");
    assert_eq!(reinstated["attempt"], "att_01m92pkxv0e2gsdxbq5m1vj0hw");
    assert_eq!(reinstated["attempt_count"], 1);
}

/// platform/entries#Published meanwhile
#[tokio::test]
async fn an_entry_of_a_published_examination_is_not_deleted() {
    let room = Room::new().await;

    let refused = room
        .instance
        .delete(
            &format!(
                "/v1/examinations/{}/entries/{}",
                room.examination, room.entry
            ),
            &room.session,
        )
        .await;

    assert_eq!(refused.conflict(), "examination_published");
    assert_eq!(room.enter().await.status(), StatusCode::CREATED);
}

/// platform/entries#Entry waiting
#[tokio::test]
async fn a_waiting_entry_is_withdrawn_only_once_it_is_refused() {
    let room = Room::new().await;
    room.waits().await;

    let waiting = room.act("withdrawal").await;
    room.act("refusal").await;
    let refused = room.act("withdrawal").await;

    assert_eq!(waiting.conflict(), "entry_waiting");
    assert_eq!(refused.status(), StatusCode::OK);
}

/// platform/entries#Attempt in progress
#[tokio::test]
async fn an_entry_whose_attempt_is_open_is_not_withdrawn() {
    let room = Room::new().await;
    room.admitted(false).await;

    let admitted = room.act("withdrawal").await;
    room.waits().await;
    let waiting = room.act("withdrawal").await;

    assert_eq!(admitted.conflict(), "attempt_open");
    assert_eq!(waiting.conflict(), "attempt_open");
    assert_eq!(
        room.recorded("entry.withdraw", "entry.withdrawn").await,
        (0, Vec::new())
    );
}

/// Records an attempt of the entry of `room`, admitted, as its candidate's
/// start does, while `request` waits for the entry the start locks, and
/// returns what `request` answers then. A start asks a kernel, which this
/// suite runs without.
async fn while_starting<T>(room: &Room, request: impl Future<Output = T>) -> T {
    let pool = &room.instance.database.pool;
    let mut start = pool.begin().await.expect("a transaction");
    for statement in [
        "UPDATE entries SET attempt_id = 'att_01m92pkxv0e2gsdxbq5m1vj0hw'",
        "INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
         SELECT organization_id, attempt_id, entry_id, now() FROM entries",
    ] {
        sqlx::query(statement)
            .execute(&mut *start)
            .await
            .expect("the attempt recorded");
    }
    let started = async {
        wait_for_locks(pool, 1).await;
        start.commit().await.expect("the start");
    };
    tokio::join!(request, started).0
}

/// platform/entries#Withdrawing an entry
#[tokio::test]
async fn an_entry_whose_candidate_starts_as_it_is_withdrawn_is_not_withdrawn() {
    let room = Room::new().await;
    room.waits().await;
    assert_eq!(room.act("admission").await.status(), StatusCode::OK);

    let refused = while_starting(&room, room.act("withdrawal")).await;

    assert_eq!(refused.conflict(), "attempt_open");
}

/// platform/admission#Waiting for admission
#[tokio::test]
async fn a_withdrawal_answers_the_request_that_follows_the_entry() {
    let room = Room::new().await;
    let token = room.waits().await;
    assert_eq!(room.act("admission").await.status(), StatusCode::OK);

    let (followed, _) = told_of(
        &room.instance.database.pool,
        room.follow(&token, "?seen=admitted&wait=30"),
        room.act("withdrawal"),
    )
    .await;

    assert_eq!(followed.status(), StatusCode::OK, "{}", followed.text());
    assert_eq!(followed.json::<Value>(), told_refused());
}

/// platform/admission#Close during the wait
#[tokio::test]
async fn a_close_wakes_the_browser_of_an_absent_entry_that_entered_after_the_admission() {
    let room = Room::new().await;
    // Time ends the admission: through the API, the worker would ask the absent kernel to close.
    sqlx::query(
        "UPDATE examinations SET opens_at = opens_at - interval '65 minutes',
                                 closes_at = closes_at - interval '65 minutes'",
    )
    .execute(&room.instance.database.pool)
    .await
    .expect("the admission ended");
    room.waits().await;
    let mut transaction = organization_transaction(&room.instance.database.pool, room.organization)
        .await
        .expect("a transaction");

    let closed = closing::record(&mut transaction, room.organization, room.examination)
        .await
        .expect("the close")
        .expect("the examination closed");

    assert_eq!(closed.entries, [room.entry]);
}

/// The entry made an attempt before, which its candidate ended, and waits in
/// a second browser when `waits_elsewhere`.
///
/// platform/admission#Close before the end of the attempt is learnt
#[tokio::test]
async fn a_close_does_not_answer_the_request_that_waits_for_the_end_of_an_open_attempt() {
    for waits_elsewhere in [false, true] {
        let room = Room::new().await;
        let pool = &room.instance.database.pool;
        let token = room.waits().await;
        assert_eq!(room.act("admission").await.status(), StatusCode::OK);
        room.admitted(false).await;
        sqlx::query(
            "INSERT INTO entry_attempts
                 (organization_id, attempt_id, entry_id, started_at, completed_at, attempt_end)
             SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj0hx', entry_id,
                    now() - interval '1 hour', now() - interval '1 minute', 'ended'
             FROM entries",
        )
        .execute(pool)
        .await
        .expect("the earlier attempt");
        let elsewhere = if waits_elsewhere {
            Some(room.waits().await)
        } else {
            None
        };
        let mut transaction = organization_transaction(pool, room.organization)
            .await
            .expect("a transaction");
        closing::record(&mut transaction, room.organization, room.examination)
            .await
            .expect("the close")
            .expect("the examination closed");
        transaction.commit().await.expect("the close");

        let asked = Instant::now();
        let read: Value = room.follow(&token, "?seen=admitted&wait=2").await.json();

        assert!(asked.elapsed() >= Duration::from_secs(2), "{read}");
        assert_eq!(read["state"], "admitted");
        assert_eq!(read["attempt_open"], true);
        assert_eq!(read["examination_state"], "closed");
        assert_eq!(read["attempt_end"], Value::Null);
        if let Some(elsewhere) = elsewhere {
            let read: Value = room.follow(&elsewhere, "").await.json();
            assert_eq!(read["ended"], "completed");
            assert_eq!(read["attempt_end"], Value::Null, "the earlier attempt's");
        }
    }
}

/// platform/examinations#End of admission
#[tokio::test]
async fn an_attempt_that_starts_as_the_examination_closes_keeps_its_entry_admitted() {
    let room = Room::new().await;
    room.waits().await;
    assert_eq!(room.act("admission").await.status(), StatusCode::OK);
    let closing = async {
        let pool = &room.instance.database.pool;
        let mut transaction = organization_transaction(pool, room.organization)
            .await
            .expect("a transaction");
        closing::record(&mut transaction, room.organization, room.examination)
            .await
            .expect("the close");
        transaction.commit().await.expect("the close");
    };

    while_starting(&room, closing).await;

    let state: String = sqlx::query_scalar("SELECT state FROM entries")
        .fetch_one(&room.instance.database.pool)
        .await
        .expect("the entry");
    assert_eq!(state, "admitted");
}

/// An entry that was never admitted has no attempt to intervene in, which
/// the kernel is not asked to find out.
#[tokio::test]
async fn an_entry_without_an_open_attempt_is_not_intervened_in() {
    let room = Room::new().await;

    let reason = json!({ "reason": "A second telephone" });
    for (action, body) in [
        ("suspension", None),
        ("resumption", None),
        ("termination", Some(&reason)),
    ] {
        let refused = room
            .instance
            .post(&room.path(action), &room.session, body)
            .await;
        assert_eq!(refused.conflict(), "no_open_attempt", "{action}");
    }
    let (audited, _) = room.recorded("attempt.suspend", "attempt.suspended").await;
    assert_eq!(audited, 0);
}

/// platform/entries#Entry admitted before its start
#[tokio::test]
async fn an_admitted_entry_whose_candidate_has_not_started_is_withdrawn_and_starts_nothing() {
    let room = Room::new().await;
    let token = room.waits().await;
    assert_eq!(room.act("admission").await.status(), StatusCode::OK);

    let withdrawn = room.act("withdrawal").await;

    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    assert_eq!(withdrawn.json::<Value>()["state"], "withdrawn");
    let start = room
        .instance
        .request(Method::POST, "/v1/entry/attempts")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send_checked()
        .await;
    assert_eq!(start.status(), StatusCode::UNAUTHORIZED);
    let told: Value = room.follow(&token, "").await.json();
    assert_eq!(told, told_refused());
    assert_eq!(room.enter().await.conflict(), "entry_withdrawn");
}

/// The entries are numbered from the highest score down: the first is
/// withdrawn, an invigilator terminated the attempt of the second, a score from
/// elsewhere of the third is on its way to the kernel, a move that was undone
/// completed the attempt of the fourth, and the last two, which ended as any
/// attempt does, have one score in two floats.
///
/// platform/ranks#Withdrawn entry left out
/// platform/ranks#Entry terminated for misconduct
/// platform/ranks#One score computed in two ways
#[tokio::test]
async fn an_entry_withdrawn_terminated_or_awaiting_a_score_has_no_rank_and_one_a_move_completed_has()
 {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 6).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let pool = &instance.database.pool;
    let scores = [430.0, 420.0, 415.0, 410.0, 4.2, 4.199_999_999_999_999];
    rank_by_scores(pool, &entries, &scores).await;
    sqlx::query("UPDATE entries SET outcomes_due_at = now() WHERE entry_id = $1")
        .bind(entries[2].0.uuid())
        .execute(pool)
        .await
        .expect("the score is due");
    for ((entry, _), cause) in [(&entries[1], None), (&entries[3], Some("move"))] {
        sqlx::query(
            "INSERT INTO interventions
                 (organization_id, intervention_id, entry_id, attempt_id, kind, cause, actor,
                  actor_id, stated_reason, kernel_key, asked_at, recorded_at)
             SELECT organization_id, gen_random_uuid(), entry_id, attempt_id, 'termination', $2,
                    'staff_member', gen_random_uuid(),
                    CASE WHEN $2 IS NULL THEN 'A second telephone' END, entry_id::text, now(), now()
             FROM entries WHERE entry_id = $1",
        )
        .bind(entry.uuid())
        .bind(cause)
        .execute(pool)
        .await
        .expect("the attempt completed");
    }

    let path = format!(
        "/v1/examinations/{examination}/entries/{}/withdrawal",
        entries[0].0
    );
    let withdrawn = instance.post(&path, &session, None).await;

    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    ranks::compute_due(
        pool,
        organization,
        database_now(pool).await + time::Duration::minutes(1),
    )
    .await
    .expect("the ranks are computed");
    let ranked: Vec<(uuid::Uuid, i32, bool)> =
        sqlx::query_as("SELECT entry_id, rank, within_cut FROM entry_ranks")
            .fetch_all(pool)
            .await
            .expect("the ranks");
    let rank_of = |(entry, _): &(EntryId, String)| {
        ranked
            .iter()
            .find(|(ranked, ..)| *ranked == entry.uuid())
            .map(|(_, rank, within)| (*rank, *within))
    };
    assert_eq!(
        entries.iter().map(rank_of).collect::<Vec<_>>(),
        [
            None,
            None,
            None,
            Some((1, true)),
            Some((2, false)),
            Some((2, false))
        ]
    );
    let counted: i32 = sqlx::query_scalar("SELECT ranked FROM rankings")
        .fetch_one(pool)
        .await
        .expect("the number ranked");
    assert_eq!(counted, 3);
}

/// platform/ranks#Changes in a short time
#[tokio::test]
async fn changes_in_a_short_time_are_ranked_together_15_seconds_after_the_last_computation() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 4).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let pool = &instance.database.pool;
    rank_by_scores(pool, &entries, &[430.0, 420.0, 410.0, 400.0]).await;
    let withdraw = async |position: usize| {
        let entry = entries[position].0;
        let path = format!("/v1/examinations/{examination}/entries/{entry}/withdrawal");
        let withdrawn = instance.post(&path, &session, None).await;
        assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());
    };
    // How many entries are ranked, and when that was computed, once what is
    // due at `now` is.
    let computed = async |now: OffsetDateTime| -> (i32, OffsetDateTime) {
        ranks::compute_due(pool, organization, now)
            .await
            .expect("the ranks are computed");
        sqlx::query_as("SELECT ranked, computed_at FROM rankings")
            .fetch_one(pool)
            .await
            .expect("the ranks")
    };
    withdraw(0).await;
    let (ranked, last) = computed(database_now(pool).await).await;
    assert_eq!(ranked, 3);

    withdraw(1).await;
    withdraw(2).await;

    let before = computed(last + time::Duration::milliseconds(14_900)).await;
    assert_eq!(before, (3, last));
    let (ranked, next) = computed(last + time::Duration::seconds(15)).await;
    assert_eq!(ranked, 1);
    let again = computed(next + time::Duration::minutes(1)).await;
    assert_eq!(again, (1, next));
}

/// The erasure ends after the entry was read and before the intervention is
/// stored.
///
/// platform/candidates#Requests at the moment of an erasure
#[tokio::test]
async fn an_intervention_in_an_entry_erased_meanwhile_is_refused_as_in_no_entry() {
    let room = Room::new().await;
    room.admitted(false).await;
    let pool = &room.instance.database.pool;
    let mut erasure = pool.begin().await.expect("a transaction");
    sqlx::query("DELETE FROM entries")
        .execute(&mut *erasure)
        .await
        .expect("the entry is erased");

    let (suspended, ()) = tokio::join!(room.act("suspension"), async {
        wait_for_locks(pool, 1).await;
        erasure.commit().await.expect("the erasure ends");
    });

    let refused = suspended.json_with(StatusCode::NOT_FOUND);
    assert_eq!(refused["code"], "not_found");
}

/// A request that waited for another about the same entry stands after it in
/// the entry's record, as it came to pass.
///
/// platform/invigilation#Reconstructing a disputed attempt
#[tokio::test]
async fn what_waited_for_another_request_is_recorded_when_it_was_done() {
    let room = Room::new().await;
    let pool = &room.instance.database.pool;
    let other: ExaminationId = sqlx::query_scalar(
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, state, context_values)
         SELECT organization_id, gen_random_uuid(), 'Planets, make-up', test_id, test_version,
                opens_at, closes_at, attempt_limit, markers, candidates_read, 'draft', '{}'
         FROM examinations RETURNING examination_id",
    )
    .fetch_one(pool)
    .await
    .expect("a make-up examination");
    room.waits().await;
    let session = room
        .instance
        .staff_session(room.organization, "dewi@example.org", &[Role::Coordinator])
        .await;
    let because = json!({ "reason": "Power cut in Lab 2" });
    let moved = json!({
        "reason": "Power cut in Lab 2",
        "examination": other,
        "attempt": null,
        "attempt_open": false,
    });

    let mut done = Vec::new();
    for (action, body, kind) in [
        ("refusal", None, "entry.refused"),
        ("withdrawal", Some(&because), "entry.withdrawn"),
        ("reinstatement", Some(&because), "entry.reinstated"),
        ("move", Some(&moved), "entry.moved"),
    ] {
        let mut earlier = pool.begin().await.expect("a transaction");
        sqlx::query("SELECT FROM entries FOR UPDATE")
            .execute(&mut *earlier)
            .await
            .expect("another request holds the entry");
        let path = room.path(action);
        let (answer, ended) = tokio::join!(room.instance.post(&path, &session, body), async {
            wait_for_locks(pool, 1).await;
            let ended = database_now(pool).await;
            earlier.commit().await.expect("the other request ends");
            ended
        });
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        done.push((kind, ended));
    }

    let record = room.instance.read(&room.path("record"), &session).await;
    let happenings = record["happenings"].as_array().expect("happenings");
    for (kind, ended) in done {
        let happening = happenings
            .iter()
            .find(|happening| happening["type"] == kind);
        let time = happening.expect(kind)["occurred_at"]
            .as_str()
            .expect("a time");
        let time = OffsetDateTime::parse(time, &Rfc3339).expect("an RFC 3339 time");
        assert!(time >= ended, "{kind} at {time}, before {ended}");
    }
}
