//! How the client builds its requests and reads the kernel's answers.

use std::time::Duration;

use axum::Router;
use axum::response::Redirect;
use provatia_kernel_client::{
    ANY_TAG, AttemptId, AttemptQuery, AttemptState, CandidateId, Client, CreateDelivery, Cursor,
    DeliveryEnd, DeliveryQuery, DeliveryState, EarlierTokens, EventPosition, EventQuery, EventType,
    EventWait, ItemId, OutcomeScore, ProblemCode, QtiValue, RequestError, ResultQuery,
    ReviewPolicy, RoleView, StartAttempt, SupplyScores, TestId, TestQuery, UpdateDelivery,
};
use provatia_service_testing::{LocalServer, StandIn, free_address};
use reqwest::{StatusCode, Url};
use serde_json::error::Category;
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::time::timeout;

use crate::support::{DELIVERY, client, client_of, delivery};

/// The identifier of an attempt of [`DELIVERY`].
fn attempt() -> AttemptId {
    AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned())
}

/// An item.
fn item() -> ItemId {
    ItemId::from("itm_01m92px12tetsrnqd61a3davm3".to_owned())
}

#[tokio::test]
async fn a_request_goes_to_v1_under_the_path_of_the_kernels_url() {
    let kernel = StandIn::start(StatusCode::OK, "application/json", DELIVERY).await;
    client_of(&kernel, "provatia/")
        .get_delivery(&delivery())
        .await
        .expect("a delivery");
    assert_eq!(
        kernel.requests(),
        ["/provatia/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29"]
    );
}

/// kernel/api-conventions#Attempt started through the Rust client library
#[tokio::test]
async fn a_started_attempt_is_returned_as_the_kernel_answers_it() {
    let kernel = StandIn::start(
        StatusCode::CREATED,
        "application/json",
        br#"{ "attempt": { "id": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "candidate-7f3a", "state": "in_progress", "created_at": "2026-12-05T09:12:08.733905Z", "items_presented": 0, "items_responded": 0, "remaining_times": [] },
              "candidate_session_token": { "token": "<candidate session token>" } }"#
            .to_vec(),
    )
    .await;
    let started = client_of(&kernel, "")
        .start_attempt(
            &delivery(),
            &StartAttempt::of(&CandidateId::from("candidate-7f3a".to_owned())),
        )
        .await
        .expect("an attempt");
    assert_eq!(
        (
            started.attempt.id.as_str(),
            started.candidate_session_token.token.as_str()
        ),
        (
            "att_01m92qk88xekcvsskd1yrmwf1d",
            "<candidate session token>"
        )
    );
    let path = "/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29/attempts";
    assert_eq!(kernel.requests(), [path]);
    assert_eq!(kernel.bodies(path), [r#"{"candidate":"candidate-7f3a"}"#]);
}

#[tokio::test]
async fn a_read_of_the_event_log_names_its_position_types_and_wait() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "data": [], "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d" }"#.to_vec(),
    )
    .await;
    let after = EventPosition::from("5k2m9q7v1h3x8c0t4w6r2n8p1d".to_owned());
    client_of(&kernel, "")
        .read_events(&EventQuery {
            after: Some(&after),
            types: &[EventType::ResultFinalized],
            wait: EventWait::from_seconds(1).expect("a wait"),
        })
        .await
        .expect("a page");
    assert_eq!(
        kernel.requests(),
        ["/v1/events?limit=100&after=5k2m9q7v1h3x8c0t4w6r2n8p1d&types=result.finalized&wait=1"]
    );
}

#[tokio::test]
async fn an_erasure_s_event_is_read_without_an_identifier_and_with_its_attempts() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "data": [{ "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d", "type": "candidate.erased",
              "occurred_at": "2026-12-05T10:02:11.402116Z",
              "resource": { "type": "candidate" },
              "state": { "erasure": "ers_01m92r3fq8e1ab6n6ekr2wq0vd",
                         "attempts": ["att_01m92qk88xekcvsskd1yrmwf1d"] } }],
              "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d" }"#
            .to_vec(),
    )
    .await;
    let page = client_of(&kernel, "")
        .read_events(&EventQuery::default())
        .await
        .expect("a page");
    assert_eq!(page.data[0].resource.id, None);
    assert_eq!(
        page.data[0].state.attempts,
        [AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned())]
    );
}

#[tokio::test]
async fn a_result_over_a_mebibyte_and_the_item_that_makes_it_so_are_read() {
    let item = format!(
        r#"{{ "key": "I1", "item": "itm_01m92px12tetsrnqd61a3davm3", "delivered_version": 1, "scored_version": 1,
              "outcomes": {{}}, "responses": {{}}, "template_values": {{}},
              "num_attempts": 1, "comment": "{}", "duration": 42.5 }}"#,
        "x".repeat(2 * 1024 * 1024)
    );
    let result = format!(
        r#"{{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d",
              "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "status": "final", "revision": 1,
              "reason": "completion", "revised_at": "2026-12-05T09:31:44.102411Z",
              "created_at": "2026-12-05T09:31:44.102411Z",
              "test_outcomes": {{}}, "items": [{item}] }}"#
    );
    let kernel = StandIn::start(StatusCode::OK, "application/json", result.into_bytes()).await;
    let client = client_of(&kernel, "");
    let result = client.get_result(&attempt()).await.expect("a result");
    assert_eq!(result.delivery, delivery());
    let value = QtiValue(json!({ "base": { "float": 4.0 } }));
    let scores = SupplyScores {
        scorer: "rsp_01",
        explanation: None,
        scores: &[OutcomeScore {
            key: Some("I1"),
            outcome: "SCORE",
            value: &value,
        }],
    };
    let revised = client
        .supply_external_scores(&attempt(), &scores, "score-1")
        .await
        .expect("the revised result");
    assert_eq!(revised.delivery, delivery());

    let item = format!(
        r#"{{ "key": "I1", "markup": "<qti-assessment-item/>", "stimuli": [],
              "responses": {{ "RESPONSE": {{ "base": {{ "string": "{}" }} }} }},
              "outcomes": {{}}, "awaiting_scores": ["SCORE"] }}"#,
        "x".repeat(2 * 1024 * 1024)
    );
    let kernel = StandIn::start(StatusCode::OK, "application/json", item.into_bytes()).await;
    let item = client_of(&kernel, "")
        .get_result_item(&attempt(), "I1", RoleView::Scorer)
        .await
        .expect("an item");
    assert_eq!(item.key, "I1");
}

/// A result of 40 MiB, whose one item holds an essay.
fn long_result() -> String {
    format!(
        r#"{{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d",
              "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "status": "final", "revision": 1,
              "reason": "completion", "revised_at": "2026-12-05T09:31:44.102411Z",
              "created_at": "2026-12-05T09:31:44.102411Z", "test_outcomes": {{}},
              "items": [{{ "key": "I1", "item": "itm_01m92px12tetsrnqd61a3davm3",
                           "delivered_version": 1, "scored_version": 1, "outcomes": {{}}, "template_values": {{}},
                           "num_attempts": 1, "comment": null, "duration": 42.5,
                           "responses": {{ "RESPONSE": {{ "base": {{ "string": "{}" }} }} }} }}] }}"#,
        "x".repeat(40 * 1024 * 1024)
    )
}

/// The kernel sends the first of two results but for its last byte, and the
/// second as far as the client takes it.
#[tokio::test]
async fn results_of_long_essays_read_at_once_wait_for_one_another() {
    let result = long_result();
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
        result.len()
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    let client = client(Url::parse(&format!("http://{address}")).expect("a URL"));
    let attempt = attempt();
    let read = async || client.get_result(&attempt).await.map(drop);

    let kernel = async {
        let (rest, last) = result.as_bytes().split_at(result.len() - 1);
        let (mut first, _) = listener.accept().await.expect("the first request");
        first.write_all(head.as_bytes()).await.expect("its head");
        first.write_all(rest).await.expect("all but its last byte");
        let (mut second, _) = listener.accept().await.expect("the second request");
        second.write_all(head.as_bytes()).await.expect("its head");
        let taken = timeout(Duration::from_secs(1), second.write_all(result.as_bytes())).await;
        assert!(taken.is_err(), "the client took both results at once");
        first.write_all(last).await.expect("its last byte");
        // Without the rest of its body, the second request fails.
    };
    let ((), first, second) = tokio::join!(kernel, read(), read());
    let answered = [first, second].iter().filter(|read| read.is_ok()).count();
    assert_eq!(answered, 1);
}

/// Two such results in a page pass the 64 MiB that one read with its
/// responses may take.
#[tokio::test]
async fn results_read_without_their_responses_may_be_of_any_length() {
    let result = long_result();
    let page = format!(r#"{{ "data": [{result}, {result}], "next_cursor": null }}"#);
    let kernel = StandIn::start(StatusCode::OK, "application/json", page.into_bytes()).await;
    let listed = client_of(&kernel, "")
        .list_result_scores(&delivery(), &ResultQuery::default())
        .await
        .expect("a page");
    assert_eq!(listed.data.len(), 2);
    assert_eq!(listed.data[1].attempt, attempt());

    let kernel = StandIn::start(StatusCode::OK, "application/json", result.into_bytes()).await;
    let scored = client_of(&kernel, "")
        .get_result_scores(&attempt())
        .await
        .expect("a result");
    assert_eq!(scored.items[0].key, "I1");

    let item = format!(
        r#"{{ "key": "I1", "markup": "{}", "stimuli": [], "responses": {{}}, "outcomes": {{}},
              "awaiting_scores": ["SCORE"] }}"#,
        "x".repeat(65 * 1024 * 1024)
    );
    let kernel = StandIn::start(StatusCode::OK, "application/json", item.into_bytes()).await;
    let item = client_of(&kernel, "")
        .get_item_scores(&attempt(), "I1")
        .await
        .expect("an item");
    assert_eq!(item.awaiting_scores[0].as_str(), "SCORE");

    let kernel = StandIn::start(StatusCode::OK, "application/json", "{").await;
    let cut = client_of(&kernel, "").get_result_scores(&attempt()).await;
    assert!(
        matches!(cut, Err(RequestError::MalformedBody { .. })),
        "{cut:?}"
    );
}

/// As the kernel answers the import of 2,500 items with a picture each, and
/// describes a test version of 10,000 outcomes.
#[tokio::test]
async fn an_import_and_a_description_over_a_mebibyte_are_read() {
    let item = r#"{ "id": "itm_01m92px12tetsrnqd61a3davm3", "qti_identifier": "mars", "title": "Mars",
        "version": 1, "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "items/mars.xml",
        "created_at": "2026-12-05T09:00:00Z" }"#;
    let asset = r#"{ "id": "ast_01m92px12qfcma3avvey6jgs5a", "root": "rot_01m92px12qfcma3avvey6jgs5a",
        "path": "images/mars.png", "media_type": "image/png", "size": 69,
        "created_at": "2026-12-05T09:00:00Z" }"#;
    let import = format!(
        r#"{{ "root": "rot_01m92px12qfcma3avvey6jgs5a", "tests": [], "sections": [],
              "items": [{}], "stimuli": [], "assets": [{}] }}"#,
        vec![item; 2500].join(","),
        vec![asset; 2500].join(",")
    );
    assert!(import.len() > 1024 * 1024);
    let kernel = StandIn::start(StatusCode::CREATED, "application/json", import).await;
    let imported = client_of(&kernel, "")
        .import_package("PK", "import-1")
        .await
        .expect("an import");
    assert_eq!(imported.items.len(), 2500);

    let outcome = r#"{ "identifier": "AN_OUTCOME_OF_SOME_LENGTH", "cardinality": "single",
        "base_type": "float", "minimum": null, "maximum": null, "external_scored": null }"#;
    let description = format!(
        r#"{{ "title": "Mars", "qti_identifier": "mars", "root": "rot_01m92px12qfcma3avvey6jgs5a",
              "path": "items/mars.xml", "outcomes": [{}], "interactions": [],
              "context_variables": [], "adaptive_sections": [], "features": [], "items": [], "vendor_extensions": [], "misfit_rules": [] }}"#,
        vec![outcome; 10_000].join(",")
    );
    assert!(description.len() > 1024 * 1024);
    let kernel = StandIn::start(StatusCode::OK, "application/json", description).await;
    let described = client_of(&kernel, "")
        .describe_content_version(
            &TestId::from("tst_01m92px12yf8qvgv88322cfnjs".to_owned()),
            1,
        )
        .await
        .expect("a description");
    assert_eq!(described.outcomes.len(), 10_000);
}

#[tokio::test]
async fn a_page_of_attempts_over_a_mebibyte_is_read() {
    let attempt = r#"{ "id": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "candidate-7f3a", "state": "completed", "created_at": "2026-12-05T09:12:08.733905Z", "items_presented": 2, "items_responded": 1, "remaining_times": [], "pnp_document": "PNP" }"#;
    let pnp_document = format!(
        "<accessForLearner>{}</accessForLearner>",
        " ".repeat(60 * 1024)
    );
    let attempts = vec![attempt.replace("PNP", &pnp_document); 20];
    let body = format!(r#"{{ "data": [{}] }}"#, attempts.join(","));
    let kernel = StandIn::start(StatusCode::OK, "application/json", body.into_bytes()).await;
    let page = client_of(&kernel, "")
        .list_attempts(&delivery(), &AttemptQuery::default())
        .await
        .expect("a page");
    assert_eq!(page.data.len(), 20);
}

#[tokio::test]
async fn a_list_of_tests_names_the_kind_and_the_title_and_cursor_given() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "data": [{ "id": "tst_01m92px12yf8qvgv88322cfnjs", "kind": "test",
              "qti_identifier": "planets", "title": "Planets", "version": 2,
              "created_at": "2026-12-05T09:00:00Z" }], "next_cursor": "c2" }"#
            .to_vec(),
    )
    .await;
    let client = client_of(&kernel, "");
    let page = client
        .list_tests(&TestQuery::default())
        .await
        .expect("a page");
    assert_eq!(page.data[0].title, "Planets");
    let cursor = page.next_cursor.expect("a cursor");
    client
        .list_tests(&TestQuery {
            title: Some("red planet"),
            cursor: Some(&cursor),
            ..TestQuery::default()
        })
        .await
        .expect("a page");
    assert_eq!(
        kernel.requests(),
        [
            "/v1/content?kind=test",
            "/v1/content?kind=test&title=red+planet&cursor=c2"
        ]
    );
}

#[tokio::test]
async fn a_list_of_deliveries_names_the_test_state_and_cursor_given() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        format!(r#"{{ "data": [{DELIVERY}] }}"#),
    )
    .await;
    let test = TestId::from("tst_01m92px12yf8qvgv88322cfnjs".to_owned());
    let cursor = Cursor::from("c2".to_owned());
    let page = client_of(&kernel, "")
        .list_deliveries(&DeliveryQuery {
            test: Some(&test),
            state: Some(DeliveryState::Open),
            cursor: Some(&cursor),
        })
        .await
        .expect("a page");
    assert_eq!(page.data[0].review_policy, ReviewPolicy::Responses);
    assert_eq!(page.next_cursor, None);
    assert_eq!(
        kernel.requests(),
        ["/v1/deliveries?test=tst_01m92px12yf8qvgv88322cfnjs&state=open&cursor=c2"]
    );
}

#[tokio::test]
async fn a_delivery_is_created_from_the_test_version_and_review_policy_given() {
    let kernel = StandIn::start(StatusCode::CREATED, "application/json", DELIVERY).await;
    let test = TestId::from("tst_01m92px12yf8qvgv88322cfnjs".to_owned());
    let created = client_of(&kernel, "")
        .create_delivery(
            &CreateDelivery {
                test: &test,
                test_version: 1,
                title: None,
                review_policy: ReviewPolicy::Responses,
                ends_at: None,
                end_waits_for_answers: false,
                answers_final_when_chosen: false,
                exposure_limit_percent: None,
                break_seconds: None,
                part_schedule: &[],
                time_warning_minutes: None,
                safe_exam_browser: None,
                cat_engine_credentials: &[],
            },
            "deep-linking-7",
        )
        .await
        .expect("a delivery");
    assert_eq!(created.id, delivery());
    assert_eq!(
        kernel.bodies("/v1/deliveries"),
        [
            r#"{"test":"tst_01m92px12yf8qvgv88322cfnjs","test_version":1,"review_policy":"responses"}"#
        ]
    );
}

#[tokio::test]
async fn a_list_of_attempts_names_the_candidate_state_and_cursor_given() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "data": [{ "id": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "candidate-7f3a", "state": "completed", "created_at": "2026-12-05T09:12:08.733905Z", "items_presented": 2, "items_responded": 1, "remaining_times": [] }] }"#
            .to_vec(),
    )
    .await;
    let candidate = CandidateId::from("candidate-7f3a".to_owned());
    let cursor = Cursor::from("c2".to_owned());
    let page = client_of(&kernel, "")
        .list_attempts(
            &delivery(),
            &AttemptQuery {
                candidate: Some(&candidate),
                state: Some(AttemptState::Completed),
                cursor: Some(&cursor),
            },
        )
        .await
        .expect("a page");
    assert_eq!(page.data[0].state, AttemptState::Completed);
    assert_eq!(
        kernel.requests(),
        [
            "/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29/attempts?candidate=candidate-7f3a&state=completed&cursor=c2"
        ]
    );
}

#[tokio::test]
async fn a_candidate_session_token_is_issued_for_the_attempt_given_revoking_the_earlier() {
    let kernel = StandIn::start(
        StatusCode::CREATED,
        "application/json",
        br#"{ "token": "<candidate session token>" }"#.to_vec(),
    )
    .await;
    let token = client_of(&kernel, "")
        .issue_candidate_session_token(&attempt(), EarlierTokens::Revoked)
        .await
        .expect("a token");
    assert_eq!(token.token, "<candidate session token>");
    assert_eq!(
        kernel.bodies("/v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/candidate-session-tokens"),
        [r#"{"revoke_earlier":true}"#]
    );
}

#[tokio::test]
async fn revoking_an_attempt_s_tokens_reads_an_answer_without_content() {
    let kernel = StandIn::start(StatusCode::NO_CONTENT, "application/json", Vec::new()).await;
    client_of(&kernel, "")
        .revoke_candidate_session_tokens(&attempt())
        .await
        .expect("the tokens are revoked");
    assert_eq!(
        kernel.requests(),
        ["/v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/candidate-session-tokens"]
    );
}

#[tokio::test]
async fn an_attempt_s_review_policy_is_put_with_an_answer_without_content() {
    let kernel = StandIn::start(StatusCode::NO_CONTENT, "application/json", Vec::new()).await;
    client_of(&kernel, "")
        .set_attempt_review_policy(&attempt(), ReviewPolicy::ResponsesAndSolutions)
        .await
        .expect("the policy is set");
    assert_eq!(
        kernel.bodies("/v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/review-policy"),
        [r#"{"review_policy":"responses_and_solutions"}"#]
    );
}

#[tokio::test]
async fn a_change_that_removes_a_delivery_s_end_sends_it_as_null() {
    let kernel = StandIn::start(StatusCode::OK, "application/json", DELIVERY).await;
    let changed = client_of(&kernel, "")
        .update_delivery(
            &delivery(),
            &UpdateDelivery {
                ends_at: Some(DeliveryEnd::Removed),
                ..UpdateDelivery::default()
            },
            ANY_TAG,
        )
        .await
        .expect("the delivery");
    assert_eq!(changed.tag, StandIn::TAG);
    assert_eq!(
        kernel.bodies("/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29"),
        [r#"{"ends_at":null}"#]
    );
}

#[tokio::test]
async fn a_success_whose_body_is_not_the_representation_keeps_why() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "title": "Planets" }"#.to_vec(),
    )
    .await;
    let error = client_of(&kernel, "")
        .get_delivery(&delivery())
        .await
        .expect_err("a malformed body");
    let RequestError::MalformedBody { status, error } = error else {
        panic!("a malformed body, not {error}");
    };
    assert_eq!(status, StatusCode::OK);
    assert_eq!(error.classify(), Category::Data, "{error}");
}

#[tokio::test]
async fn a_problem_with_a_code_the_client_does_not_know_keeps_the_code() {
    let kernel = StandIn::start(
        StatusCode::CONFLICT,
        "application/problem+json",
        br#"{ "type": "about:blank", "title": "Conflict", "status": 409, "code": "code_added_later", "detail": "a condition a later kernel names" }"#.to_vec(),
    )
    .await;
    let error = client_of(&kernel, "")
        .get_delivery(&delivery())
        .await
        .expect_err("a problem");
    let RequestError::Problem(problem) = error else {
        panic!("a problem, not {error}");
    };
    assert_eq!(problem.status, StatusCode::CONFLICT);
    assert_eq!(
        problem.code,
        ProblemCode::Other("code_added_later".to_owned())
    );
}

/// services/operations#Kernel that redirects
#[tokio::test]
async fn a_redirect_is_not_followed() {
    let elsewhere = StandIn::start(StatusCode::OK, "application/json", DELIVERY.as_bytes()).await;
    let target = elsewhere.url().to_string();
    let kernel = LocalServer::start(std::future::ready(
        Router::new().fallback(move || async move { Redirect::temporary(&target) }),
    ))
    .await;

    let error = client(kernel.url().clone())
        .get_delivery(&delivery())
        .await
        .expect_err("an unexpected answer");
    assert!(
        matches!(
            error,
            RequestError::UnexpectedResponse {
                status: StatusCode::TEMPORARY_REDIRECT,
                ..
            }
        ),
        "{error}"
    );
    assert_eq!(elsewhere.requests(), [""; 0]);
}

#[tokio::test]
async fn an_unexpected_answer_keeps_its_status_and_the_first_kibibyte_of_its_body() {
    let kernel = StandIn::start(
        StatusCode::BAD_GATEWAY,
        "text/html",
        "x".repeat(1024 * 1024).into_bytes(),
    )
    .await;
    let error = client_of(&kernel, "")
        .get_delivery(&delivery())
        .await
        .expect_err("an unexpected answer");
    let RequestError::UnexpectedResponse { status, excerpt } = error else {
        panic!("an unexpected answer, not {error}");
    };
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(excerpt, format!("{}…", "x".repeat(1024)));
}

#[tokio::test]
async fn a_body_over_a_mebibyte_is_not_read() {
    let mut body = b"[".to_vec();
    body.extend(std::iter::repeat_n(b'0', 1024 * 1024));
    let kernel = StandIn::start(StatusCode::OK, "application/json", body).await;
    let error = client_of(&kernel, "")
        .get_delivery(&delivery())
        .await
        .expect_err("an oversized body");
    assert!(
        matches!(
            error,
            RequestError::OversizedBody {
                status: StatusCode::OK
            }
        ),
        "{error}"
    );
}

/// A client of a kernel that answers every request with the head of an
/// answer whose body it declares to be of `length` bytes, and sends none.
async fn declaring(length: usize) -> Client {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        let mut answered = Vec::new();
        loop {
            let (mut answering, _) = listener.accept().await.expect("a request");
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                 content-length: {length}\r\n\r\n"
            );
            answering.write_all(head.as_bytes()).await.expect("a head");
            // Kept open, as of a kernel about to send the body.
            answered.push(answering);
        }
    });
    client(Url::parse(&format!("http://{address}")).expect("a URL"))
}

/// An import, a description, and an item's scores, each longer by a byte
/// than the client reads of it, which none of them waits for.
#[tokio::test]
async fn an_answer_declared_longer_than_its_bound_is_not_read() {
    for read in [
        declaring(150_992_641)
            .await
            .import_package("PK", "import-1")
            .await
            .map(drop),
        declaring(300_000_001)
            .await
            .describe_content_version(&item(), 1)
            .await
            .map(drop),
        declaring(1_073_741_825)
            .await
            .get_item_scores(&attempt(), "I1")
            .await
            .map(drop),
    ] {
        assert!(
            matches!(
                read,
                Err(RequestError::OversizedBody {
                    status: StatusCode::OK
                })
            ),
            "{read:?}"
        );
    }
}

#[tokio::test]
async fn a_kernel_that_cannot_be_reached_fails_the_request_in_transport() {
    let unreachable = free_address();
    let error = client(Url::parse(&format!("http://{unreachable}/")).expect("a URL"))
        .get_delivery(&delivery())
        .await
        .expect_err("no kernel");
    assert!(matches!(error, RequestError::Transport(_)), "{error}");
}
