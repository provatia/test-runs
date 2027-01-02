//! How the client builds its requests and reads the kernel's answers.

use std::time::Duration;

use axum::Router;
use axum::response::Redirect;
use provatia_kernel_client::{
    AttemptEnd, AttemptId, AttemptQuery, AttemptState, CandidateId, Client, Cursor, DeliveryQuery,
    DeliveryState, EventPosition, EventQuery, EventType, EventWait, ImportQuery, ListOrder,
    ProblemCode, QtiValue, RequestError, ResultQuery, RoleView, SuppliedScore, SupplyScores,
    TestId, TestQuery,
};
use provatia_kernel_testing::answer;
use provatia_service_testing::{LocalServer, StandIn, free_address};
use reqwest::{StatusCode, Url};
use serde_json::error::Category;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::time::timeout;

use crate::support::{client, client_of, delivery, item, served_delivery};

/// The identifier of an attempt of [`delivery`].
fn attempt() -> AttemptId {
    AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned())
}

#[tokio::test]
async fn a_request_goes_to_v1_under_the_path_of_the_kernels_url() {
    let kernel = StandIn::start(StatusCode::OK, "application/json", served_delivery()).await;
    client_of(&kernel, "provatia/")
        .get_delivery(&delivery())
        .await
        .expect("a delivery");
    assert_eq!(
        kernel.requests(),
        ["/provatia/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29"]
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
async fn what_ended_an_attempt_is_read_beside_an_event_with_another_reason() {
    let kernel = StandIn::start(
        StatusCode::OK,
        "application/json",
        br#"{ "data": [{ "position": "5k2m9q7v1h3x8c0t4w6r2n8p1c", "type": "attempt.suspended",
              "occurred_at": "2026-12-05T09:02:51.918Z", "actor": { "kind": "candidate" },
              "resource": { "type": "attempt", "id": "att_01m92qk88xekcvsskd1yrmwf1d" },
              "state": { "state": "suspended", "reason": "break" } },
            { "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d", "type": "attempt.completed",
              "occurred_at": "2026-12-05T09:12:51.918Z", "actor": { "kind": "kernel" },
              "resource": { "type": "attempt", "id": "att_01m92qk88xekcvsskd1yrmwf1d" },
              "state": { "state": "completed", "reason": "section_cut_short",
                         "completed_at": "2026-12-05T09:12:51.918Z" } }],
              "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d" }"#
            .to_vec(),
    )
    .await;
    let page = client_of(&kernel, "")
        .read_events(&EventQuery::default())
        .await
        .expect("a page");
    let reasons: Vec<_> = page.data.iter().map(|event| event.state.reason).collect();
    assert_eq!(
        reasons,
        [Some(AttemptEnd::Other), Some(AttemptEnd::SectionCutShort)]
    );
}

#[tokio::test]
async fn a_result_over_a_mebibyte_and_the_item_that_makes_it_so_are_read() {
    let result = result_of(&essay(2)).to_string();
    let kernel = StandIn::start(StatusCode::OK, "application/json", result).await;
    let client = client_of(&kernel, "");
    let result = client.get_result(&attempt()).await.expect("a result");
    assert_eq!(result.delivery, delivery());
    let scores = SupplyScores {
        scorer: "rsp_01".to_owned(),
        explanation: None,
        scores: vec![SuppliedScore {
            key: Some("I1".to_owned()),
            outcome: "SCORE".to_owned().into(),
            value: QtiValue(json!({ "base": { "float": 4.0 } })),
        }],
    };
    let revised = client
        .supply_external_scores(&attempt(), &scores, "score-1")
        .await
        .expect("the revised result");
    assert_eq!(revised.delivery, delivery());

    let item = answer(
        "ResultItemView",
        json!({ "key": "I1", "responses": essay(2) }),
    );
    let kernel = StandIn::start(StatusCode::OK, "application/json", item.to_string()).await;
    let item = client_of(&kernel, "")
        .get_result_item(&attempt(), "I1", RoleView::Scorer)
        .await
        .expect("an item");
    assert_eq!(item.key, "I1");
}

/// The responses to an item that hold an essay of `mebibytes`.
fn essay(mebibytes: usize) -> Value {
    json!({ "RESPONSE": { "base": { "string": "x".repeat(mebibytes * 1024 * 1024) } } })
}

/// The result of [`attempt`], whose one item awaits its score and holds
/// `responses`.
fn result_of(responses: &Value) -> Value {
    let item = json!({ "key": "I1", "awaiting_scores": ["SCORE"], "responses": responses });
    answer(
        "AttemptResult",
        json!({ "attempt": attempt(), "delivery": delivery(), "items": [item] }),
    )
}

/// An item read as awaiting nothing would never come to a marker.
#[tokio::test]
async fn a_result_whose_item_does_not_say_what_it_awaits_is_malformed() {
    let mut result = result_of(&essay(0));
    let item = result["items"][0].as_object_mut().expect("the item");
    item.remove("awaiting_scores");
    let kernel = StandIn::start(StatusCode::OK, "application/json", result.to_string()).await;
    let client = client_of(&kernel, "");
    let attempt = attempt();
    for read in [
        client.get_result(&attempt).await.map(drop),
        client.get_result_scores(&attempt).await.map(drop),
    ] {
        assert!(
            matches!(read, Err(RequestError::MalformedBody { .. })),
            "{read:?}"
        );
    }
}

/// The kernel sends the first of two results but for its last byte, and the
/// second as far as the client takes it.
#[tokio::test]
async fn results_of_long_essays_read_at_once_wait_for_one_another() {
    let result = result_of(&essay(40)).to_string();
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
    let result = result_of(&essay(40)).to_string();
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
    assert_eq!(scored.items[0].awaiting_scores[0].as_str(), "SCORE");

    let kernel = StandIn::start(StatusCode::OK, "application/json", "{").await;
    let cut = client_of(&kernel, "").get_result_scores(&attempt()).await;
    assert!(
        matches!(cut, Err(RequestError::MalformedBody { .. })),
        "{cut:?}"
    );
}

/// A count of what candidates chose holds no essay beside it.
#[tokio::test]
async fn a_result_read_for_its_choices_keeps_a_single_identifier_alone() {
    let result = result_of(&json!({
        "ONE": { "base": { "identifier": "B" } }, "NONE": { "base": null },
        "SEVERAL": { "list": { "identifier": ["A", "B"] } },
        "ESSAY": { "base": { "string": "x" } }, "PARTS": { "record": [] },
    }));
    let page = json!({ "data": [result] }).to_string();
    let kernel = StandIn::start(StatusCode::OK, "application/json", page).await;
    let listed = client_of(&kernel, "")
        .list_result_choices(&delivery(), &ResultQuery::default())
        .await
        .expect("a page");
    let chosen: Vec<_> = listed.data[0].items[0]
        .responses
        .iter()
        .filter_map(|(response, choice)| Some((response.as_str(), choice.0.as_deref()?)))
        .collect();
    assert_eq!(chosen, [("ONE", "B")]);
    assert_eq!(listed.data[0].items[0].responses.len(), 5);
}

/// As the kernel answers the import of 5,000 items with a picture each, and
/// describes a test version of 10,000 outcomes.
#[tokio::test]
async fn an_import_and_a_description_over_a_mebibyte_are_read() {
    let item = json!({ "id": item(), "kind": "item", "path": "items/mars.xml" });
    let asset = json!({ "path": "images/mars.png", "media_type": "image/png" });
    let import = answer(
        "Import",
        json!({ "items": vec![item; 5000], "assets": vec![asset; 5000] }),
    )
    .to_string();
    assert!(import.len() > 1024 * 1024);
    let kernel = StandIn::start(StatusCode::CREATED, "application/json", import).await;
    let imported = client_of(&kernel, "")
        .import_package("PK", &ImportQuery::default(), "import-1")
        .await
        .expect("an import");
    assert_eq!(imported.items.len(), 5000);

    let outcome = json!({ "identifier": "AN_OUTCOME_OF_SOME_LENGTH", "cardinality": "single",
        "base_type": "float", "minimum": null, "maximum": null, "external_scored": null });
    let description = answer(
        "ContentDescription",
        json!({ "outcomes": vec![outcome; 10_000] }),
    )
    .to_string();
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
    let pnp_document = format!(
        "<accessForLearner>{}</accessForLearner>",
        " ".repeat(60 * 1024)
    );
    let attempt = answer(
        "Attempt",
        json!({ "id": attempt(), "pnp_document": pnp_document }),
    );
    let page = json!({ "data": vec![attempt; 20] }).to_string();
    let kernel = StandIn::start(StatusCode::OK, "application/json", page).await;
    let page = client_of(&kernel, "")
        .list_attempts(&delivery(), &AttemptQuery::default())
        .await
        .expect("a page");
    assert_eq!(page.data.len(), 20);
}

/// The erasure of a candidate names every attempt of theirs.
#[tokio::test]
async fn a_page_of_events_over_a_mebibyte_is_read() {
    let position = "5k2m9q7v1h3x8c0t4w6r2n8p1d";
    let erased = json!({
        "position": position,
        "type": "candidate.erased",
        "occurred_at": "2026-12-05T10:02:11.402116Z",
        "resource": { "type": "candidate" },
        "state": { "attempts": vec![attempt(); 40_000] },
    });
    let page = json!({ "data": [erased], "position": position }).to_string();
    let kernel = StandIn::start(StatusCode::OK, "application/json", page).await;
    let page = client_of(&kernel, "")
        .read_events(&EventQuery::default())
        .await
        .expect("a page");
    assert_eq!(page.data[0].state.attempts.len(), 40_000);
}

/// A list whose cursor or position were left out would be read from its first
/// page for ever.
#[tokio::test]
async fn each_list_names_the_filters_and_the_place_given() {
    let empty = r#"{ "data": [], "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d" }"#;
    let kernel = StandIn::start(StatusCode::OK, "application/json", empty).await;
    let client = client_of(&kernel, "");
    let cursor = Cursor::from("c2".to_owned());
    let test = TestId::from("tst_01m92px12yf8qvgv88322cfnjs".to_owned());
    let candidate = CandidateId::from("candidate-7f3a".to_owned());
    let after = EventPosition::from("5k2m9q7v1h3x8c0t4w6r2n8p1d".to_owned());

    let tests = TestQuery {
        ids: &["tst_1", "tst_2"],
        title: Some("red planet"),
        cursor: Some(&cursor),
        ..TestQuery::default()
    };
    client.list_tests(&tests).await.expect("a page");
    let deliveries = DeliveryQuery {
        test: Some(&test),
        state: Some(DeliveryState::Open),
        title: Some("red planet"),
        order: ListOrder::NewestFirst,
        cursor: Some(&cursor),
    };
    client.list_deliveries(&deliveries).await.expect("a page");
    let attempts = AttemptQuery {
        candidate: Some(&candidate),
        state: Some(AttemptState::Completed),
        cursor: Some(&cursor),
    };
    client
        .list_attempts(&delivery(), &attempts)
        .await
        .expect("a page");
    let events = EventQuery {
        after: Some(&after),
        types: &[EventType::ResultFinalized],
        wait: EventWait::MAX,
    };
    client.read_events(&events).await.expect("a page");

    assert_eq!(
        kernel.requests(),
        [
            "/v1/content?kind=test&order=newest_first&ids=tst_1%2Ctst_2&title=red+planet&cursor=c2",
            "/v1/deliveries?test=tst_01m92px12yf8qvgv88322cfnjs&state=open&title=red+planet&order=newest_first&cursor=c2",
            "/v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29/attempts?candidate=candidate-7f3a&state=completed&cursor=c2",
            "/v1/events?after=5k2m9q7v1h3x8c0t4w6r2n8p1d&types=result.finalized&wait=55",
        ]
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
    let elsewhere = StandIn::start(StatusCode::OK, "application/json", served_delivery()).await;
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

/// Whoever asks the same of one resource after another goes on after a
/// failure of one request, and stops at any other.
#[tokio::test]
async fn a_refused_credential_is_no_failure_of_one_request() {
    for (status, of_one) in [
        (StatusCode::CONFLICT, true),
        (StatusCode::INTERNAL_SERVER_ERROR, true),
        (StatusCode::UNAUTHORIZED, false),
        (StatusCode::SERVICE_UNAVAILABLE, false),
    ] {
        let kernel = StandIn::start(status, "text/plain", Vec::new()).await;
        let answer = client_of(&kernel, "").get_delivery(&delivery()).await;
        let error = answer.expect_err("a failure");
        assert_eq!(error.is_of_one_request(), of_one, "{status}");
    }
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

/// The kernel stores no document longer than 2 MiB, and none that is not UTF-8.
#[tokio::test]
async fn a_document_as_long_as_any_that_the_kernel_stores_is_read() {
    let read = async |body: Vec<u8>| {
        let kernel = StandIn::start(StatusCode::OK, "application/xml", body).await;
        let client = client_of(&kernel, "");
        client.read_content_version(&item(), 1).await
    };
    let longest = 2 * 1024 * 1024;

    let document = read(vec![b' '; longest]).await.expect("the document");
    assert_eq!(document.len(), longest);
    let longer = read(vec![b' '; longest + 1]).await.map(drop);
    assert!(
        matches!(longer, Err(RequestError::OversizedBody { .. })),
        "{longer:?}"
    );
    let of_other_bytes = read(vec![0xff]).await;
    assert!(
        matches!(of_other_bytes, Err(RequestError::MalformedBody { .. })),
        "{of_other_bytes:?}"
    );
}

/// The kernel places up to 1,000 items and 1,000 sections in a root, each at
/// a path of up to 1,024 bytes.
#[tokio::test]
async fn a_root_of_as_much_as_the_kernel_places_is_read() {
    let path = "a".repeat(1024);
    let placed = |kind: &str, id: &str| {
        let entry = json!({ kind: id, "version": 1, "path": path });
        vec![entry; 1000]
    };
    let root = json!({
        "id": "rot_01m92px12tetsrnqd61a3davm3",
        "created_at": "2026-12-05T09:00:00Z",
        "items": placed("item", "itm_01m92px12tetsrnqd61a3davm3"),
        "sections": placed("section", "sec_01m92px12tetsrnqd61a3davm3"),
    });
    let kernel = StandIn::start(StatusCode::CREATED, "application/json", root.to_string()).await;

    let root = client_of(&kernel, "").create_root(&[], &[], "root-1").await;

    let root = root.expect("the root");
    assert_eq!((root.items.len(), root.sections.len()), (1000, 1000));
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

/// An import, a description, and a result's scores, each longer by a byte
/// than the client reads of it, which none of them waits for.
#[tokio::test]
async fn an_answer_declared_longer_than_its_bound_is_not_read() {
    for read in [
        declaring(150_992_641)
            .await
            .import_package("PK", &ImportQuery::default(), "import-1")
            .await
            .map(drop),
        declaring(300_000_001)
            .await
            .describe_content_version(&item(), 1)
            .await
            .map(drop),
        declaring(1_073_741_825)
            .await
            .get_result_scores(&attempt())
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

/// kernel/api-conventions#Attempts of a candidate while the kernel cannot be reached
#[tokio::test]
async fn an_error_of_a_kernel_that_cannot_be_reached_names_no_candidate() {
    let unreachable = Url::parse(&format!("http://{}/", free_address())).expect("a URL");
    let query = AttemptQuery {
        candidate: Some(&CandidateId::from("candidate-7f3a".to_owned())),
        ..AttemptQuery::default()
    };
    let error = client(unreachable)
        .list_attempts(&delivery(), &query)
        .await
        .expect_err("no kernel");
    assert!(matches!(error, RequestError::Transport(_)), "{error}");
    assert!(
        !format!("{error:?}").contains("candidate-7f3a"),
        "{error:?}"
    );
}
