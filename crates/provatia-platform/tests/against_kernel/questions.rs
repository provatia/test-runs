//! Questions written and read: stored whole and once, scored as they state,
//! shown in their language, and recorded without a word of them.

use std::time::Duration;

use provatia_kernel_client::ContentQuery;
use provatia_kernel_testing::IssuedCredential;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::changed_questions::change;
use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{
    PreviewAttempt, Unserved, kernel, read, send, signed_in, signed_in_to, within, work_due,
};

/// The question of the red planet, as a request states it.
pub(crate) fn red_planet() -> Value {
    json!({
        "kind": "one_answer",
        "language": "en",
        "text": "<p>Which planet is known as the red planet?</p>",
        "options": [
            { "id": "A", "text": "Venus" },
            { "id": "B", "text": "Mars" },
            { "id": "C", "text": "Jupiter" },
            { "id": "D", "text": "Saturn" },
        ],
        "right": "B",
    })
}

/// The answer to a request with `session` to create `question`, under the
/// idempotency key `key`.
pub(crate) async fn create(
    instance: &Instance,
    session: &str,
    question: &Value,
    key: &str,
) -> Answer {
    instance
        .with_session(Method::POST, "/v1/questions", session)
        .header("idempotency-key", key)
        .json(question)
        .send_checked()
        .await
}

/// `question` created with `session`, which must succeed.
pub(crate) async fn created(instance: &Instance, session: &str, question: &Value) -> Value {
    let answer = create(instance, session, question, "question").await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    answer.json()
}

/// The items `session` is listed.
async fn items(instance: &Instance, session: &str) -> Vec<Value> {
    let listed = read(instance, session, "/v1/content?kind=item").await;
    listed["data"].as_array().expect("a page").clone()
}

/// A test assembled with `session` of the item `item` alone.
pub(crate) async fn test_of(instance: &Instance, session: &str, item: &Value) -> Value {
    let assembly = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Planets",
            "sections": [{ "title": "Planets", "items": [{ "item": item }] }],
        }],
    });
    let request = (Method::POST, "/v1/tests");
    send(
        instance,
        session,
        request,
        Some(&assembly),
        StatusCode::CREATED,
    )
    .await
}

/// The action and the resource of each record of a question in the audit
/// trail, in its order.
pub(crate) async fn recorded(instance: &Instance, session: &str) -> Vec<(String, String)> {
    let trail = read(instance, session, "/v1/audit-records").await;
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    trail["data"]
        .as_array()
        .expect("the records")
        .iter()
        .map(|record| (text(&record["action"]), text(&record["resource"])))
        .filter(|(action, _)| action.starts_with("content.write"))
        .collect()
}

/// The identifiers of the content the kernel, asked with `credential`, holds.
async fn held(credential: &IssuedCredential) -> Vec<String> {
    let page = kernel(credential)
        .list_content(&ContentQuery::default())
        .await
        .expect("the content");
    page.data
        .into_iter()
        .map(|content| content.id.as_str().to_owned())
        .collect()
}

/// platform/questions#Question of four options
/// platform/questions#Title from the text
#[tokio::test]
async fn a_question_is_an_item_that_scores_its_right_option_and_is_read_as_it_was_written() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let stored = created(&instance, &session, &red_planet()).await;

    let title = "Which planet is known as the red planet?";
    let mut question = red_planet();
    question["title"] = json!(title);
    question["points"] = json!(1);
    assert_eq!(
        stored,
        json!({
            "id": stored["id"],
            "version": 1,
            "root": stored["root"],
            "path": stored["path"],
            "question": question,
        })
    );
    let id = stored["id"].as_str().expect("an identifier");
    for path in [
        format!("/v1/questions/{id}"),
        format!("/v1/questions/{id}?version=1"),
    ] {
        assert_eq!(read(&instance, &session, &path).await, stored);
    }
    let listed = items(&instance, &session).await;
    let [listed] = listed.as_slice() else {
        panic!("one item is listed: {listed:?}")
    };
    assert_eq!(
        (&listed["id"], &listed["version"], &listed["title"]),
        (&stored["id"], &json!(1), &json!(title))
    );

    let test = test_of(&instance, &session, &stored["id"]).await;
    for (choice, score) in [("B", 1.0), ("A", 0.0)] {
        let attempt = PreviewAttempt::start(&instance, &session, &test, 1).await;
        attempt.answer("I1", choice).await;
        let outcomes = attempt.ended(&credential).await;
        assert_eq!(
            outcomes["SCORE"]["base"]["float"],
            json!(score),
            "{choice}: {outcomes}"
        );
    }

    let version = format!("{id}/versions/1");
    assert_eq!(
        recorded(&instance, &session).await,
        [("content.write".to_owned(), version)]
    );
    let state: Value = sqlx::query_scalar(
        "SELECT state FROM events WHERE type = 'content.versioned' AND resource = $1",
    )
    .bind(id)
    .fetch_one(&instance.database.pool)
    .await
    .expect("the event");
    assert_eq!(
        state,
        json!({ "kind": "item", "qti_identifier": listed["qti_identifier"], "version": 1 })
    );
}

/// platform/questions#Creation repeated
#[tokio::test]
async fn a_creation_repeated_with_its_key_is_answered_with_the_question_it_made() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let first = created(&instance, &session, &red_planet()).await;
    assert_eq!(created(&instance, &session, &red_planet()).await, first);
    assert_eq!(items(&instance, &session).await.len(), 1);
    assert_eq!(recorded(&instance, &session).await.len(), 1);

    let mut other = red_planet();
    other["right"] = json!("A");
    let refused = create(&instance, &session, &other, "question").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "idempotency_key_reused");

    let path = format!(
        "/v1/content/{}",
        first["id"].as_str().expect("an identifier")
    );
    let deleted = instance
        .with_session(Method::DELETE, &path, &session)
        .send_checked()
        .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let repeated = create(&instance, &session, &red_planet(), "question").await;
    assert_eq!(repeated.status(), StatusCode::NOT_FOUND);
}

/// platform/questions#Kernel gone half-way
#[tokio::test]
async fn a_question_whose_kernel_went_half_way_is_stored_once_by_a_repeat() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    proxy.stop_after("/roots", 1);
    let failed = create(&instance, &session, &red_planet(), "question").await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    proxy.restart();
    assert_eq!(items(&instance, &session).await, Vec::<Value>::new());

    let stored = created(&instance, &session, &red_planet()).await;
    let listed = items(&instance, &session).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["id"], stored["id"]);

    // The kernel reads the version changed, and is gone before the next.
    let mut changed = red_planet();
    changed["title"] = json!("The red planet");
    let item = (&stored["id"], 1);
    proxy.stop_after("/versions/1", 1);
    let failed = change(&instance, &session, item, &changed, "changed").await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    proxy.restart();
    assert_eq!(items(&instance, &session).await[0]["version"], 1);
    for _ in 0..2 {
        let repeated = change(&instance, &session, item, &changed, "changed").await;
        assert_eq!(
            repeated.status(),
            StatusCode::CREATED,
            "{}",
            repeated.text()
        );
        assert_eq!(repeated.json::<Value>()["version"], 2);
    }
    assert_eq!(items(&instance, &session).await[0]["version"], 2);
}

/// platform/audit#Question whose outcome is not known
#[tokio::test]
async fn a_question_whose_record_failed_is_stored_once_and_recorded_as_asked() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let me = read(&instance, &session, "/v1/me").await;
    let fail = async |key: &str| {
        instance
            .database
            .fail_commits_writing("audit_records")
            .await;
        let failed = create(&instance, &session, &red_planet(), key).await;
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
        instance
            .database
            .allow_commits_writing("audit_records")
            .await;
    };
    fail("repeated").await;
    let repeated = create(&instance, &session, &red_planet(), "repeated").await;
    assert_eq!(repeated.status(), StatusCode::CREATED);
    assert_eq!(items(&instance, &session).await.len(), 1);

    fail("lost").await;
    // A record left 2 minutes ago, which no test may wait for.
    sqlx::query("UPDATE unconfirmed_records SET recorded_at = recorded_at - interval '2 minutes'")
        .execute(&instance.database.pool)
        .await
        .expect("the record of 2 minutes ago");
    work_due(&instance, "unconfirmed_records").await;
    within(Duration::from_secs(60), || async {
        recorded(&instance, &session).await.len() == 2
    })
    .await;
    let path = "/v1/audit-records?action=content.write_unconfirmed";
    let trail = read(&instance, &session, path).await;
    let [record] = trail["data"].as_array().expect("a page").as_slice() else {
        panic!("one record: {trail}")
    };
    assert_eq!(record["actor"], me["id"]);
    let organization = record["resource"].as_str().expect("a resource");
    assert!(organization.starts_with("org_"), "{organization}");
}

/// platform/questions#Question in Arabic
#[tokio::test]
async fn a_question_in_arabic_is_marked_as_arabic_and_runs_from_right_to_left() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let mut question = red_planet();
    question["language"] = json!("ar");
    question["text"] = json!("<p>أي كوكب يعرف بالكوكب الأحمر؟</p>");
    question["options"][1]["text"] = json!("المريخ");
    let stored = created(&instance, &session, &question).await;
    let test = test_of(&instance, &session, &stored["id"]).await;
    let attempt = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let shown = attempt.item().await;
    let markup = shown["markup"].as_str().expect("the item's markup");
    assert!(markup.contains(r#" xml:lang="ar""#), "{markup}");
    assert!(markup.contains(r#"<qti-item-body dir="rtl">"#), "{markup}");
}

/// platform/item-bank#Question previewed before it is saved
#[tokio::test]
async fn an_unsaved_question_is_answered_in_a_preview_and_listed_nowhere() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let previewed = json!({ "question": red_planet() });
    let attempt = PreviewAttempt::of(&instance, &session, &previewed).await;
    attempt.answer("I1", "B").await;
    assert_eq!(items(&instance, &session).await, Vec::<Value>::new());

    let item = held(&credential).await.remove(0);
    let path = format!("/v1/questions/{item}");
    for path in [path.clone(), format!("{path}?version=1")] {
        let read = instance
            .with_session(Method::GET, &path, &session)
            .send_checked()
            .await;
        assert_eq!(read.status(), StatusCode::NOT_FOUND);
    }
    let outcomes = attempt.ended(&credential).await;
    assert_eq!(outcomes["SCORE"]["base"]["float"], json!(1.0), "{outcomes}");

    let mut refused = red_planet();
    refused["right"] = json!("E");
    let refused = instance
        .with_session(Method::POST, "/v1/previews", &session)
        .json(&json!({ "question": refused }))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["errors"][0]["field"], "/question/right");
}

/// platform/item-bank#Preview of an unsaved question left open
#[tokio::test]
async fn the_item_of_a_preview_left_open_goes_with_it() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let previewed = json!({ "question": red_planet() });
    PreviewAttempt::of(&instance, &session, &previewed).await;
    assert_eq!(held(&credential).await.len(), 2, "its item and its test");

    // A day, which no test may wait for.
    sqlx::query("UPDATE previews SET started_at = $1 - interval '24 hours'")
        .bind(OffsetDateTime::now_utc())
        .execute(&instance.database.pool)
        .await
        .expect("the preview began a day ago");
    within(Duration::from_secs(120), || async {
        work_due(&instance, "previews").await;
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM previews")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the previews");
        left == 0
    })
    .await;
    assert_eq!(held(&credential).await, Vec::<String>::new());
}

/// platform/item-bank#Preview of an unsaved question left open
#[tokio::test]
async fn the_item_of_a_preview_whose_test_the_kernel_never_made_goes_with_it() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, credential) = signed_in_to(instance, &[Role::Author]).await;
    proxy.stop_after("/items", 1);
    let failed = instance
        .with_session(Method::POST, "/v1/previews", &session)
        .json(&json!({ "question": red_planet() }))
        .send_checked()
        .await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(held(&credential).await.len(), 1, "its item");
    proxy.restart();
    within(Duration::from_secs(60), || async {
        work_due(&instance, "previews").await;
        held(&credential).await.is_empty()
    })
    .await;
}
