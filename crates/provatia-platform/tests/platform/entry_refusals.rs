//! Why a request on every entry of an examination leaves some of them as
//! they were: each reason an admission and an intervention give, and nothing
//! beside it.

use std::sync::{Arc, Mutex};

use axum::Router;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_service_testing::{LocalServer, LogCapture};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::instance::{Instance, SendChecked};
use crate::support::{KERNEL, published_entries, staff_member_id};

/// The detail of the kernel's refusals.
const DETAIL: &str = "a refusal of the kernel in these tests";

/// Runs `statements` on `pool`.
async fn run(pool: &PgPool, statements: &'static str) {
    sqlx::raw_sql(statements)
        .execute(pool)
        .await
        .expect("the rows are changed");
}

/// The answer to `body` posted to `path` with `session`.
async fn post(instance: &Instance, session: &str, path: &str, body: &Value) -> Value {
    let answer = instance
        .with_session(Method::POST, path, session)
        .json(body)
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer.json()
}

/// The refusal of `entry` for `reason`, as `detail` says.
fn refused(entry: EntryId, reason: &str, detail: &str) -> Value {
    json!({ "entry": entry, "reason": reason, "detail": detail })
}

/// platform/admission#Entry not waiting
/// platform/admission#Entry waiting with an attempt open
#[tokio::test]
async fn an_admission_says_of_each_entry_it_leaves_why_and_no_more() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 4).await;
    let [absent, elsewhere, writing, late] = [0, 1, 2, 3].map(|place| entries[place].0);
    let pool = &instance.database.pool;
    run(pool, "UPDATE entries SET state = 'waiting', room = 'Lab 2'").await;
    for (statement, entry) in [
        (
            "UPDATE entries SET state = 'absent' WHERE entry_id = $1",
            absent,
        ),
        (
            "UPDATE entries SET room = 'Lab 3' WHERE entry_id = $1",
            elsewhere,
        ),
        (
            "WITH started AS (
                 INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
                 SELECT organization_id, 'att_1', entry_id, now() FROM entries WHERE entry_id = $1)
             UPDATE entries SET attempt_id = 'att_1' WHERE entry_id = $1",
            writing,
        ),
    ] {
        sqlx::query(statement)
            .bind(entry.uuid())
            .execute(pool)
            .await
            .expect("the entry is changed");
    }
    run(
        pool,
        "UPDATE examinations SET opens_at = opens_at - interval '2 hours',
                                 closes_at = closes_at - interval '2 hours'",
    )
    .await;
    let session = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let member = staff_member_id(&instance, "sari@example.org").await;
    let assigned = instance
        .patch(
            &format!("/v1/staff-members/{member}"),
            &administrator,
            &json!({ "assignments": [{ "examination": examination, "room": "Lab 2" }] }),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK, "{}", assigned.text());

    let path = format!("/v1/examinations/{examination}/admission");
    let named = json!({ "entries": [absent, elsewhere, writing, late] });
    let answer = post(&instance, &session, &path, &named).await;

    assert_eq!(answer["admitted"], 0);
    let left = answer["not_admitted"].as_array().expect("the refusals");
    assert_eq!(left.len(), 4, "{answer}");
    for (entry, reason) in [
        (absent, "entry_not_waiting"),
        (elsewhere, "not_assigned"),
        (writing, "attempt_open"),
        (late, "admission_closed"),
    ] {
        let found = left.iter().find(|left| left["entry"] == json!(entry));
        let found = found.expect("the entry is named");
        let detail = found["detail"].as_str().expect("a detail");
        assert_eq!(*found, refused(entry, reason, detail));
    }
}

/// A refusal the platform does not foresee is its own failure: the operator
/// reads what the kernel said, and the client does not.
#[tokio::test]
async fn an_intervention_says_of_each_entry_it_leaves_why_and_no_more() {
    let answered = Arc::new(Mutex::new((StatusCode::OK, "")));
    let answers = Arc::clone(&answered);
    let kernel = Router::new().fallback(async move || {
        let (status, code) = *answers.lock().expect("the answer");
        let problem = json!({
            "type": "about:blank", "title": "Refused", "status": status.as_u16(), "code": code,
            "detail": DETAIL, "errors": [{ "field": "/seconds", "detail": "is refused" }],
        });
        (
            status,
            [(CONTENT_TYPE, "application/problem+json")],
            problem.to_string(),
        )
    });
    let kernel = LocalServer::start(std::future::ready(kernel)).await;
    let (instance, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 1).await;
    let entry = entries[0].0;
    run(
        &instance.database.pool,
        "INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
             SELECT organization_id, 'att_1', entry_id, now() FROM entries;
         UPDATE entries SET attempt_id = 'att_1', state = 'admitted';",
    )
    .await;
    let session = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let log = LogCapture::start();

    let path = format!("/v1/examinations/{examination}/time");
    let time = json!({ "seconds": 60, "unit": "S1" });
    for (status, code, reason) in [
        (StatusCode::CONFLICT, "timed_unit_ended", "timed_unit_ended"),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily_unavailable",
            "kernel_unavailable",
        ),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_request",
            "internal_error",
        ),
        (StatusCode::FORBIDDEN, "missing_scope", "internal_error"),
    ] {
        *answered.lock().expect("the answer") = (status, code);
        let answer = post(&instance, &session, &path, &time).await;
        let left = &answer["not_changed"][0];
        let detail = left["detail"].as_str().expect("a detail");
        assert!(!detail.contains(DETAIL), "{detail}");
        assert_eq!(
            answer,
            json!({ "changed": 0, "not_changed": [refused(entry, reason, detail)] })
        );
    }

    let written = log.records(|record| {
        record["level"] == "error"
            && record["error"]
                .as_str()
                .is_some_and(|error| error.contains(DETAIL))
    });
    assert_eq!(written.len(), 2, "{written:?}");
}
