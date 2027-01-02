//! The refusals that several endpoints promise by one code, each asked of
//! every endpoint whose description names the code.

use std::collections::BTreeMap;

use axum::Router;
use provatia_api::MAX_DOCUMENT_BYTES;
use provatia_platform::id::{
    AttemptId, CandidateRecordId, ExaminationId, GroupId, ResponseToMarkId, SectionId,
    StaffMemberId, TestId,
};
use provatia_service_testing::LocalServer;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use sqlx::types::Uuid;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::instance::staff_operations::with_body;
use crate::instance::{Instance, SendChecked};
use crate::shared_refusals::{Operation, Secrets, body_of, departure, none, operations};
use crate::support::KERNEL;

/// The identifier of the rows a [`Stand`] adds.
const ADDED: Uuid = Uuid::from_u128(7);

/// The entry's candidate writes an attempt, whose response the staff member
/// has taken to mark, and items of the examination are rescored.
const WRITING: &str = "
    INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
        SELECT organization_id, 'att_00000000000000000000000007', entry_id, now() FROM entries;
    UPDATE entries SET attempt_id = 'att_00000000000000000000000007', state = 'admitted';
    UPDATE entry_tokens SET standing = 'admitted';
    UPDATE examinations SET rescorings_ended = 1;
    INSERT INTO responses (organization_id, response_id, examination_id, entry_id, attempt_id,
                           item_key, item_title, outcomes, reserved_by, reserved_by_id, reserved_at)
        SELECT organization_id, '00000000-0000-0000-0000-000000000007', examination_id, entry_id,
               attempt_id, 'ESSAY', 'Red planet, essay', '{SCORE}', 'staff_member',
               staff_member_id, now()
        FROM entries JOIN staff_members USING (organization_id)
        WHERE email_address = 'rina@example.org';";

/// As [`WRITING`], and the staff member has marked the response, which awaits
/// another marker.
const MARKED: &str = r#"
    INSERT INTO marks (organization_id, mark_id, response_id, examination_id, marked_by,
                       marked_by_id, outcome_values, outcome_ranges, marked_at)
        SELECT organization_id, gen_random_uuid(), response_id, examination_id, reserved_by,
               reserved_by_id, '{"SCORE": {"base": {"float": 4}}}',
               '{"SCORE": {"minimum": 0, "maximum": 5}}', now()
        FROM responses;
    UPDATE responses SET state = 'awaiting_second', reserved_by = NULL, reserved_by_id = NULL,
                         reserved_at = NULL;"#;

/// As [`WRITING`], and the response awaits adjudication.
const ADJUDICATED: &str = "
    UPDATE responses SET state = 'awaiting_adjudication', reserved_by = NULL,
                         reserved_by_id = NULL, reserved_at = NULL;";

/// As [`WRITING`], and the attempt is completed and marked, and its result
/// released.
const RELEASED: &str = "
    UPDATE entry_attempts SET completed_at = now();
    UPDATE entries SET state = 'completed', released_at = now(),
                       released_by = 'assessment_platform';
    UPDATE examinations SET candidates_read = 'score_and_responses';
    UPDATE responses SET state = 'settled';";

/// As [`WRITING`], and the attempt is completed, whose result the candidate
/// may keep or cancel.
const CHOOSING: &str = "
    UPDATE entry_attempts SET completed_at = now();
    UPDATE entries SET state = 'completed';
    UPDATE examinations SET candidates_may_cancel = true, results_released = 'at_completion';";

/// As [`WRITING`], and the examination, whose candidate may still choose, whose
/// result is released, and which issues reports, is rescored.
const RESCORED: &str = "
    UPDATE examinations SET candidates_may_cancel = true, results_released = 'at_completion',
                            score_reports = true;
    INSERT INTO rescorings (organization_id, rescoring_id, examination_id, content_id, version,
                            reason, actor, actor_id, kernel_key, asked_at, number)
        SELECT organization_id, examination_id, examination_id, 'itm_1', 2, 'Wrong key', 'staff_member',
               examination_id, 'corrected', now(), 2
        FROM examinations;";

/// The examination, which issues reports, is closed, a rescoring has changed a
/// result that its candidate cancelled, and a computation of its cohort scores
/// is at work.
const COMPUTED: &str = r#"
    UPDATE entry_attempts SET chosen = 'cancelled', cancelled_values = '{ "SCORE": 1 }',
                              numeric_outcomes = '{ "SCORE": 2 }', result_revision = 2,
                              outcomes_digest = '';
    UPDATE examinations SET state = 'closed', score_reports = true,
                            candidates_may_cancel = true,
                            cohort_scores = '[{ "method": "standardised", "source": "SCORE",
                                                "target": "SCALED", "mean": 500,
                                                "standard_deviation": 100 }]';
    INSERT INTO cohort_computations (organization_id, examination_id, due_at, started_at)
        SELECT organization_id, examination_id, now(), now() FROM examinations;
    INSERT INTO queued_work (organization_id, kind, due_at, claimed_until)
        SELECT organization_id, 'cohort_scores', now(), now() + interval '1 minute'
        FROM organizations;"#;

/// Another examination offers another version of the test, and holds an entry
/// of a candidate of its own: every entry states additional time.
const BESIDE_ANOTHER: &str = r#"
    INSERT INTO candidate_records
            (organization_id, candidate_record_id, name, reference, candidate)
        SELECT organization_id, '00000000-0000-0000-0000-000000000007', 'Budi Santoso', 'P007',
               gen_random_uuid()::text
        FROM organizations;
    INSERT INTO examinations
        SELECT (jsonb_populate_record(made, '{
                   "examination_id": "00000000-0000-0000-0000-000000000007",
                   "test_version": 2, "state": "draft", "delivery_id": null }')).*
        FROM examinations AS made;
    INSERT INTO entries (organization_id, entry_id, examination_id, candidate_record_id)
        SELECT organization_id, gen_random_uuid(), '00000000-0000-0000-0000-000000000007',
               '00000000-0000-0000-0000-000000000007'
        FROM organizations;
    UPDATE entries SET additional_seconds = '{ "P1": 600 }';"#;

/// The examination is taken in Safe Exam Browser.
const IN_SAFE_EXAM_BROWSER: &str = "
    UPDATE examinations SET safe_exam_browser = true, browser_exam_keys = ARRAY[repeat('0', 64)];";

/// The examination's score board is on.
const ON_A_BOARD: &str = "UPDATE examinations SET score_board = true;";

/// The examination is closed, and none of its results is released.
const CLOSED: &str = "UPDATE examinations SET state = 'closed';";

/// The examination is a draft.
pub(crate) const DRAFT: &str = "UPDATE examinations SET state = 'draft', delivery_id = NULL;";

/// The test and the question set the paths name were made on the platform.
pub(crate) const ASSEMBLED: &str = r#"
    INSERT INTO assemblies (organization_id, test_id, version, qti_identifier, assembly,
                            topic_identifiers)
        SELECT organization_id, 'tst_00000000000000000000000007', 1, 'ALGEBRA',
               '{ "title": "Algebra", "navigation_mode": "linear", "parts": [] }', '{}'
        FROM organizations;
    INSERT INTO question_sets (organization_id, section_id, version, qti_identifier,
                               question_set, item_versions, answer_points)
        SELECT organization_id, 'sec_00000000000000000000000007', 1, 'RATIOS',
               '{ "title": "Ratios", "items": [] }', '{}', '[]'
        FROM organizations;"#;

/// The operations that promise the problem `code`.
pub(crate) fn promising(code: &str) -> Vec<Operation> {
    let promising: Vec<_> = operations()
        .into_iter()
        .filter(|operation| operation.promises(code))
        .collect();
    assert!(!promising.is_empty(), "no operation promises {code}");
    promising
}

/// An instance with a resource of each kind the platform holds, which the
/// paths of the requests name.
pub(crate) struct Stand {
    instance: Instance,
    secrets: Secrets,
    /// The identifiers the paths name, by parameter.
    named: BTreeMap<&'static str, String>,
}

impl Stand {
    async fn new() -> Self {
        Self::on(KERNEL, &[]).await
    }

    /// As [`Self::new`], once `statements` have run.
    async fn after(statements: &[&'static str]) -> Self {
        Self::on(KERNEL, statements).await
    }

    /// As [`Self::after`], with the kernel at `kernel`.
    pub(crate) async fn on(kernel: &str, statements: &[&'static str]) -> Self {
        let (instance, secrets, examination, entry) = Secrets::with_entry(kernel).await;
        let pool = &instance.database.pool;
        sqlx::query(
            "INSERT INTO candidate_groups (organization_id, group_id, name)
             SELECT organization_id, $1, 'Year 11' FROM organizations",
        )
        .bind(ADDED)
        .execute(pool)
        .await
        .expect("a group");
        let (record, staff_member): (Uuid, Uuid) = sqlx::query_as(
            "SELECT candidate_record_id, staff_member_id
             FROM candidate_records JOIN staff_members USING (organization_id)
             WHERE email_address = 'rina@example.org'",
        )
        .fetch_one(pool)
        .await
        .expect("a candidate record and a staff member");
        let named = BTreeMap::from([
            ("examination", examination.to_string()),
            ("entry", entry.to_string()),
            ("record", CandidateRecordId::from(record).to_string()),
            (
                "staff_member",
                StaffMemberId::from(staff_member).to_string(),
            ),
            ("group", GroupId::from(ADDED).to_string()),
            ("attempt", AttemptId::from(ADDED).to_string()),
            ("section", SectionId::from(ADDED).to_string()),
            ("test", TestId::from(ADDED).to_string()),
            ("response", ResponseToMarkId::from(ADDED).to_string()),
            ("template", "upper-secondary-anthropology".to_owned()),
        ]);
        for statement in statements {
            sqlx::raw_sql(*statement)
                .execute(pool)
                .await
                .expect("the rows are changed");
        }
        Self {
            instance,
            secrets,
            named,
        }
    }

    /// A request of `operation` for the resources of the stand.
    pub(crate) fn request(&self, operation: &Operation) -> RequestBuilder {
        self.secrets
            .request(self.instance.url(), operation, |name| {
                self.named.get(name).cloned().unwrap_or_else(|| none(name))
            })
    }

    /// Fails unless each operation that promises `code` is refused with it
    /// and 409.
    async fn all_conflict(&self, code: &str) {
        let mut departures = Vec::new();
        for operation in &promising(code) {
            let mut body = body_of(operation);
            if operation.method == Method::PATCH
                && operation.template == "/v1/examinations/{examination}"
            {
                // The title of a closed examination changes.
                body = Some(json!({ "attempt_limit": 2 }));
            }
            let request = self.request(operation).header(IF_MATCH, "*");
            let answer = with_body(request, &operation.method, body.as_ref())
                .send_checked()
                .await;
            departures.extend(departure(&answer, StatusCode::CONFLICT, code, operation));
        }
        assert!(departures.is_empty(), "{departures:#?}");
    }
}

/// platform/rescoring#Corrections of a draft
#[tokio::test]
async fn every_endpoint_that_needs_a_published_examination_refuses_a_draft() {
    let stand = Stand::after(&[DRAFT]).await;
    stand.all_conflict("examination_not_published").await;
}

/// platform/examinations#Publishing a closed examination
#[tokio::test]
async fn every_endpoint_that_a_closed_examination_ends_refuses_one() {
    let stand = Stand::after(&[CLOSED]).await;
    stand.all_conflict("examination_closed").await;
}

/// platform/results#Export while a rescoring goes on
/// platform/results#Export while cohort scores are computed
/// platform/results-release#Choice while cohort scores are computed
#[tokio::test]
async fn every_endpoint_that_needs_scores_that_count_refuses_while_they_are_given_again() {
    for (code, state) in [
        ("rescoring_in_progress", RESCORED),
        ("cohort_scoring_in_progress", COMPUTED),
    ] {
        let stand = Stand::after(&[WRITING, RELEASED, state]).await;
        stand.all_conflict(code).await;
    }
}

/// platform/safe-exam-browser#Attempt continued in an ordinary browser
#[tokio::test]
async fn every_endpoint_that_takes_an_entry_token_refuses_it_from_an_ordinary_browser() {
    let stand = Stand::after(&[IN_SAFE_EXAM_BROWSER]).await;
    let mut departures = Vec::new();
    for operation in &operations() {
        if operation.secret.as_deref() != Some("entry_token") {
            continue;
        }
        let request = stand.request(operation);
        let answer = with_body(request, &operation.method, body_of(operation).as_ref())
            .send_checked()
            .await;
        departures.extend(departure(
            &answer,
            StatusCode::FORBIDDEN,
            "safe_exam_browser_required",
            operation,
        ));
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// What `operation` is sent with so that it asks the kernel, where
/// [`body_of`] does not: the state of the examination, and the body.
fn asking_the_kernel(operation: &Operation) -> (&'static [&'static str], Option<Value>) {
    let mut body = body_of(operation);
    let mut set = |member: &str, value: Value| {
        body.as_mut().expect("a body")[member] = value;
    };
    let state: &[&str] = match (operation.method.as_str(), operation.template.as_str()) {
        ("POST", "/v1/examinations/{examination}/items/{item_key}/next-adjudication") => {
            &[WRITING, ADJUDICATED]
        }
        ("PUT", "/v1/responses/{response}/own-mark") => &[WRITING, MARKED],
        (_, "/v1/entry/results" | "/v1/entry/attempts/{attempt}/candidate-session-tokens")
        | (
            "GET",
            "/v1/candidate-records/{record}/results"
            | "/v1/examinations/{examination}/results"
            | "/v1/examinations/{examination}/results/answers"
            | "/v1/examinations/{examination}/results/export",
        )
        | ("POST", "/v1/responses/{response}/corrections") => &[WRITING, RELEASED],
        (_, template) if template.starts_with("/v1/attempts/") => &[WRITING, RELEASED],
        ("GET", "/v1/entry/choice") | ("POST", "/v1/entry/attempts/{attempt}/choice") => {
            &[WRITING, CHOOSING]
        }
        ("GET", "/v1/score-boards/{examination}") => &[ON_A_BOARD],
        ("DELETE", "/v1/examinations/{examination}")
        | ("POST", "/v1/examinations/{examination}/release") => &[CLOSED],
        (
            _,
            "/v1/examinations/{examination}/publication"
            | "/v1/examinations/{examination}/safe-exam-browser-configuration",
        ) => &[DRAFT, IN_SAFE_EXAM_BROWSER],
        ("POST", "/v1/examinations")
        | ("PATCH", "/v1/examinations/{examination}/entries/{entry}") => {
            set(
                "context_values",
                json!({ "FORM": { "base": { "identifier": "A" } } }),
            );
            &[]
        }
        ("POST", "/v1/examinations/{examination}/entries") => {
            set("candidate_records", json!([CandidateRecordId::from(ADDED)]));
            set("take_along_from", json!(ExaminationId::from(ADDED)));
            &[BESIDE_ANOTHER]
        }
        ("POST", "/v1/examinations/{examination}/entries/{entry}/move") => {
            set("examination", json!(ExaminationId::from(ADDED)));
            &[BESIDE_ANOTHER]
        }
        ("POST", "/v1/examinations/{examination}/entries/import") => {
            set(
                "candidates",
                json!([{ "reference": "P001", "name": "Ani Wijaya", "outcomes": { "SKD": 398 } }]),
            );
            &[]
        }
        ("PATCH", "/v1/examinations/{examination}") => {
            set("ends_at", json!("2099-01-11T10:00:00Z"));
            &[]
        }
        _ => &[WRITING],
    };
    (state, body)
}

/// Asks each operation that promises `code` of a platform whose kernel, at
/// `kernel`, serves no request, and returns those not answered with `status`
/// and `code`.
async fn departures_without_the_kernel(
    kernel: &str,
    status: StatusCode,
    code: &str,
) -> Vec<String> {
    let mut by_state: BTreeMap<&[&str], Vec<_>> = BTreeMap::new();
    for operation in promising(code) {
        let (state, body) = asking_the_kernel(&operation);
        by_state.entry(state).or_default().push((operation, body));
    }
    let mut departures = Vec::new();
    for (state, operations) in by_state {
        let stand = Stand::on(kernel, state).await;
        for (operation, body) in operations {
            let request = stand.request(&operation).header(IF_MATCH, "*");
            let request = match operation.template.as_str() {
                "/v1/packages" => request
                    .header(CONTENT_TYPE, "application/zip")
                    .body("a package"),
                "/v1/question-files" => request.body("WEBVTT\n"),
                _ => with_body(request, &operation.method, body.as_ref()),
            };
            departures.extend(departure(
                &request.send_checked().await,
                status,
                code,
                &operation,
            ));
        }
    }
    departures
}

#[tokio::test]
async fn every_endpoint_that_asks_the_kernel_says_that_it_does_not_answer() {
    let status = StatusCode::SERVICE_UNAVAILABLE;
    let departures = departures_without_the_kernel(KERNEL, status, "kernel_unavailable").await;
    assert!(departures.is_empty(), "{departures:#?}");
}

/// platform/organisations#Staff of a suspended organisation
/// platform/organisations#Candidate of a suspended organisation
#[tokio::test]
async fn every_endpoint_that_asks_the_kernel_says_that_the_organization_is_suspended() {
    let suspended = Router::new().fallback(async || {
        (
            StatusCode::FORBIDDEN,
            [(CONTENT_TYPE, "application/problem+json")],
            json!({ "status": 403, "code": "tenant_suspended", "detail": "the tenant is suspended" })
                .to_string(),
        )
    });
    let kernel = LocalServer::start(std::future::ready(suspended)).await;
    let departures = departures_without_the_kernel(
        kernel.url().as_str(),
        StatusCode::FORBIDDEN,
        "organization_suspended",
    )
    .await;
    assert!(departures.is_empty(), "{departures:#?}");
}

#[tokio::test]
async fn a_candidate_with_no_completed_attempt_has_no_result_to_choose() {
    let stand = Stand::new().await;
    for operation in &promising("choice_closed") {
        let (status, code) = if operation.method == Method::GET {
            (StatusCode::CONFLICT, "choice_closed")
        } else {
            (StatusCode::NOT_FOUND, "not_found")
        };
        let request = stand.request(operation);
        let answer = with_body(request, &operation.method, body_of(operation).as_ref())
            .send_checked()
            .await;
        assert_eq!(departure(&answer, status, code, operation), None);
    }
}

/// Asks each of `operations` with an idempotency key that is too long, and
/// with one that another request of the organisation of `stand` had.
async fn refused_keys(stand: &Stand, operations: &[Operation]) -> Vec<String> {
    sqlx::query(
        "INSERT INTO idempotency_keys (organization_id, key, request_hash, resource)
         SELECT organization_id, 'another-request', '\\x00', 'none' FROM organizations",
    )
    .execute(&stand.instance.database.pool)
    .await
    .expect("a key");
    let mut departures = Vec::new();
    for operation in operations {
        for (key, code) in [
            ("k".repeat(256).as_str(), "invalid_request"),
            ("another-request", "idempotency_key_reused"),
        ] {
            let request = stand.request(operation).header("Idempotency-Key", key);
            let request = if operation.template == "/v1/packages" {
                request.header(CONTENT_TYPE, "application/zip").body("zip")
            } else {
                with_body(request, &operation.method, body_of(operation).as_ref())
            };
            departures.extend(departure(
                &request.send_checked().await,
                StatusCode::UNPROCESSABLE_ENTITY,
                code,
                operation,
            ));
        }
    }
    departures
}

#[tokio::test]
async fn every_endpoint_refuses_an_idempotency_key_that_is_invalid_or_of_another_request() {
    // A test is assembled again, and results are released, once the platform
    // has found what they concern.
    let (releases, others): (Vec<_>, Vec<_>) = promising("idempotency_key_reused")
        .into_iter()
        .partition(|operation| operation.template == "/v1/examinations/{examination}/release");
    let closed = Stand::after(&[WRITING, RELEASED, CLOSED]).await;
    let mut departures = refused_keys(&closed, &releases).await;
    let assembled = Stand::after(&[ASSEMBLED]).await;
    departures.extend(refused_keys(&assembled, &others).await);
    assert!(departures.is_empty(), "{departures:#?}");
}

/// services/api-conventions#Oversized JSON body
/// platform/api-conventions#Long body without an account
#[tokio::test]
async fn every_endpoint_that_takes_json_refuses_a_body_longer_than_any_it_reads() {
    let stand = Stand::new().await;
    let mut departures = Vec::new();
    for operation in &promising("body_too_large") {
        let Some(media_type) = operation
            .media_type
            .as_deref()
            .filter(|media_type| media_type.ends_with("json"))
        else {
            continue;
        };
        // One far beyond its limit is not read to its end, which its sender
        // may see as a connection lost.
        let longest = match operation.secret.as_deref() {
            Some("staff_session") => MAX_DOCUMENT_BYTES,
            _ => 16 * 1024,
        };
        let answer = stand
            .request(operation)
            .header(CONTENT_TYPE, media_type)
            .body(Value::String("m".repeat(longest)).to_string())
            .send_checked()
            .await;
        departures.extend(departure(
            &answer,
            StatusCode::PAYLOAD_TOO_LARGE,
            "body_too_large",
            operation,
        ));
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

#[tokio::test]
async fn every_endpoint_that_takes_json_refuses_a_member_it_does_not_know() {
    let stand = Stand::new().await;
    let mut departures = Vec::new();
    for operation in &promising("invalid_request") {
        if !operation
            .media_type
            .as_deref()
            .is_some_and(|media_type| media_type.ends_with("json"))
        {
            continue;
        }
        let mut body = body_of(operation).unwrap_or_else(|| json!({}));
        body["unknown"] = json!(1);
        let answer = with_body(stand.request(operation), &operation.method, Some(&body))
            .send_checked()
            .await;
        departures.extend(departure(
            &answer,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
            operation,
        ));
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// services/api-conventions#Limit too large
/// platform/admission#Wait longer than allowed
#[tokio::test]
async fn every_endpoint_refuses_a_query_it_cannot_read_or_whose_value_is_out_of_bounds() {
    let stand = Stand::new().await;
    let mut departures = Vec::new();
    for operation in &operations() {
        let Some(first) = operation.query.first() else {
            continue;
        };
        let twice = [(first.as_str(), "1"), (first.as_str(), "2")];
        let answer = stand.request(operation).query(&twice).send_checked().await;
        departures.extend(departure(
            &answer,
            StatusCode::BAD_REQUEST,
            "malformed_request",
            operation,
        ));
        for name in &operation.query {
            let value = match name.as_str() {
                "limit" => "101",
                "wait" => "56",
                "page" | "version" => "0",
                "cursor" | "after" => "?",
                _ => continue,
            };
            let answer = stand
                .request(operation)
                .query(&[(name, value)])
                .send_checked()
                .await;
            departures.extend(departure(
                &answer,
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_request",
                operation,
            ));
            let named = answer.json::<Value>()["errors"][0]["field"].clone();
            if named != **name {
                let template = &operation.template;
                departures.push(format!("{template} names {named}, not {name}"));
            }
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// services/api-conventions#Change without a tag
#[tokio::test]
async fn every_endpoint_that_changes_what_was_read_needs_the_version_it_was_read_in() {
    let published = Stand::new().await;
    let closed = Stand::after(&[CLOSED]).await;
    let mut departures = Vec::new();
    for operation in &promising("precondition_required") {
        let stand = match operation.template.as_str() {
            // The kernel is asked first, for the content and its version, for
            // what the score may be, or for the result.
            "/v1/content/{content}"
            | "/v1/entry/attempts/{attempt}/choice"
            | "/v1/responses/{response}/corrections"
            | "/v1/responses/{response}/own-mark"
            | "/v1/attempts/{attempt}/result/outcomes/{outcome}"
            | "/v1/examinations/{examination}/entries/{entry}/outcomes/{outcome}" => continue,
            // Only a closed examination has a report.
            "/v1/examinations/{examination}/report/signatures" => &closed,
            _ => &published,
        };
        for (tag, status, code) in [
            (
                None,
                StatusCode::PRECONDITION_REQUIRED,
                "precondition_required",
            ),
            (
                Some("\"another\""),
                StatusCode::PRECONDITION_FAILED,
                "precondition_failed",
            ),
        ] {
            let mut request = stand.request(operation);
            if let Some(tag) = tag {
                request = request.header(IF_MATCH, tag);
            }
            let answer = with_body(request, &operation.method, body_of(operation).as_ref())
                .send_checked()
                .await;
            departures.extend(departure(&answer, status, code, operation));
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

/// The body is sent in chunks (RFC 9112, section 7.1), of which the second
/// has a length that is no number.
#[tokio::test]
async fn every_endpoint_that_takes_a_file_refuses_one_that_does_not_arrive_whole() {
    let stand = Stand::new().await;
    let address = stand.instance.url().socket_addrs(|| None).expect("one")[0];
    for operation in &operations() {
        let media_type = match operation.template.as_str() {
            "/v1/packages" => "application/zip",
            "/v1/question-files" => "text/vtt",
            "/v1/candidate-records/import" | "/v1/staff-members/import" => "text/csv",
            "/v1/candidate-records/{record}/photo" if operation.method == Method::PUT => {
                "image/jpeg"
            }
            _ => continue,
        };
        let request = stand
            .request(operation)
            .header(CONTENT_TYPE, media_type)
            .build()
            .expect("a request");
        let mut sent = format!(
            "{} {} HTTP/1.1\r\nhost: {address}\r\nconnection: close\r\n\
             transfer-encoding: chunked\r\n",
            request.method(),
            request.url().path()
        );
        for (name, value) in request.headers() {
            sent.extend([name.as_str(), ": ", value.to_str().expect("text"), "\r\n"]);
        }
        sent += "\r\n4\r\nMars\r\nmany\r\n";
        let mut connection = TcpStream::connect(address).await.expect("a connection");
        connection
            .write_all(sent.as_bytes())
            .await
            .expect("the request is sent");
        let mut answer = String::new();
        connection
            .read_to_string(&mut answer)
            .await
            .expect("an answer");
        assert!(
            answer.starts_with("HTTP/1.1 400") && answer.contains("\"malformed_request\""),
            "{} {}: {answer}",
            operation.method,
            operation.template
        );
    }
}
