//! The erasure of a candidate record: what is gone at once, here and in the
//! kernel, and its completion once the kernel reports the data removed,
//! whatever fails or stops meanwhile.

use std::sync::Arc;

use provatia_kernel_client::{
    AttemptId, CandidateId, EventQuery, EventType, EventWait, StartAttempt,
};
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_kernel_testing::{IssuedCredential, candidate_status};
use provatia_platform::access::Role;
use provatia_platform::database::Database;
use provatia_platform::following::{Following, follow_every_organization};
use provatia_platform::metrics::Lags;
use provatia_platform::worker::process_due;
use provatia_service::Background;
use provatia_service_testing::free_address;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked, kernel_at};
use crate::support::{
    Published, SCOPES, erasure_completed, every_row, kernel, marked_by_one, taken_attempt,
};

/// The answer to an erasure of the candidate record `record`.
async fn erase(instance: &Instance, session: &str, record: &str) -> Answer {
    instance
        .delete(&format!("/v1/candidate-records/{record}"), session)
        .await
}

/// The candidate record of the entry numbered `entry`, from 0, of
/// `published`, as an administrator reads it.
async fn record_of(published: &Published, entry: usize) -> Value {
    let entries = published.entries().await;
    let record = entries[entry]["candidate_record"]
        .as_str()
        .expect("a record");
    published
        .instance
        .get(
            &format!("/v1/candidate-records/{record}"),
            &published.session,
        )
        .await
        .json_with(StatusCode::OK)
}

/// The text of the member `name` of `value`.
fn text<'v>(value: &'v Value, name: &str) -> &'v str {
    value[name].as_str().expect("a member")
}

/// The resources of the `candidate.erased` events, with their actors.
async fn erased(instance: &Instance) -> Vec<(String, String)> {
    sqlx::query_as("SELECT actor, resource FROM events WHERE type = 'candidate.erased'")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the events")
}

/// An instance that reaches no kernel, with an organisation bound to a
/// tenant of the kernel under test; an administrator's staff session; and
/// the candidate record of Budi Santoso, erased.
async fn erased_without_a_kernel() -> (Instance, IssuedCredential, Value) {
    let unreachable = format!("http://{}", free_address());
    let instance = Instance::start(&unreachable).await;
    let credential = IssuedCredential::for_new_tenant("Northfield", &SCOPES).await;
    let organization = instance
        .database
        .bind_organization("Northfield Examinations Board", &credential.secret)
        .await;
    let session = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let record = instance
        .post(
            "/v1/candidate-records",
            &session,
            &json!({ "name": "Budi Santoso", "reference": "NISN-0042" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    let accepted = erase(&instance, &session, text(&record, "id")).await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let gone = instance
        .get(
            &format!("/v1/candidate-records/{}", text(&record, "id")),
            &session,
        )
        .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    (instance, credential, record)
}

/// The follower and the worker of another instance on the database of
/// `instance`, which reaches the kernel under test.
async fn reaching_the_kernel(instance: &Instance) -> [Background; 2] {
    let database = Database::open(instance.database.pool.clone())
        .await
        .expect("the outbox of another instance");
    let kernel = kernel_at(provatia_kernel_testing::kernel_url().as_str());
    let following = Following {
        database: database.clone(),
        kernel: kernel.clone(),
        descriptions: Arc::default(),
        numberings: Arc::default(),
        lags: Lags::default(),
    };
    [
        Background::start(follow_every_organization(following)),
        Background::start(process_due(database, kernel)),
    ]
}

/// Returns once the erasure of `record`, made to have been accepted long
/// enough ago for no admission to start an attempt, is complete, and fails
/// unless it leaves one event and no row with a text of `gone`.
async fn assert_completed(instance: &Instance, record: &str, gone: &[&str]) {
    erasure_completed(instance).await;
    assert_eq!(
        erased(instance).await,
        [("assessment_platform".to_owned(), record.to_owned())]
    );
    let rows = every_row(instance).await;
    for text in gone {
        assert!(!rows.contains(&text.to_lowercase()), "{text} stays");
    }
}

/// platform/candidates#Candidate with two entries
#[tokio::test]
async fn an_erased_record_takes_its_entries_and_its_result_and_leaves_the_others() {
    let published = Published::with_entries(2).await;
    let instance = &published.instance;
    let (budi, ani) = (
        record_of(&published, 0).await,
        record_of(&published, 1).await,
    );
    let second = published
        .another_examination("Planets, February", &[&budi["id"], &ani["id"]])
        .await;
    let second_entries = format!("/v1/examinations/{second}/entries");
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        let (_, attempt) = taken_attempt(&published, &entry_token).await;
        let attempt = attempt.as_str();
        published
            .kernel
            .terminate_attempt(&AttemptId::from(attempt.to_owned()), attempt)
            .await
            .expect("the attempt ends with a result");
    }
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    let accepted = erase(instance, &administrator, text(&budi, "id")).await;

    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    assert_eq!(
        erase(instance, &administrator, text(&budi, "id"))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let recorded: Vec<(String, String)> = sqlx::query_as(
        "SELECT actor, resource FROM audit_records WHERE action = 'candidate.erase'",
    )
    .fetch_all(&instance.database.pool)
    .await
    .expect("the audit trail");
    assert_eq!(
        recorded,
        [("staff_member".to_owned(), text(&budi, "id").to_owned())]
    );
    let first_entries = format!("/v1/examinations/{}/entries", published.examination);
    let results = format!("/v1/examinations/{}/results", published.examination);
    for path in [first_entries, second_entries, results] {
        let listed = instance
            .get(&path, &administrator)
            .await
            .json_with(StatusCode::OK);
        assert_eq!(listed["data"].as_array().map(Vec::len), Some(1), "{listed}");
        assert!(!listed.to_string().contains(text(&budi, "reference")));
        assert!(
            listed.to_string().contains(text(&ani, "reference")),
            "{listed}"
        );
    }
    for (record, attempts) in [(&budi, 0), (&ani, 1)] {
        let candidate = CandidateId::from(text(record, "candidate").to_owned());
        assert_eq!(published.attempts(Some(&candidate)).await.len(), attempts);
    }
}

/// platform/candidates#Open attempt
#[tokio::test]
async fn the_next_request_of_an_erased_candidate_is_refused() {
    let published = Published::with_entries(1).await;
    let record = record_of(&published, 0).await;
    let entry_token = published.started(published.entry()).await;
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", &entry_token)
        .await
        .json();
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    erase(&published.instance, &administrator, text(&record, "id")).await;

    assert_eq!(
        candidate_status(
            text(&access, "candidate_session_token"),
            &["v1", "attempts", text(&access, "attempt"), "state"]
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(published.attempts(None).await.len(), 0);
    assert_eq!(
        published
            .as_candidate(Method::GET, "/v1/entry", &entry_token)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

/// platform/candidates#Requests at the moment of an erasure
#[tokio::test]
async fn a_candidate_erased_as_they_take_the_attempt_is_refused_as_after() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let record = record_of(&published, 0).await;
    let entry_token = published.started(published.entry()).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let held = proxy.hold("/candidate-session-tokens");

    let (taken, erased) = tokio::join!(published.start(&entry_token), async {
        held.arrived().await;
        let erased = erase(&published.instance, &administrator, text(&record, "id")).await;
        held.release();
        erased
    });

    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    let refused = taken.json_with(StatusCode::UNAUTHORIZED);
    assert_eq!(refused["code"], "unauthenticated");
}

/// platform/candidates#Erasure completed
#[tokio::test]
async fn a_completed_erasure_leaves_the_candidate_in_no_row() {
    let (published, marker) = marked_by_one(1).await;
    let record = record_of(&published, 0).await;
    let pnp_document = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"/>"#;
    let path = format!("/v1/candidate-records/{}", text(&record, "id"));
    let changed = published
        .instance
        .patch(
            &path,
            &published.session,
            &json!({ "pnp_document": pnp_document }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let taken: Value = published.take(&marker).await.json();
    published
        .instance
        .post(
            &format!("/v1/responses/{}/marks", text(&taken, "id")),
            &marker,
            &json!({ "values": { "SCORE": 4 }, "comment": "Names the oxide" }),
        )
        .await
        .json_with(StatusCode::CREATED);
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let instance = &published.instance;
    instance
        .patch(
            "/v1/organization",
            &administrator,
            &json!({ "photo_retention_days": 30 }),
        )
        .await;
    let stored = instance
        .with_session(Method::PUT, &format!("{path}/photo"), &administrator)
        .header(CONTENT_TYPE, "image/png")
        .body(include_bytes!("../../../../content/planets/images/mars.png").to_vec())
        .send_checked()
        .await;
    assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());

    erase(instance, &administrator, text(&record, "id")).await;

    assert_completed(
        instance,
        text(&record, "id"),
        &[
            text(&record, "name"),
            text(&record, "reference"),
            text(&record, "candidate"),
            "access-for-all-pnp",
            "Names the oxide",
        ],
    )
    .await;
    let photos: i64 = sqlx::query_scalar("SELECT count(*) FROM candidate_photos")
        .fetch_one(&instance.database.pool)
        .await
        .expect("a count");
    assert_eq!(photos, 0);
}

/// platform/candidates#Kernel unreachable during an erasure
#[tokio::test]
async fn an_erasure_the_kernel_did_not_answer_completes_once_it_does() {
    let (instance, _, record) = erased_without_a_kernel().await;
    assert_eq!(erased(&instance).await, []);

    let _reaching = reaching_the_kernel(&instance).await;

    assert_completed(
        &instance,
        text(&record, "id"),
        &["Budi Santoso", "NISN-0042", text(&record, "candidate")],
    )
    .await;
}

#[tokio::test]
async fn an_erasure_whose_worker_stopped_after_the_kernels_answer_completes() {
    let (instance, credential, record) = erased_without_a_kernel().await;
    let requested: Uuid = sqlx::query_scalar("SELECT erasure_id FROM erasures")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the erasure");
    // The request a worker sends, whose answer it stops before recording.
    kernel(&credential)
        .erase_candidate(
            &CandidateId::from(text(&record, "candidate").to_owned()),
            &provatia_platform::id::ErasureId::from(requested).to_string(),
        )
        .await
        .expect("the kernel's answer");

    let _reaching = reaching_the_kernel(&instance).await;

    assert_completed(
        &instance,
        text(&record, "id"),
        &[text(&record, "candidate")],
    )
    .await;
}

/// platform/candidates#Attempt started during an erasure
#[tokio::test]
async fn an_attempt_started_for_a_record_erased_meanwhile_is_erased() {
    let published = Published::with_entries(1).await;
    let record = record_of(&published, 0).await;
    let candidate = CandidateId::from(text(&record, "candidate").to_owned());
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    erase(&published.instance, &administrator, text(&record, "id")).await;
    let removed = EventQuery {
        after: None,
        types: &[EventType::CandidateRemoved],
        wait: EventWait::MAX,
    };
    let first = published
        .kernel
        .read_events(&removed)
        .await
        .expect("the kernel's first removal");
    assert_eq!(first.data.len(), 1);
    // The start of an admission that read the record before its erasure.
    published
        .kernel
        .start_attempt(&published.delivery, &StartAttempt::of(&candidate))
        .await
        .expect("the attempt starts");
    assert_eq!(published.attempts(Some(&candidate)).await.len(), 1);
    assert_eq!(
        erased(&published.instance).await,
        [],
        "the erasure is not settled"
    );

    assert_completed(
        &published.instance,
        text(&record, "id"),
        &[candidate.as_str()],
    )
    .await;

    assert_eq!(published.attempts(Some(&candidate)).await.len(), 0);
}
