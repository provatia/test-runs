//! `TestCatEngine`: the injections that make the engine answer otherwise
//! than as scripted, an error status and an answer a client cannot accept,
//! and the answers it holds until a test releases them.

use std::time::Duration;

use provatia_test_cat_engine::{Injection, Operation, SectionSettings, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::json;

use crate::support::{Client, create_section, settings};

/// How long a test waits for the engine to receive a request.
const WAIT: Duration = Duration::from_secs(10);

#[tokio::test]
async fn a_held_answer_is_decided_at_once_and_sent_once_released() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    engine.hold(Operation::CreateSession);
    let path = format!("sections/{section}/sessions");
    let sending =
        tokio::spawn(async move { client.send(Method::POST, &path, Some(json!({}))).await });
    assert_eq!(
        engine
            .received_until(Operation::CreateSession, 1)
            .await
            .len(),
        1
    );
    assert_eq!(
        engine.running_sessions(),
        ["session-2"],
        "the engine created the session before it holds the answer"
    );
    assert!(!sending.is_finished(), "the answer is held");
    engine.release(Operation::CreateSession);
    let (status, created) = tokio::time::timeout(WAIT, sending)
        .await
        .expect("the released answer is sent")
        .expect("the request completes");
    assert_eq!(
        (status, &created["sessionIdentifier"]),
        (StatusCode::CREATED, &json!("session-2"))
    );
}

#[tokio::test]
async fn a_release_before_the_request_lets_its_answer_go_at_once() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    engine.hold(Operation::GetSection);
    engine.release(Operation::GetSection);
    let (status, described) = tokio::time::timeout(
        WAIT,
        client.send(Method::GET, &format!("sections/{section}"), None),
    )
    .await
    .expect("the answer released before is sent");
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        described["items"]["itemIdentifiers"],
        json!(["Q1", "Q2", "Q3"])
    );
}

#[tokio::test]
async fn a_section_that_holds_its_stages_answers_once_its_operation_is_released_over_http() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let held = SectionSettings {
        held: true,
        ..settings()
    };
    let section = create_section(&client, &held).await;
    let path = format!("sections/{section}/sessions");
    let sending =
        tokio::spawn(async move { client.send(Method::POST, &path, Some(json!({}))).await });
    assert_eq!(
        engine
            .received_until(Operation::CreateSession, 1)
            .await
            .len(),
        1
    );
    assert!(!sending.is_finished(), "the stage is held");
    let http = provatia_service_testing::http_client();
    let release = |operation: &str| {
        http.post(
            engine
                .url()
                .join(&format!("operations/{operation}/release"))
                .expect("the path joins"),
        )
        .send()
    };
    let unknown = release("deleteEverything")
        .await
        .expect("the engine answers");
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    let released = release("createSession").await.expect("the engine answers");
    assert_eq!(released.status(), StatusCode::NO_CONTENT);
    let (status, _) = tokio::time::timeout(WAIT, sending)
        .await
        .expect("the released stage is sent")
        .expect("the request completes");
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn an_injected_status_answers_once_and_changes_nothing() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    engine.inject(
        Operation::CreateSession,
        [Injection::Status(StatusCode::INTERNAL_SERVER_ERROR)],
    );
    let path = format!("sections/{section}/sessions");
    let (status, failed) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        failed["imsx_codeMinor"]["imsx_codeMinorField"][0]["imsx_codeMinorFieldValue"],
        "internal_server_error"
    );
    let (status, created) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        created["sessionIdentifier"], "session-2",
        "the failed request created no session"
    );
}

#[tokio::test]
async fn a_status_injected_over_http_answers_the_next_request_of_its_operation_once() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    let http = provatia_service_testing::http_client();
    let inject = |operation: &str, body: serde_json::Value| {
        http.post(
            engine
                .url()
                .join(&format!("operations/{operation}/injections"))
                .expect("the path joins"),
        )
        .json(&body)
        .send()
    };
    let unknown = inject("deleteEverything", json!({ "status": 503 }))
        .await
        .expect("the engine answers");
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    for body in [
        json!({ "status": 200 }),
        json!({ "status": "503" }),
        json!({}),
    ] {
        let refused = inject("createSession", body.clone())
            .await
            .expect("the engine answers");
        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body} names no error status"
        );
    }
    let injected = inject("createSession", json!({ "status": 503 }))
        .await
        .expect("the engine answers");
    assert_eq!(injected.status(), StatusCode::NO_CONTENT);
    let path = format!("sections/{section}/sessions");
    let (status, _) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, created) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(
        (status, &created["sessionIdentifier"]),
        (StatusCode::CREATED, &json!("session-2"))
    );
}

#[tokio::test]
async fn an_injected_answer_is_sent_with_the_status_of_success_and_changes_nothing() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    let (_, created) = client
        .send(
            Method::POST,
            &format!("sections/{section}/sessions"),
            Some(json!({})),
        )
        .await;
    let session = created["sessionIdentifier"].as_str().expect("a session");
    let outside = json!({ "nextItems": { "itemIdentifiers": ["Q9"] }, "sessionState": "state-9" });
    engine.inject(
        Operation::SubmitResults,
        [Injection::Answer(outside.clone())],
    );
    let results = json!({
        "assessmentResult": { "itemResult": [] },
        "sessionState": created["sessionState"],
    });
    let path = format!("sections/{section}/sessions/{session}/results");
    let (status, answered) = client
        .send(Method::POST, &path, Some(results.clone()))
        .await;
    assert_eq!((status, answered), (StatusCode::CREATED, outside));
    let (status, next) = client.send(Method::POST, &path, Some(results)).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "the session state is still the first"
    );
    assert_eq!(next["nextItems"]["itemIdentifiers"], json!(["Q2", "Q3"]));
}

#[tokio::test]
async fn a_request_whose_answer_is_lost_is_done_and_answered_with_the_status() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    engine.inject(
        Operation::CreateSession,
        [Injection::Lost(StatusCode::BAD_GATEWAY)],
    );
    let path = format!("sections/{section}/sessions");
    let (status, _) = client.send(Method::POST, &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(engine.running_sessions(), ["session-2"]);
}

#[tokio::test]
async fn a_standing_injection_answers_every_request_until_it_is_cleared() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    engine.inject(
        Operation::EndSection,
        [Injection::Status(StatusCode::BAD_GATEWAY)],
    );
    engine.inject_always(
        Operation::EndSection,
        Injection::Status(StatusCode::SERVICE_UNAVAILABLE),
    );
    let path = format!("sections/{section}");
    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(client.send(Method::DELETE, &path, None).await.0);
    }
    engine.clear(Operation::EndSection);
    statuses.push(client.send(Method::DELETE, &path, None).await.0);
    assert_eq!(
        statuses,
        [
            StatusCode::BAD_GATEWAY,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::NO_CONTENT,
        ]
    );
    let recorded: Vec<StatusCode> = engine
        .received_for(Operation::EndSection)
        .iter()
        .map(|received| received.status)
        .collect();
    assert_eq!(recorded, statuses);
}

#[tokio::test]
async fn an_injected_status_of_the_token_endpoint_is_an_oauth_error_response() {
    let engine = TestCatEngine::start().await;
    engine.inject(
        Operation::Token,
        [Injection::Status(StatusCode::BAD_REQUEST)],
    );
    let response = provatia_service_testing::http_client()
        .post(engine.token_url())
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await
        .expect("the token endpoint answers");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let refused: serde_json::Value = response.json().await.expect("an error response");
    assert_eq!(refused["error"], "invalid_request");
}
