//! The engine's endpoints: access tokens, and the six operations of the
//! binding on a section scripted with two stages.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use provatia_service_testing::http_client;
use provatia_test_cat_engine::{CLIENT_ID, CLIENT_SECRET, Operation, TestCatEngine};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::{Client, basic, create_section, settings};

/// The test of interpretation INT-066 of the conformance suite.
/// The test of interpretation INT-069 of the conformance suite.
/// The test of interpretation INT-070 of the conformance suite.
/// The test of interpretation INT-071 of the conformance suite.
#[tokio::test]
async fn a_scripted_exchange_creates_a_section_and_a_session_takes_its_stages_until_it_ends() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;

    let (status, described) = client
        .send(Method::GET, &format!("sections/{section}"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        described["items"]["itemIdentifiers"],
        json!(["Q1", "Q2", "Q3"])
    );
    assert_eq!(
        described["section"]["sectionConfiguration"],
        json!(BASE64.encode(settings().to_json())),
        "the Section Data the section was created with"
    );

    let pnp = BASE64.encode("<access-for-all-pnp/>");
    let (status, created) = client
        .send(
            Method::POST,
            &format!("sections/{section}/sessions"),
            Some(json!({ "personalNeedsAndPreferences": pnp })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["nextItems"]["itemIdentifiers"], json!(["Q1"]));
    let session = created["sessionIdentifier"].as_str().expect("a session");
    let results = |state: &Value| {
        json!({
            "assessmentResult": { "itemResult": [{
                "identifier": "Q1",
                "datestamp": "2026-12-08T10:00:00Z",
                "sessionStatus": "final",
            }] },
            "sessionState": state,
        })
    };
    let path = format!("sections/{section}/sessions/{session}/results");
    let (status, second) = client
        .send(Method::POST, &path, Some(results(&created["sessionState"])))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(second["nextItems"]["itemIdentifiers"], json!(["Q2", "Q3"]));
    assert_eq!(
        second["assessmentResult"]["testResult"]["outcomeVariables"][0]["identifier"],
        "THETA"
    );
    let (status, ended) = client
        .send(Method::POST, &path, Some(results(&second["sessionState"])))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{ended}");
    assert_eq!(
        (ended.get("nextItems"), ended.get("sessionState")),
        (None, None),
        "the session ends after the last stage"
    );

    let (status, _) = client
        .send(
            Method::DELETE,
            &format!("sections/{section}/sessions/{session}"),
            None,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the engine ended the session"
    );

    let operations: Vec<(Operation, StatusCode)> = engine
        .received()
        .iter()
        .map(|received| (received.operation, received.status))
        .collect();
    assert_eq!(
        operations,
        [
            (Operation::Token, StatusCode::OK),
            (Operation::CreateSection, StatusCode::CREATED),
            (Operation::GetSection, StatusCode::OK),
            (Operation::CreateSession, StatusCode::CREATED),
            (Operation::SubmitResults, StatusCode::CREATED),
            (Operation::SubmitResults, StatusCode::CREATED),
            (Operation::EndSession, StatusCode::NOT_FOUND),
        ]
    );
    let created = &engine.received_for(Operation::CreateSession)[0];
    assert_eq!(created.body["personalNeedsAndPreferences"], json!(pnp));
}

/// The test of interpretation INT-070 of the conformance suite.
#[tokio::test]
async fn ending_a_session_and_its_section_makes_both_unknown() {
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
    let session_path = format!("sections/{section}/sessions/{session}");

    let (status, _) = client.send(Method::DELETE, &session_path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let results = json!({
        "assessmentResult": { "itemResult": [] },
        "sessionState": created["sessionState"],
    });
    let (status, _) = client
        .send(
            Method::POST,
            &format!("{session_path}/results"),
            Some(results),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = client
        .send(Method::DELETE, &format!("sections/{section}"), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, refused) = client
        .send(Method::GET, &format!("sections/{section}"), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        refused["imsx_codeMinor"]["imsx_codeMinorField"][0]["imsx_codeMinorFieldValue"],
        "unknownobject"
    );
}

#[tokio::test]
async fn results_with_a_session_state_other_than_the_last_one_returned_are_refused() {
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
    let results = json!({
        "assessmentResult": { "itemResult": [] },
        "sessionState": "an earlier state",
    });
    let (status, refused) = client
        .send(
            Method::POST,
            &format!("sections/{section}/sessions/{session}/results"),
            Some(results),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused["imsx_codeMinor"]["imsx_codeMinorField"][0]["imsx_codeMinorFieldValue"],
        "invaliddata"
    );
}

#[tokio::test]
async fn a_session_whose_pnp_document_is_not_base64_and_an_incomplete_item_result_are_refused() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let section = create_section(&client, &settings()).await;
    let sessions = format!("sections/{section}/sessions");
    let pnp =
        json!({ "personalNeedsAndPreferences": "<accessForAllPersonalNeedsAndPreferences/>" });
    let (status, refused) = client.send(Method::POST, &sessions, Some(pnp)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    let (_, created) = client.send(Method::POST, &sessions, Some(json!({}))).await;
    let session = created["sessionIdentifier"].as_str().expect("a session");
    let results = json!({
        "assessmentResult": {
            "itemResult": [{ "identifier": "Q1", "datestamp": "2026-12-08T10:00:00Z" }],
        },
        "sessionState": created["sessionState"],
    });
    let (status, refused) = client
        .send(
            Method::POST,
            &format!("{sessions}/{session}/results"),
            Some(results),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert_eq!(
        refused["imsx_codeMinor"]["imsx_codeMinorField"][0]["imsx_codeMinorFieldValue"],
        "invaliddata"
    );
}

#[tokio::test]
async fn credentials_sent_without_the_encoding_of_rfc_6749_are_refused() {
    let engine = TestCatEngine::start().await;
    let response = http_client()
        .post(engine.token_url())
        .basic_auth(CLIENT_ID, Some(CLIENT_SECRET))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await
        .expect("the token endpoint answers");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let refused: Value = response.json().await.expect("an error response");
    assert_eq!(refused["error"], "invalid_client");
}

#[tokio::test]
async fn an_operation_without_a_valid_access_token_is_refused() {
    let engine = TestCatEngine::start().await;
    let client = Client {
        token: "an access token the engine never issued".to_owned(),
        ..Client::of(&engine).await
    };
    let (status, refused) = client.send(Method::POST, "sections", Some(json!({}))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused["imsx_codeMinor"]["imsx_codeMinorField"][0]["imsx_codeMinorFieldValue"],
        "unauthorisedrequest"
    );
}

#[tokio::test]
async fn authentication_schemes_are_read_ignoring_case() {
    let engine = TestCatEngine::start().await;
    let response = http_client()
        .post(engine.token_url())
        .header(
            "Authorization",
            basic(CLIENT_ID, CLIENT_SECRET).replacen("Basic", "bASIC", 1),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await
        .expect("the token endpoint answers");
    assert_eq!(response.status(), StatusCode::OK);
    let granted: Value = response.json().await.expect("a token response");
    let token = granted["access_token"].as_str().expect("an access token");
    let created = http_client()
        .post(
            engine
                .url()
                .join("ims/cat/v1p0/sections")
                .expect("the path joins"),
        )
        .header("Authorization", format!("bEARER {token}"))
        .json(&json!({ "sectionConfiguration": BASE64.encode(settings().to_json()) }))
        .send()
        .await
        .expect("the engine answers");
    assert_eq!(created.status(), StatusCode::CREATED);
}

/// The test of interpretation INT-067 of the conformance suite.
#[tokio::test]
async fn an_access_token_request_without_a_scope_or_with_an_unknown_one_is_granted() {
    let engine = TestCatEngine::start().await;
    for (body, scope) in [
        ("grant_type=client_credentials", None),
        (
            "grant_type=client_credentials&scope=unknown",
            Some(json!("unknown")),
        ),
    ] {
        let response = http_client()
            .post(engine.token_url())
            .header("Authorization", basic(CLIENT_ID, CLIENT_SECRET))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .expect("the token endpoint answers");
        assert_eq!(response.status(), StatusCode::OK, "{body}");
        let granted: Value = response.json().await.expect("a token response");
        assert_eq!(granted["token_type"], "bearer");
        assert_eq!(granted.get("scope"), scope.as_ref(), "{body}");
    }
}

/// The test of interpretation INT-068 of the conformance suite.
#[tokio::test]
async fn section_data_whose_metadata_is_not_an_object_is_refused() {
    let engine = TestCatEngine::start().await;
    let client = Client::of(&engine).await;
    let configuration = BASE64.encode(settings().to_json());
    let (status, _) = client
        .send(
            Method::POST,
            "sections",
            Some(json!({
                "sectionConfiguration": configuration,
                "qtiMetadata": BASE64.encode(r#"{"itemTemplate": false}"#),
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = client
        .send(
            Method::POST,
            "sections",
            Some(json!({
                "sectionConfiguration": configuration,
                "qtiMetadata": { "itemTemplate": false },
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn results_repeated_with_the_session_state_they_carried_are_answered_again() {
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
    let path = format!("sections/{section}/sessions/{session}/results");
    let results = json!({
        "assessmentResult": { "itemResult": [] },
        "sessionState": created["sessionState"],
    });
    let (status, first) = client
        .send(Method::POST, &path, Some(results.clone()))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, repeated) = client.send(Method::POST, &path, Some(results)).await;
    assert_eq!((status, &repeated), (StatusCode::CREATED, &first));
    let next = json!({
        "assessmentResult": { "itemResult": [] },
        "sessionState": first["sessionState"],
    });
    let (status, ended) = client.send(Method::POST, &path, Some(next)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        ended.get("nextItems"),
        None,
        "the last stage ends the session"
    );
}
