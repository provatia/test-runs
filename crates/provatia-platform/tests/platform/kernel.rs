//! The assessment platform's requests to a kernel that does not serve
//! them, bounded and answered with `kernel_unavailable`; and to one whose
//! answer is refused, or comes after what it was asked for has changed.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Path, RawQuery};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post};
use axum::{Json, Router};
use futures_util::{FutureExt, Stream, StreamExt, stream};
use provatia_kernel_client::{ApiCredential, AttemptId, Client, DeliveryId, KernelUrl};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::admission;
use provatia_platform::content::deletion;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::entries::StartedAttempt;
use provatia_platform::examinations::{closing, entries};
use provatia_platform::id::{
    CandidateRecordId, EntryId, ExaminationId, OrganizationId, StaffMemberId,
};
use provatia_service_testing::{LocalServer, StandIn, free_address};
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, RETRY_AFTER};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Notify, Semaphore};
use uuid::Uuid;

use crate::following::{Followed, applied};
use crate::instance::results::{final_results, kernel_with_results};
use crate::instance::{Answer, Instance, PlatformDatabase, SendChecked};
use crate::support::{published_entries, published_on, rank_by_scores, staff_member_id};

/// The attempt the tests' entry is admitted to.
pub(crate) const ATTEMPT: &str = "att_01m92pkxq2ebc9va3d6mefk9v4";

/// The delivery of the tests' examination.
pub(crate) const DELIVERY: &str = "dlv_01m92pkxq2ebc9va3d6mefk9v4";

/// An item of its test.
const ITEM: &str = "itm_01m92px12tetsrnqd61a3davm3";

/// The answer of a kernel that refuses a request with `status` and `code`.
pub(crate) fn refusal(status: StatusCode, code: &str) -> Response {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "application/problem+json")
        .body(
            json!({ "status": status.as_u16(), "code": code, "detail": "refused" })
                .to_string()
                .into(),
        )
        .expect("an answer")
}

/// Enters with `access_code` on `instance`, and returns the entry token.
pub(crate) async fn enter(instance: &Instance, access_code: &str) -> String {
    let entered = instance.enter(&access_code).await;
    assert_eq!(entered.status(), StatusCode::CREATED, "{}", entered.text());
    let entered: Value = entered.json();
    entered["entry_token"].as_str().expect("a token").to_owned()
}

/// Admits `entry` of `organization`, which waits, and records [`ATTEMPT`] as
/// started at `started_at`, or as its open attempt, started before, when
/// that is `None`.
pub(crate) async fn admit(
    instance: &Instance,
    organization: OrganizationId,
    entry: EntryId,
    started_at: Option<OffsetDateTime>,
) {
    let mut transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let admitted = admission::admit(&mut transaction, &[entry])
        .await
        .expect("the admission is recorded");
    assert!(admitted.contains(&entry), "the entry was waiting");
    if let Some(started_at) = started_at {
        let attempt = AttemptId::from(ATTEMPT.to_owned());
        entries::insert_attempt(
            &mut transaction,
            organization,
            entry,
            StartedAttempt {
                id: &attempt,
                started_at,
                grants_breaks: false,
            },
        )
        .await
        .expect("the start is recorded")
        .expect("the entry is admitted");
    }
    transaction.commit().await.expect("the entry is admitted");
}

/// The start of an earlier attempt, recorded after that of a later one,
/// leaves the entry with the later.
#[tokio::test]
async fn an_entry_keeps_the_attempt_the_kernel_started_last() {
    let (instance, organization, _, published) = published_entries("http://127.0.0.1:9", 1).await;
    let (entry, access_code) = &published[0];
    enter(&instance, access_code).await;
    let now = OffsetDateTime::now_utc();
    admit(&instance, organization, *entry, Some(now)).await;

    let mut transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction of the organisation");
    let earlier = AttemptId::from("att_01m92pkxq2ebc9va3d6mefk9v3".to_owned());
    let started = StartedAttempt {
        id: &earlier,
        started_at: now - time::Duration::minutes(1),
        grants_breaks: false,
    };
    let recorded = entries::insert_attempt(&mut transaction, organization, *entry, started)
        .await
        .expect("the start is recorded");
    let held = entries::load(&mut transaction, *entry).await;

    assert_eq!(recorded, Some((2, true)));
    let attempt = held
        .expect("the entry is read")
        .and_then(|entry| entry.attempt);
    assert_eq!(attempt, Some(AttemptId::from(ATTEMPT.to_owned())));
}

/// [`ATTEMPT`] as the kernel answers it, in `state`.
fn attempt_in(state: &str) -> Value {
    answer(
        "Attempt",
        json!({
            "id": ATTEMPT, "candidate": "1", "state": state, "items_presented": 1,
            "created_at": "2027-01-11T08:00:00Z",
        }),
    )
}

/// The problem code of `answer`, a refusal.
fn code(answer: &Answer) -> Value {
    answer.json::<Value>()["code"].clone()
}

/// An instance on a test clock, a session of an author of its organisation,
/// what the kernel tells of each package, file, and list of content it is asked
/// for, and the permits by which it answers a package or a file. It creates a
/// root, and answers nothing else, such as the reads of its event log.
async fn kernel_that_waits() -> (
    (LocalServer, Instance),
    String,
    (Arc<Notify>, Arc<Semaphore>),
) {
    let (asked, awaited) = (Arc::new(Notify::new()), Arc::new(Semaphore::new(0)));
    let stored = |schema: &'static str| {
        let (asks, answers) = (Arc::clone(&asked), Arc::clone(&awaited));
        post(async move |_: Body| {
            asks.notify_one();
            let answered = answers.acquire().await.expect("a kernel that answers");
            answered.forget();
            (StatusCode::CREATED, Json(answer(schema, json!({}))))
        })
    };
    let asks = Arc::clone(&asked);
    let silent = async move || {
        asks.notify_one();
        std::future::pending::<Response>().await
    };
    let root = answer("Root", json!({ "id": "rot_00000000000000000000000001" }));
    let app = Router::new()
        .route("/v1/content", get(silent))
        .route("/v1/packages", stored("Import"))
        .route("/v1/assets", stored("Asset"))
        .route("/v1/roots", post((StatusCode::CREATED, Json(root))))
        .fallback(std::future::pending::<Response>);
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let instance = Instance::start_with_test_clock(kernel.url().as_str()).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    ((kernel, instance), session, (asked, awaited))
}

/// Asserts that `sent`, for which the kernel tells `asked` that it was asked,
/// is refused by `instance` once the kernel has been silent for `silence`, and
/// not a second before.
async fn assert_given_up_after(
    silence: Duration,
    instance: &Instance,
    asked: &Notify,
    sent: impl Future<Output = Answer>,
) {
    let mut sent = std::pin::pin!(sent);
    let second = Duration::from_secs(1);
    let waited = async {
        asked.notified().await;
        instance.advance(silence.saturating_sub(second)).await;
        // Of the test's own clock, in which the refusal would arrive.
        tokio::time::sleep(second / 2).await;
    };
    tokio::select! {
        early = &mut sent => panic!("{} before {silence:?}: {}", early.status(), early.text()),
        () = waited => {}
    }
    instance.advance(second).await;
    let refused = sent.await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(code(&refused), json!("kernel_unavailable"));
}

/// services/operations#Kernel that never answers
#[tokio::test]
async fn a_request_the_kernel_never_answers_is_refused_30_seconds_after_it_is_sent() {
    let ((_kernel, instance), session, (asked, _)) = kernel_that_waits().await;

    let listed = instance.get("/v1/content", &session);

    assert_given_up_after(Duration::from_secs(30), &instance, &asked, listed).await;
}

/// services/operations#Package that takes the kernel minutes
/// services/operations#Kernel that never answers an import
#[tokio::test]
async fn the_kernel_has_10_minutes_to_answer_a_package_and_a_file() {
    let ((_kernel, instance), session, (asked, awaited)) = kernel_that_waits().await;

    for (path, media_type, body) in [
        ("/v1/packages", "application/zip", "PK"),
        ("/v1/question-files", "text/vtt", "WEBVTT\n"),
    ] {
        let send = || {
            instance
                .with_session(Method::POST, path, &session)
                .header(CONTENT_TYPE, media_type)
                .body(body)
                .send_checked()
        };
        let after_9_minutes = async {
            asked.notified().await;
            instance.advance(Duration::from_mins(9)).await;
            awaited.add_permits(1);
        };

        let (stored, ()) = tokio::join!(send(), after_9_minutes);

        assert_eq!(stored.status(), StatusCode::CREATED, "{}", stored.text());
        assert_given_up_after(Duration::from_mins(10), &instance, &asked, send()).await;
    }
}

/// What the kernel tells of a test is left out, and the rest is read whatever
/// becomes of it, by the staff and by a candidate; and what it tells late is
/// there for the next.
///
/// platform/access#Examination read while the kernel does not answer
/// platform/access#Examination read again once the kernel has answered late
/// platform/admission#Kernel that does not describe the test
#[tokio::test]
async fn what_the_kernel_tells_of_a_test_after_1_second_is_left_out_until_the_next_read() {
    let (asked, awaited) = (Arc::new(Notify::new()), Arc::new(Semaphore::new(0)));
    let (asks, answers) = (Arc::clone(&asked), Arc::clone(&awaited));
    let describe = async move || {
        asks.notify_one();
        let _answered = answers.acquire().await.expect("a kernel that answers");
        Json(answer("ContentDescription", json!({ "title": "Planets" })))
    };
    let asks = Arc::clone(&asked);
    let silent = async move || {
        asks.notify_one();
        std::future::pending::<Response>().await
    };
    let version = "/v1/content/{test}/versions/{version}";
    let app = Router::new()
        .route(&format!("{version}/description"), get(describe))
        .route(version, get(silent));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let instance = Instance::start_with_test_clock(kernel.url().as_str()).await;
    let (instance, organization, examination, entries) = published_on(instance, 1).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let a_second = async || {
        asked.notified().await;
        instance.advance(Duration::from_secs(1)).await;
    };

    let path = format!("/v1/examinations/{examination}");
    let (read, ()) = tokio::join!(instance.get(&path, &session), a_second());
    // The document alone is asked for: the description is awaited since.
    let (entered, ()) = tokio::join!(instance.enter(&entries[0].1), a_second());

    let read = read.json_with(StatusCode::OK);
    assert_eq!(read["title"], "Planets, January");
    for told in ["test_title", "candidate_needs", "shared_items"] {
        assert_eq!(read.get(told), None);
    }
    let entered = entered.json_with(StatusCode::CREATED)["candidate_entry"].clone();
    assert_eq!(entered["state"], "waiting");
    for told in ["maximum_seconds", "questions"] {
        assert_eq!(entered.get(told), None);
    }

    awaited.add_permits(1);
    let read = instance
        .get(&path, &session)
        .await
        .json_with(StatusCode::OK);
    assert_eq!(read["test_title"], "Planets");
    assert!(read["candidate_needs"].is_object(), "{read}");
    let asked_again = asked.notified().now_or_never();
    assert_eq!(asked_again, None, "the kernel was asked once more");
}

/// The kernel describes the test only once a request waits, which asks again.
///
/// platform/admission#Test described while a candidate waits
#[tokio::test]
async fn a_waiting_request_ends_once_the_kernel_has_described_the_test() {
    let (asked, is_up) = (Arc::new(Notify::new()), Arc::new(AtomicBool::new(false)));
    let (asks, describes) = (Arc::clone(&asked), Arc::clone(&is_up));
    let describe = async move || {
        let is_described = describes.load(Ordering::SeqCst);
        asks.notify_one();
        if is_described {
            Json(answer("ContentDescription", json!({ "title": "Planets" }))).into_response()
        } else {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    };
    let document = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets"><qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-assessment-section identifier="S" title="S" visible="true"/></qti-test-part></qti-assessment-test>"#;
    let version = "/v1/content/{test}/versions/{version}";
    let app = Router::new()
        .route(&format!("{version}/description"), get(describe))
        .route(version, get(async move || document));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let (instance, _, _, entries) = published_entries(kernel.url().as_str(), 1).await;
    let entered = (instance.enter(&entries[0].1).await).json_with(StatusCode::CREATED);
    assert_eq!(entered["candidate_entry"]["test_described"], false);
    let token = entered["entry_token"].as_str().expect("an entry token");
    // Of the requests that were answered before.
    let _earlier = asked.notified().now_or_never();

    let waiting = instance
        .request(
            Method::GET,
            "/v1/entry?seen=waiting&described=false&wait=55",
        )
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .send_checked();
    let (followed, ()) = tokio::join!(
        tokio::time::timeout(Duration::from_secs(30), waiting),
        async {
            asked.notified().await;
            is_up.store(true, Ordering::SeqCst);
        }
    );

    let followed: Value = followed.expect("an answer before the wait is over").json();
    assert_eq!(followed["state"], "waiting");
    assert_eq!(followed["test_described"], true, "{followed}");
    assert_eq!(followed["questions"], 0);
}

/// platform/api-conventions#Admission while the kernel is down
#[tokio::test]
async fn an_admission_while_the_kernel_accepts_no_connection_is_made_and_its_start_refused() {
    let kernel = format!("http://{}", free_address());
    let (instance, organization, examination, entries) = published_entries(&kernel, 1).await;
    let (entry, access_code) = entries[0].clone();
    let entry_token = enter(&instance, &access_code).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Invigilator])
        .await;
    let entries = format!("/v1/examinations/{examination}/entries");
    let admitted = instance
        .post(&format!("{entries}/{entry}/admission"), &session, None)
        .await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());

    let started = instance
        .request(Method::POST, "/v1/entry/attempts")
        .header(AUTHORIZATION, format!("Bearer {entry_token}"))
        .send_checked()
        .await;

    assert_eq!(started.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(code(&started), json!("kernel_unavailable"));
    let listed: Value = instance.get(&entries, &session).await.json();
    assert_eq!(listed["data"][0]["state"], "admitted");
    assert_eq!(listed["data"][0]["attempt_count"], 0);
}

/// The kernel is gone at first, then fails at what it is asked, and is gone
/// again: a repeat that finds no connection leaves open what came of the
/// request before it.
#[tokio::test]
async fn what_never_reaches_the_kernel_is_not_kept_and_what_may_have_is() {
    let address = free_address();
    let (instance, organization, examination, entries) =
        published_entries(&format!("http://{address}"), 1).await;
    let (entry, access_code) = &entries[0];
    enter(&instance, access_code).await;
    let now = OffsetDateTime::now_utc();
    admit(&instance, organization, *entry, Some(now)).await;
    let roles = [Role::Author, Role::Invigilator];
    let session = instance
        .staff_session(organization, "rina@example.org", &roles)
        .await;
    let examination = format!("/v1/examinations/{examination}");
    let termination = format!("{examination}/entries/{entry}/termination");
    let package =
        provatia_service_testing::content::archive(&provatia_service_testing::content::files());
    // Asks for a termination, an import, and a change of the end, the same each
    // time, and returns how many of each are kept.
    let kept = async || -> (i64, i64, i64) {
        let post = |path: &str| {
            instance
                .with_session(Method::POST, path, &session)
                .header("idempotency-key", "asked-for")
        };
        let import = post("/v1/packages")
            .header(CONTENT_TYPE, "application/zip")
            .body(package.clone());
        let end = json!({ "ends_at": "2047-02-08T12:30:00Z" });
        for refused in [
            post(&termination)
                .json(&json!({ "reason": "Spoke to another candidate" }))
                .send_checked()
                .await,
            import.send_checked().await,
            instance.patch(&examination, &session, &end).await,
        ] {
            let refusal = refused.json_with(StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(refusal["code"], "kernel_unavailable");
        }
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM interventions),
                    (SELECT count(*) FROM unconfirmed_records),
                    (SELECT count(*) FROM kernel_requests)",
        )
        .fetch_one(&instance.database.pool)
        .await
        .expect("what is kept")
    };

    assert_eq!(kept().await, (0, 0, 0));
    let failing = Router::new().fallback(async || StatusCode::INTERNAL_SERVER_ERROR);
    let listener = tokio::net::TcpListener::bind(address).await;
    let listener = listener.expect("the kernel's address");
    let kernel = LocalServer::serve(listener, std::future::ready(failing)).await;
    let kernel = kernel.expect("the kernel is served");
    assert_eq!(kept().await, (1, 1, 1));
    drop(kernel);
    assert_eq!(kept().await, (1, 1, 1));
}

/// The results of a completed attempt as staff read them, of the
/// examination and of the attempt, their export, the report of the closed
/// examination, and the results its candidate reads once they are released,
/// from a kernel that says it cut short `sections`.
async fn read_with_cut_short(sections: &[&str]) -> ([Value; 2], Answer, [Value; 2]) {
    let result = answer(
        "AttemptResult",
        json!({
            "attempt": ATTEMPT, "delivery": DELIVERY, "status": "final",
            "revised_at": "2027-01-11T09:00:00Z", "completed_at": "2027-01-11T09:00:00Z",
            "items": [], "sections_cut_short": sections,
        }),
    );
    let listed = json!({ "data": [&result], "next_cursor": null });
    let description = answer(
        "ContentDescription",
        json!({ "title": "Adaptive", "adaptive_sections": [{ "identifier": "S1" }] }),
    );
    let answered = |body: Value| get(async move || Json(body));
    let app = Router::new()
        .route(
            &format!("/v1/attempts/{ATTEMPT}/candidate-session-tokens"),
            delete(async || StatusCode::NO_CONTENT),
        )
        .route(&format!("/v1/attempts/{ATTEMPT}/result"), answered(result))
        .route(
            &format!("/v1/attempts/{ATTEMPT}/result/answers"),
            answered(json!({ "answers": [] })),
        )
        .route(
            &format!("/v1/deliveries/{DELIVERY}/results"),
            answered(listed),
        )
        .route(
            "/v1/content/{content}/versions/{version}/description",
            answered(description),
        )
        .route(
            "/v1/content/{content}/versions/{version}",
            get(async || String::new()),
        );
    let events = &[
        ("attempt.completed", ATTEMPT),
        ("delivery.closed", DELIVERY),
    ];
    let followed = Followed::new(app, events).await;
    followed.complete(2).await;
    applied(&followed.instance, "2").await;
    let instance = followed.instance;
    let (organization, examination): (OrganizationId, ExaminationId) = sqlx::query_as(
        "UPDATE examinations SET score_reports = true RETURNING organization_id, examination_id",
    )
    .fetch_one(&instance.database.pool)
    .await
    .expect("the examination issues score reports");
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;
    let read = async |path: String| {
        let answer = instance.get(&path, &session).await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer
    };
    let path = format!("/v1/examinations/{examination}/results");
    let mut listed: Value = read(path.clone()).await.json();
    let results = [
        listed["data"][0]["attempts"][0].take(),
        read(format!("/v1/attempts/{ATTEMPT}/result")).await.json(),
    ];
    let export = read(format!("{path}/export")).await;
    let report = read(format!("/v1/examinations/{examination}/report")).await;
    sqlx::query("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .execute(&instance.database.pool)
        .await
        .expect("the results released");
    let released = instance
        .request(Method::GET, "/v1/entry/results")
        .bearer_auth(&followed.token)
        .send_checked()
        .await;
    (results, export, [report.json(), released.json()])
}

/// platform/results#Engine down during one candidate's section
/// platform/results#Export of a section cut short
/// platform/invigilation#Engine down in a room
/// platform/candidate-interface#Engine that failed during a section
#[tokio::test]
async fn staff_read_which_sections_a_cat_engine_s_failure_cut_short_and_the_candidate_that_one_was()
{
    for (sections, exported) in [(&["S1", "S2"][..], "S1 S2"), (&[], "")] {
        let (results, export, [report, released]) = read_with_cut_short(sections).await;
        let columns = ["withdrawn_report_numbers", "sections_cut_short"];
        assert_eq!(export.columns(columns), [["", exported]]);
        for result in results {
            assert_eq!(result["status"], "final", "{result}");
            assert_eq!(result["sections_cut_short"], json!(sections), "{result}");
        }
        let named = report["attendance"][0]["attempts"][0].get("sections_cut_short");
        let expected = (!sections.is_empty()).then(|| json!(sections));
        assert_eq!(named, expected.as_ref(), "{report}");
        let told = &released["results"][0]["cut_short"];
        assert_eq!(*told, !sections.is_empty(), "{released}");
    }
}

/// The number of the attempt `attempt` among those [`rank_by_scores`] makes.
fn number_of(attempt: &str) -> f64 {
    let (_, number) = attempt.split_at(attempt.len() - 3);
    number.parse().expect("a number")
}

/// Makes the ranks of the one examination due, as a change of a result after
/// its close does.
async fn ranks_due(pool: &PgPool) {
    sqlx::raw_sql(
        "UPDATE examinations SET state = 'closed', closed_at = now();
         INSERT INTO rankings (organization_id, examination_id, ranked, due_at)
         SELECT organization_id, examination_id, 0, now() FROM examinations",
    )
    .execute(pool)
    .await
    .expect("the ranks are due");
}

/// The third of three ranked entries holds the highest score in the kernel by
/// now, whose event the assessment platform has not read.
///
/// platform/ranks#Changed score exported before its event is read
#[tokio::test]
async fn an_export_gives_no_rank_beside_a_result_that_it_was_not_computed_from() {
    let results = async |query| {
        final_results(query, |attempt| match number_of(attempt) {
            2.0 => 9.0,
            number => 3.0 - number,
        })
    };
    let kernel = LocalServer::start(std::future::ready(kernel_with_results(get(results)))).await;
    let (instance, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 3).await;
    let pool = &instance.database.pool;
    rank_by_scores(pool, &entries, &[3.0, 2.0, 1.0]).await;
    ranks_due(pool).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;

    let path = format!("/v1/examinations/{examination}/results/export");
    let export = instance.get(&path, &session).await;

    assert_eq!(export.status(), StatusCode::OK, "{}", export.text());
    assert_eq!(
        export.columns(["rank", "rank_final", "within_cut"]),
        [["1", "true", "true"], ["2", "true", "false"], ["", "", ""]]
    );
}

/// Of five entries, the first has an attempt, and the last was withdrawn
/// before it had one.
///
/// platform/results#Candidates who made no attempt in an export
#[tokio::test]
async fn an_export_has_a_row_for_a_candidate_without_an_attempt_where_it_is_asked_for() {
    let results = async |query| final_results(query, |_| 3.0);
    // The export has a column for each outcome that the description names.
    let score = json!({ "identifier": "SCORE", "cardinality": "single", "base_type": "float" });
    let description = answer("ContentDescription", json!({ "outcomes": [score] }));
    let kernel = kernel_with_results(get(results)).route(
        "/v1/content/{content}/versions/{version}/description",
        get(async move || Json(description)),
    );
    let kernel = LocalServer::start(std::future::ready(kernel)).await;
    let (instance, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 5).await;
    let pool = &instance.database.pool;
    rank_by_scores(pool, &entries[..1], &[3.0]).await;
    ranks_due(pool).await;
    sqlx::query("UPDATE examinations SET score_reports = true")
        .execute(pool)
        .await
        .expect("the examination issues score reports");
    for ((entry, _), state) in
        entries
            .iter()
            .zip(["completed", "absent", "refused", "waiting", "withdrawn"])
    {
        sqlx::query("UPDATE entries SET state = $2, room = 'Lab ' || number WHERE entry_id = $1")
            .bind(entry)
            .bind(state)
            .execute(pool)
            .await
            .expect("the state of the entry");
    }
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{examination}/results/export");

    let attempted = instance.get(&path, &session).await;
    let all = instance
        .get(&format!("{path}?without_attempt=true"), &session)
        .await;

    assert_eq!(attempted.columns(["status"]), [["final"]]);
    let columns = [
        "status",
        "attempt",
        "withdrawn",
        "started_at",
        "rank",
        "rank_final",
        "within_cut",
        "SCORE",
    ];
    let rows = all.columns(columns);
    let of_attempt = &rows[0];
    assert_eq!(of_attempt[..3], ["final", "1", "false"]);
    assert!(
        of_attempt[3..].iter().all(|cell| !cell.is_empty()),
        "{of_attempt:?}"
    );
    let others =
        ["absent", "refused", "waiting"].map(|state| [state, "", "false", "", "", "", "", ""]);
    assert_eq!(rows[1..], others);
    let of_reports = ["withdrawn", "report_number", "withdrawn_report_numbers"];
    let header = all.text().lines().next().expect("a header");
    assert!(header.contains(&of_reports.join(",")), "{header}");
    assert_eq!(all.columns(of_reports), [["false", "", ""]; 4]);
    let rooms = all.columns(["room"]);
    assert!(
        rooms.iter().flatten().all(|room| room.starts_with("Lab ")),
        "{rooms:?}"
    );
}

/// The entries are ranked in the order of the rows; while the kernel is asked
/// for the results of the first hundred, they are ranked in the opposite one,
/// released, withdrawn, terminated, and cancelled.
///
/// platform/results#Release, ranks, and what takes them away during an export
#[tokio::test]
async fn an_export_holds_the_releases_and_the_ranks_of_the_moment_it_began() {
    let (asked, changed) = (Arc::new(Notify::new()), Arc::new(Semaphore::new(0)));
    let (asking, change) = (Arc::clone(&asked), Arc::clone(&changed));
    let results = async move |query: RawQuery| {
        asking.notify_one();
        drop(change.acquire().await);
        final_results(query, |attempt| 100.0 - number_of(attempt))
    };
    let kernel = LocalServer::start(std::future::ready(kernel_with_results(get(results)))).await;
    let (instance, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 101).await;
    let pool = &instance.database.pool;
    let scores: Vec<f64> = (0_u8..101).rev().map(f64::from).collect();
    rank_by_scores(pool, &entries, &scores).await;
    ranks_due(pool).await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;

    let path = format!("/v1/examinations/{examination}/results/export");
    let export = instance.get(&path, &session);
    let (export, ()) = tokio::join!(export, async {
        asked.notified().await;
        for statement in [
            "UPDATE entry_ranks SET rank = 102 - rank",
            "UPDATE entries SET released_at = now(), released_by = 'staff_member',
                                released_by_id = gen_random_uuid()",
            "INSERT INTO interventions
                 (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id,
                  stated_reason, kernel_key, asked_at, recorded_at)
             SELECT organization_id, gen_random_uuid(), entry_id, attempt_id, 'termination',
                    'staff_member', gen_random_uuid(), 'A second telephone', attempt_id, now(), now()
             FROM entry_attempts",
            "UPDATE entries SET state = 'withdrawn'",
            "UPDATE entry_attempts SET chosen = 'cancelled'",
        ] {
            let changed = sqlx::query(statement)
                .execute(pool)
                .await
                .expect("the change");
            assert_eq!(changed.rows_affected(), 101);
        }
        changed.add_permits(1);
    });

    assert_eq!(export.status(), StatusCode::OK, "{}", export.text());
    let columns = ["rank", "released_at", "withdrawn", "terminated", "status"];
    let rows: Vec<[String; 5]> = (1..=101)
        .map(|rank| [&rank.to_string(), "", "false", "false", "final"].map(String::from))
        .collect();
    assert_eq!(export.columns(columns), rows);
}

/// While the kernel is asked for the results of the first hundred entries of
/// 101, a rescoring ends that was asked for since the export began, then a
/// computation of the cohort scores, and then another rescoring is asked for.
///
/// platform/results#Rescoring begun during an export
#[tokio::test]
async fn an_export_ends_without_its_last_chunk_where_the_scores_were_given_again_meanwhile() {
    let (asked, answered) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let (asking, answer) = (Arc::clone(&asked), Arc::clone(&answered));
    let results = async move |query: RawQuery| {
        asking.add_permits(1);
        answer.acquire().await.expect("the test answers").forget();
        final_results(query, |_| 4.0)
    };
    let kernel = LocalServer::start(std::future::ready(kernel_with_results(get(results)))).await;
    let (instance, organization, examination, entries) =
        published_entries(kernel.url().as_str(), 101).await;
    let pool = &instance.database.pool;
    rank_by_scores(pool, &entries, &[4.0; 101]).await;
    let change = async |statement| {
        let changed = sqlx::query(statement).execute(pool).await;
        assert_eq!(changed.expect("the change").rows_affected(), 1);
    };
    change(
        r#"UPDATE examinations SET cohort_scores = '[{ "method": "standardised", "source": "SCORE",
           "target": "SCALED", "mean": 500, "standard_deviation": 100 }]'"#,
    )
    .await;
    change(
        "INSERT INTO cohort_computations (organization_id, examination_id, ended_at, scale)
         SELECT organization_id, examination_id, now() - interval '1 minute', '[]'
         FROM examinations",
    )
    .await;
    let session = instance
        .staff_session(organization, "ani@example.org", &[Role::Administrator])
        .await;

    let path = format!("/v1/examinations/{examination}/results/export");
    for meanwhile in [
        "UPDATE examinations SET rescorings_ended = 1",
        "UPDATE cohort_computations SET ended_at = now()",
        "INSERT INTO rescorings
             (organization_id, rescoring_id, examination_id, content_id, version, reason, actor,
              actor_id, kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'itm_1', 2, 'Wrong key', 'staff_member',
                gen_random_uuid(), 'corrected', now()
         FROM examinations",
    ] {
        let export = instance.with_session(Method::GET, &path, &session).send();
        let (export, ()) = tokio::join!(export, async {
            asked.acquire().await.expect("the kernel is asked").forget();
            change(meanwhile).await;
            answered.add_permits(2);
        });
        let export = export.expect("the head of the export");
        assert_eq!(export.status(), StatusCode::OK, "{meanwhile}");
        let received = export.bytes().await;
        assert!(received.is_err(), "{meanwhile}: {received:?}");
        asked.acquire().await.expect("the second part").forget();
    }
}

/// The kernel holds back the results it is asked for: two lists of one
/// organisation then keep its turns, and each other reading of its results is
/// refused before it reads anything, while another organisation's lists
/// reach the kernel, a candidate enters, and an invigilator admits them. These
/// two take the last turns of the instance, and a third organisation gets none.
///
/// platform/results#Readings beyond the turns
/// platform/results#Others beside an organisation's readings
/// platform/results#Every turn of an instance taken
#[tokio::test]
async fn readings_beyond_two_of_an_organisation_wait_and_keep_nobody_else_waiting() {
    let (asked, answered) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let (asking, answer) = (Arc::clone(&asked), Arc::clone(&answered));
    let results = async move |query: RawQuery| {
        asking.add_permits(1);
        drop(answer.acquire().await);
        final_results(query, |_| 4.0)
    };
    let arrived = async |count| {
        tokio::time::timeout(Duration::from_secs(5), asked.acquire_many(count))
            .await
            .expect("the kernel is asked")
            .expect("the semaphore is open")
            .forget();
    };
    let kernel = LocalServer::start(std::future::ready(kernel_with_results(get(results)))).await;
    let (instance, other, examination_of_other, entries) =
        published_entries(kernel.url().as_str(), 1).await;
    let pool = instance.database.pool.clone();
    rank_by_scores(&pool, &entries, &[1.0]).await;
    let other_session = instance
        .staff_session(other, "ani@example.org", &[Role::Administrator])
        .await;
    let (instance, third, examination_of_third, entries) = published_on(instance, 1).await;
    rank_by_scores(&pool, &entries, &[1.0]).await;
    let third_session = instance
        .staff_session(third, "budi@example.org", &[Role::Administrator])
        .await;
    let (instance, organization, examination, entries) = published_on(instance, 2).await;
    rank_by_scores(&pool, &entries[..1], &[1.0]).await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let record: Uuid =
        sqlx::query_scalar("SELECT candidate_record_id FROM entries WHERE entry_id = $1")
            .bind(entries[0].0.uuid())
            .fetch_one(&pool)
            .await
            .expect("the candidate record");
    let list = format!("/v1/examinations/{examination}/results");
    let readings = [
        list.clone(),
        format!(
            "/v1/candidate-records/{}/results",
            CandidateRecordId::from(record)
        ),
        format!("{list}/export"),
        format!("{list}/answers"),
    ];
    let read = |path: &str, session: &str| {
        let reading = instance.with_session(Method::GET, path, session);
        tokio::spawn(reading.send_checked())
    };

    let held = [read(&list, &session), read(&list, &session)];
    arrived(2).await;
    let started = Instant::now();
    let beyond = readings.each_ref().map(|path| read(path, &session));
    let printed = instance
        .with_session(Method::POST, &format!("{list}/reports"), &session)
        .json(&json!({ "language": "id", "time_zone": "Asia/Jakarta" }));
    let beyond = beyond
        .into_iter()
        .chain([tokio::spawn(printed.send_checked())]);
    let beyond: Vec<_> = beyond.collect();
    let list_of_other = format!("/v1/examinations/{examination_of_other}/results");
    let held_of_other = [(); 2].map(|()| read(&list_of_other, &other_session));
    arrived(2).await;
    let list_of_third = format!("/v1/examinations/{examination_of_third}/results");
    let of_third = read(&list_of_third, &third_session);
    let (waiting, code_of_waiting) = &entries[1];
    enter(&instance, code_of_waiting).await;
    let admission = format!("/v1/examinations/{examination}/entries/{waiting}/admission");
    let admitted = instance.post(&admission, &session, None).await;
    assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
    assert!(started.elapsed() < Duration::from_secs(10));

    for reading in beyond.into_iter().chain([of_third]) {
        let refused = reading.await.expect("the request runs");
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(code(&refused), json!("temporarily_unavailable"));
        assert_eq!(refused.headers()[RETRY_AFTER], "10");
    }
    assert!(started.elapsed() >= Duration::from_secs(10));
    assert_eq!(asked.available_permits(), 0, "none of them asks the kernel");

    answered.add_permits(1);
    for reading in held.into_iter().chain(held_of_other) {
        let read = reading.await.expect("the request runs");
        assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
    }
    // Each gives its turn back as it ends, an export with its last row.
    for path in readings[..3].iter().cycle().take(9) {
        let read = read(path, &session).await.expect("the request runs");
        assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
    }
}

/// The longest responses, to an item that declares thousands of outcomes, in a
/// test of the longest document. No length of the item's document matters: the
/// kernel refuses it here, and the response is to mark without it.
///
/// platform/operations#Long responses to a long item
#[tokio::test]
async fn the_longest_responses_item_and_test_leave_a_response_to_mark() {
    let revoked = delete(async || StatusCode::NO_CONTENT);
    let result = async || {
        let essay = json!({
            "key": "ESSAY", "item": ITEM,
            "awaiting_scores": ["SCORE"], "unsettled_outcomes": ["SCORE"], "outdated_outcomes": [],
            "responses": { "RESPONSE": { "base": { "string": "x".repeat(4 * 1024 * 1024) } } },
        });
        Json(answer(
            "AttemptResult",
            json!({
                "attempt": ATTEMPT, "delivery": DELIVERY, "revised_at": "2027-01-11T09:00:00Z",
                "completed_at": "2027-01-11T09:00:00Z", "items": [essay],
            }),
        ))
    };
    let description = async || {
        let outcome = |identifier: String, scorer: Option<&str>| {
            json!({ "identifier": identifier, "cardinality": "single", "base_type": "float",
                    "external_scored": scorer })
        };
        let mut outcomes = vec![outcome("SCORE".to_owned(), Some("human"))];
        outcomes.extend((0..15_000).map(|number| outcome(format!("PART_{number}"), None)));
        Json(answer(
            "ContentDescription",
            json!({ "title": "Red planet, essay", "outcomes": outcomes }),
        ))
    };
    let test = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
      <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
        <qti-assessment-section identifier="S" title="Planets" visible="true">
          <qti-assessment-item-ref identifier="ESSAY" href="essay.xml"/>
        </qti-assessment-section>
      </qti-test-part>
    </qti-assessment-test>"#;
    // The kernel stores documents of at most 2 MiB.
    let test = test.to_owned() + &" ".repeat(2 * 1024 * 1024 - test.len());
    let app = Router::new()
        .route(
            &format!("/v1/attempts/{ATTEMPT}/candidate-session-tokens"),
            revoked,
        )
        .route(&format!("/v1/attempts/{ATTEMPT}/result"), get(result))
        .route(
            "/v1/content/{content}/versions/1",
            get(async move |Path(content): Path<String>| {
                if content == ITEM {
                    Err(StatusCode::NOT_FOUND)
                } else {
                    Ok(test.clone())
                }
            }),
        )
        .route(
            "/v1/content/{content}/versions/1/description",
            get(description),
        );
    let followed = Followed::new(app, &[("attempt.completed", ATTEMPT)]).await;
    followed.complete(1).await;
    let instance = followed.instance;
    let held: (String, Option<i32>) =
        sqlx::query_as("SELECT item_title, item_number FROM responses")
            .fetch_one(&instance.database.pool)
            .await
            .expect("a response to mark");
    assert_eq!(held, ("Red planet, essay".to_owned(), Some(1)));
}

/// A kernel that has done two deletions of content, and answers what it is
/// asked of the first with `status`; and an organisation of `database`, whose
/// deletions they are, neither of them recorded.
pub(crate) async fn with_two_deletions(
    database: &PlatformDatabase,
    status: StatusCode,
) -> (LocalServer, OrganizationId) {
    let app = Router::new()
        .route(
            "/v1/content/itm_00000000000000000000000001",
            any(async move || refusal(status, "not_served")),
        )
        .fallback(async || refusal(StatusCode::NOT_FOUND, "not_found"));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let organization = database.store_organization("Northfield").await;
    for item in [1, 2] {
        // A lost deletion, older than the settling time, which a test cannot wait for.
        sqlx::query(
            "INSERT INTO content_deletions
               (organization_id, content_id, qti_identifier, actor, actor_id, asked_at)
             VALUES ($1, $2, 'mars', 'staff_member', gen_random_uuid(), now() - interval '1 hour')",
        )
        .bind(organization.uuid())
        .bind(format!("itm_{item:026}"))
        .execute(&database.pool)
        .await
        .expect("the deletion is stored");
    }
    (kernel, organization)
}

/// The deletions of content in `pool` that are not recorded.
pub(crate) async fn deletions_left(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT content_id FROM content_deletions ORDER BY content_id")
        .fetch_all(pool)
        .await
        .expect("the deletions")
}

/// What one run leaves of the deletions of [`with_two_deletions`], and whether
/// it fails.
async fn left_of_two_deletions(status: StatusCode) -> (Vec<String>, bool) {
    let database = PlatformDatabase::create().await;
    let (kernel, organization) = with_two_deletions(&database, status).await;
    let tenant = database.tenant(organization, kernel.url().as_str());

    let settled = deletion::settle_each(&tenant.await).await;

    (deletions_left(&database.pool).await, settled.is_err())
}

#[tokio::test]
async fn work_due_on_one_resource_the_kernel_refuses_or_fails_on_keeps_back_no_other() {
    let first = format!("itm_{:026}", 1);
    for status in [StatusCode::FORBIDDEN, StatusCode::INTERNAL_SERVER_ERROR] {
        let (left, has_failed) = left_of_two_deletions(status).await;

        assert_eq!((left, has_failed), (vec![first.clone()], false), "{status}");
    }
}

/// platform/operations#Credential refused while work is due
#[tokio::test]
async fn work_due_ends_with_the_first_resource_once_the_kernel_refuses_the_credential() {
    let (left, has_failed) = left_of_two_deletions(StatusCode::UNAUTHORIZED).await;

    assert_eq!((left.len(), has_failed), (2, true));
}

/// Whoever asks a kernel that is out of reach for each of many resources in
/// turn waits for each.
#[tokio::test]
async fn work_due_ends_with_the_first_resource_once_the_kernel_is_out_of_reach() {
    let (left, has_failed) = left_of_two_deletions(StatusCode::GATEWAY_TIMEOUT).await;

    assert_eq!((left.len(), has_failed), (2, true));
}

/// Asks an instance of the kernel at `kernel` to delete the item [`ITEM`], and
/// returns the status of its answer, and how many deletions it keeps. One kept
/// though the kernel did not carry it out would be recorded as made by who
/// asked for it, once another client of the kernel deletes the item.
async fn deleted_at(kernel: &str) -> (StatusCode, i64) {
    let instance = Instance::start(kernel).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    let path = format!("/v1/content/{ITEM}");
    let deleted = instance.delete(&path, &session).await;
    let kept = sqlx::query_scalar("SELECT count(*) FROM content_deletions")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the deletions");
    (deleted.status(), kept)
}

/// The item [`ITEM`] as the kernel holds it.
fn held_item() -> Value {
    answer(
        "ContentObject",
        json!({ "id": ITEM, "kind": "item", "title": "Moons" }),
    )
}

#[tokio::test]
async fn a_deletion_of_content_the_kernel_refuses_is_not_kept() {
    let content = get(async || Json(held_item()))
        .delete(async || refusal(StatusCode::FORBIDDEN, "missing_scope"));
    let app = Router::new()
        .route(&format!("/v1/content/{ITEM}"), content)
        .fallback(async || refusal(StatusCode::NOT_FOUND, "not_found"));
    let kernel = LocalServer::start(std::future::ready(app)).await;

    let deleted = deleted_at(kernel.url().as_str()).await;

    assert_eq!(deleted, (StatusCode::INTERNAL_SERVER_ERROR, 0));
}

/// The kernel tells of the item, and is gone before it is asked to delete it.
#[tokio::test]
async fn a_deletion_of_content_that_never_reaches_the_kernel_is_not_kept() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
    let listener = listener.expect("a port");
    let kernel = format!("http://{}", listener.local_addr().expect("its address"));
    let answers_once = async {
        let (mut connection, _) = listener.accept().await.expect("a connection");
        drop(listener);
        let read = connection.read(&mut [0; 4096]).await;
        assert!(read.is_ok_and(|read| read > 0), "a request arrives");
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close";
        let answer = format!("{head}\r\n\r\n{}", held_item());
        let sent = connection.write_all(answer.as_bytes()).await;
        sent.expect("the item is sent");
    };

    let (deleted, ()) = tokio::join!(deleted_at(&kernel), answers_once);

    assert_eq!(deleted, (StatusCode::SERVICE_UNAVAILABLE, 0));
}

/// An attempt in progress when the kernel lists those suspended, and
/// suspended when it lists those in progress.
///
/// platform/examinations#Closed on request
#[tokio::test]
async fn a_close_ends_an_attempt_suspended_while_the_open_ones_are_listed() {
    let terminated = Arc::new(AtomicUsize::new(0));
    let suspended = Arc::new(AtomicBool::new(false));
    let listed = async move |RawQuery(query): RawQuery| {
        let asks = |state: &str| query.as_deref().is_some_and(|query| query.contains(state));
        let is_suspended = suspended.fetch_or(asks("in_progress"), Ordering::SeqCst);
        let open = (asks("suspended") && is_suspended).then(|| attempt_in("suspended"));
        Json(json!({ "data": Vec::from_iter(open), "next_cursor": null }))
    };
    let ended = Arc::clone(&terminated);
    let kernel = LocalServer::start(async {
        Router::new()
            .route("/v1/deliveries/{delivery}/attempts", get(listed))
            .route(
                &format!("/v1/attempts/{ATTEMPT}/termination"),
                post(async move || {
                    ended.fetch_add(1, Ordering::SeqCst);
                    Json(attempt_in("completed"))
                }),
            )
    })
    .await;
    let client = Client::new(
        KernelUrl::new(kernel.url().clone()).expect("a kernel's URL"),
        ApiCredential::new(format!(
            "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
            "0f".repeat(32)
        ))
        .expect("an API credential"),
    );
    let delivery = DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned());
    closing::terminate_attempts(&client, ExaminationId::generate(), &delivery)
        .await
        .expect("the attempts are terminated");
    assert_eq!(terminated.load(Ordering::SeqCst), 1);
}

/// platform/admission#Earlier entry token after a readmission
#[tokio::test]
async fn a_browser_readmitted_over_while_its_token_is_issued_is_given_none() {
    let (asked, go, revoked) = (
        Arc::new(Notify::new()),
        Arc::new(Notify::new()),
        Arc::new(AtomicUsize::new(0)),
    );
    let (asking, going, revoking) = (asked.clone(), go.clone(), revoked.clone());
    let tokens = post(async move || {
        asking.notify_one();
        going.notified().await;
        Json(json!({ "token": "cst_1" }))
    })
    .delete(async move || {
        revoking.fetch_add(1, Ordering::Relaxed);
        StatusCode::NO_CONTENT
    });
    let app = Router::new()
        .route(
            &format!("/v1/attempts/{ATTEMPT}/candidate-session-tokens"),
            tokens,
        )
        .route(
            &format!("/v1/attempts/{ATTEMPT}"),
            get(async || Json(attempt_in("in_progress"))),
        )
        .route(
            "/v1/events",
            get(async || {
                tokio::time::sleep(Duration::from_millis(100)).await;
                Json(json!({ "data": [], "position": "1" }))
            }),
        );
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let (instance, organization, _, entries) = published_entries(kernel.url().as_str(), 1).await;
    let (entry, access_code) = &entries[0];
    let first = enter(&instance, access_code).await;
    admit(
        &instance,
        organization,
        *entry,
        Some(OffsetDateTime::now_utc()),
    )
    .await;
    let requesting = tokio::spawn(
        instance
            .request(Method::POST, "/v1/entry/candidate-session-tokens")
            .header(AUTHORIZATION, format!("Bearer {first}"))
            .send_checked(),
    );
    tokio::time::timeout(Duration::from_secs(10), asked.notified())
        .await
        .expect("the kernel is asked for a token");

    enter(&instance, access_code).await;
    admit(&instance, organization, *entry, None).await;
    go.notify_one();

    let answer = requesting.await.expect("the request runs");
    assert_eq!(
        answer.status(),
        StatusCode::UNAUTHORIZED,
        "{}",
        answer.text()
    );
    assert_eq!(code(&answer), json!("unauthenticated"));
    assert_eq!(revoked.load(Ordering::Relaxed), 1);
}

/// An instance holds the bytes of one package of the greatest length: the
/// second waits while the first, declared as long as that, arrives, and is
/// refused when the first takes longer.
///
/// platform/item-bank#Import without room
#[tokio::test]
async fn an_import_waits_for_room_while_another_arrives_and_is_then_refused() {
    let kernel = StandIn::start(
        StatusCode::UNPROCESSABLE_ENTITY,
        "application/problem+json",
        r#"{"status": 422, "code": "invalid_content", "detail": "refused"}"#,
    )
    .await;
    let instance = Instance::start(kernel.url().as_str()).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    let small = || {
        instance
            .with_session(Method::POST, "/v1/packages", &session)
            .header(CONTENT_TYPE, "application/zip")
            .body("PK")
    };
    let built = small().build().expect("the request");
    let address = instance.url().socket_addrs(|| None).expect("an address")[0];
    let mut slow = TcpStream::connect(address).await.expect("a connection");
    let length = 128 * 1024 * 1024;
    let own: String = built
        .headers()
        .iter()
        .map(|(name, value)| [name.as_str(), ": ", value.to_str().expect("text"), "\r\n"].concat())
        .collect();
    let head = format!(
        "POST /v1/packages HTTP/1.1\r\nhost: {address}\r\ncontent-length: {length}\r\n\
         expect: 100-continue\r\n{own}\r\n"
    );
    slow.write_all(head.as_bytes())
        .await
        .expect("the head is sent");
    // The server asks for the body once the handler reads it, which is after
    // it has taken its permits.
    let mut asked_for = [0; 25];
    slow.read_exact(&mut asked_for)
        .await
        .expect("the body is asked for");
    assert!(asked_for.starts_with(b"HTTP/1.1 100"));

    let started = Instant::now();
    let refused = small().send_checked().await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(code(&refused), json!("temporarily_unavailable"));
    assert_eq!(refused.headers()[RETRY_AFTER], "30");
    assert!(started.elapsed() >= Duration::from_secs(30));

    let mut third = tokio::spawn(small().send_checked());
    assert!(
        tokio::time::timeout(Duration::from_secs(1), &mut third)
            .await
            .is_err(),
        "the third import waits"
    );
    drop(slow);
    let answer = tokio::time::timeout(Duration::from_secs(10), third)
        .await
        .expect("the third import goes on")
        .expect("the request runs");
    assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(code(&answer), json!("invalid_content"));
}

/// The head of the answer to an export, with the stand-in kernel, which
/// answers it with `package`, and the instance that passes it on.
async fn exported(
    package: impl Fn() -> Response<Body> + Clone + Send + Sync + 'static,
) -> ((LocalServer, Instance), reqwest::Response) {
    let app = Router::new()
        .route("/v1/exports", post(async move || package()))
        .fallback(async || refusal(StatusCode::NOT_FOUND, "not_found"));
    let kernel = LocalServer::start(std::future::ready(app)).await;
    let instance = Instance::start_with_test_clock(kernel.url().as_str()).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    let head = instance
        .with_session(Method::POST, "/v1/exports", &session)
        .json(&json!({ "test": "tst_01m92pkxq2ebc9va3d6mefk9v4", "test_version": 1 }))
        .send()
        .await
        .expect("the head of the package");
    assert_eq!(head.status(), StatusCode::OK);
    ((kernel, instance), head)
}

/// A package of `length` bytes, if it states one, sent in `parts`.
fn package<S>(length: Option<u64>, parts: S) -> Response<Body>
where
    S: Stream<Item = io::Result<&'static str>> + Send + 'static,
{
    let head = Response::builder().header(CONTENT_TYPE, "application/zip");
    match length {
        Some(length) => head.header(CONTENT_LENGTH, length),
        None => head,
    }
    .body(Body::from_stream(parts))
    .expect("an answer")
}

/// A package of three parts of 2 bytes: the first at once, and each other
/// once `sent` gives a permit for it.
fn package_in_parts(sent: Arc<Semaphore>) -> impl Fn() -> Response<Body> + Clone + Send + Sync {
    move || {
        let sent = Arc::clone(&sent);
        let parts = stream::iter(0..3).then(move |part| {
            let sent = Arc::clone(&sent);
            async move {
                if part > 0 {
                    sent.acquire()
                        .await
                        .expect("the test sends the parts")
                        .forget();
                }
                Ok("PK")
            }
        });
        package(Some(6), parts)
    }
}

/// The exports that the audit trail of `instance` holds.
async fn exports_recorded(instance: &Instance) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action = 'content.export'")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the audit trail")
}

/// The instance holds no package, and one may take longer than any other
/// answer of the kernel, 30 seconds, while no part is 30 seconds late.
#[tokio::test]
async fn an_export_is_passed_on_as_the_kernel_sends_it() {
    let sent = Arc::new(Semaphore::new(0));
    let ((_kernel, instance), mut package) = exported(package_in_parts(Arc::clone(&sent))).await;

    assert_eq!(package.headers()[CONTENT_TYPE], "application/zip");
    assert_eq!(package.content_length(), Some(6));
    let first = package.chunk().await.expect("the first part");
    assert_eq!(first.as_deref(), Some(&b"PK"[..]));
    assert_eq!(exports_recorded(&instance).await, 1);
    for _ in 0..2 {
        instance.advance(Duration::from_secs(29)).await;
        sent.add_permits(1);
        let part = package.chunk().await.expect("the next part");
        assert_eq!(part.as_deref(), Some(&b"PK"[..]));
    }
    assert_eq!(package.chunk().await.expect("the end"), None);
}

/// platform/operations#Kernel that falls silent during an export
#[tokio::test]
async fn an_export_in_which_the_kernel_falls_silent_for_30_seconds_is_cut_off() {
    let ((_kernel, instance), mut package) =
        exported(package_in_parts(Arc::new(Semaphore::new(0)))).await;
    package.chunk().await.expect("the first part");

    instance.advance(Duration::from_secs(30)).await;

    let cut = package.bytes().await.expect_err("the package is not whole");
    assert!(
        !cut.is_timeout(),
        "the instance cuts it off, not the client: {cut}"
    );
}

/// A kernel that stops half-way closes the connection, whether it had stated
/// the length of the package or not: the client takes no part for the whole,
/// and the audit trail says what it asked for.
///
/// platform/operations#Kernel that stops during an export
/// platform/audit#Export that ends early
#[tokio::test]
async fn an_export_the_kernel_breaks_off_reaches_the_client_as_a_broken_transfer() {
    for length in [Some(6), None] {
        let stopped = Arc::new(Semaphore::new(0));
        let stops = Arc::clone(&stopped);
        let broken = move || {
            let stops = Arc::clone(&stops);
            let stop = async move {
                stops.acquire().await.expect("the test stops it").forget();
                Err(io::Error::other("the kernel stops"))
            };
            package(
                length,
                stream::once(async { Ok("PK") }).chain(stream::once(stop)),
            )
        };
        let ((_kernel, instance), mut package) = exported(broken).await;
        assert_eq!(package.content_length(), length);
        package.chunk().await.expect("the first part");

        stopped.add_permits(1);
        let received = package.bytes().await;

        assert!(received.is_err(), "{length:?}: {received:?}");
        let author = staff_member_id(&instance, "rina@example.org").await;
        let recorded: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT actor_id, resource FROM audit_records WHERE action = 'content.export'",
        )
        .fetch_all(&instance.database.pool)
        .await
        .expect("the audit trail");
        let [(actor, resource)] = &recorded[..] else {
            panic!("{length:?}: one export is recorded: {recorded:?}");
        };
        assert_eq!(StaffMemberId::from(*actor).to_string(), author);
        assert_eq!(resource, "tst_01m92pkxq2ebc9va3d6mefk9v4/versions/1");
    }
}

/// Tells that the answer which holds it is dropped.
struct Told(Arc<Notify>);

impl Drop for Told {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

/// platform/operations#Client that leaves during an export
#[tokio::test]
async fn an_export_whose_client_leaves_ends_the_kernels() {
    let ended = Arc::new(Notify::new());
    let ending = Arc::clone(&ended);
    let endless = move || {
        let told = Told(Arc::clone(&ending));
        let parts = stream::once(async { Ok("PK") }).chain(stream::pending());
        package(
            Some(6),
            parts.inspect(move |_| {
                let _held = &told;
            }),
        )
    };
    let ((_kernel, instance), mut package) = exported(endless).await;
    package.chunk().await.expect("the first part");
    let early = tokio::time::timeout(Duration::from_secs(1), ended.notified()).await;
    assert!(early.is_err(), "the kernel's answer goes on");

    drop(package);

    tokio::time::timeout(Duration::from_secs(10), ended.notified())
        .await
        .expect("the kernel's answer is given up");
    assert_eq!(exports_recorded(&instance).await, 1);
}
