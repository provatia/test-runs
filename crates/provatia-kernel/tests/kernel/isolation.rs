//! Tenant isolation: every endpoint the description lists, called by one
//! tenant with the identifiers of another tenant's resources, answers as it
//! answers identifiers that name no resource.

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::support::documents::{IMAGE, PDF, item, item_ref, section, stimulus, test};
use crate::support::endpoints::{ROOT_ITEM_QTI_IDENTIFIER, content_of_a_root};
use crate::support::operations::{EVERY_SCOPE, Kind, OPERATIONS};
use crate::support::{CANDIDATE, CandidateAttempt, Checked, TenantClient, image_source};

/// The declaration of the response of the upload interaction of the other
/// tenant's attempt.
const FILE_RESPONSE: &str =
    r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#;
/// The upload interaction the other tenant's candidate answers.
const UPLOAD: &str = r#"<qti-upload-interaction response-identifier="RESPONSE">
  <qti-prompt>Upload your report on Mars.</qti-prompt>
</qti-upload-interaction>"#;

/// The identifiers of one tenant's resources that the calls name.
#[derive(Debug, Clone)]
struct Identifiers {
    root: String,
    item: String,
    item_qti_identifier: String,
    test: String,
    section: String,
    stimulus: String,
    delivery: String,
    attempt: String,
    file: String,
}

impl Identifiers {
    /// The identifiers, each changed so that it names no resource: a
    /// resource's in its last character, which keeps its type and form,
    /// and the QTI identifier by a suffix.
    fn unknown(&self) -> Self {
        let changed = |id: &str| {
            let (kept, last) = id.split_at(id.len() - 1);
            format!("{kept}{}", if last == "0" { "1" } else { "0" })
        };
        Self {
            root: changed(&self.root),
            item: changed(&self.item),
            item_qti_identifier: format!("{}-unknown", self.item_qti_identifier),
            test: changed(&self.test),
            section: changed(&self.section),
            stimulus: changed(&self.stimulus),
            delivery: changed(&self.delivery),
            attempt: changed(&self.attempt),
            file: changed(&self.file),
        }
    }

    /// Each identifier with its counterpart in `other`.
    fn paired_with<'a>(&'a self, other: &'a Self) -> [(&'a str, &'a str); 9] {
        [
            (&self.root, &other.root),
            (&self.item, &other.item),
            (&self.item_qti_identifier, &other.item_qti_identifier),
            (&self.test, &other.test),
            (&self.section, &other.section),
            (&self.stimulus, &other.stimulus),
            (&self.delivery, &other.delivery),
            (&self.attempt, &other.attempt),
            (&self.file, &other.file),
        ]
    }
}

/// What the calling tenant holds of its own: its attempt, the attempt's
/// candidate session token, and the path of an asset URL of its delivery.
struct Own {
    attempt: String,
    token: String,
    asset: String,
}

/// Who a call is made as.
#[derive(Debug, Clone, Copy)]
enum Sender {
    /// The calling tenant's API credential.
    Credential,
    /// The candidate session token of the calling tenant's attempt.
    Candidate,
    /// A browser loading an asset, with no credential.
    Browser,
}

/// A request to one endpoint.
struct Call {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<(&'static str, Vec<u8>)>,
    sender: Sender,
}

impl Call {
    fn new(method: Method, path: String, sender: Sender) -> Self {
        Self {
            method,
            path,
            query: Vec::new(),
            body: None,
            sender,
        }
    }

    fn query(mut self, query: Vec<(&'static str, String)>) -> Self {
        self.query = query;
        self
    }

    fn json(self, body: &Value) -> Self {
        self.body("application/json", body.to_string().into_bytes())
    }

    fn body(mut self, media_type: &'static str, body: Vec<u8>) -> Self {
        self.body = Some((media_type, body));
        self
    }
}

/// The operations that take no identifier of a tenant's resource: they name
/// none, or only the sender's own, as the candidate session does by its
/// token. Erasing a candidate names a candidate identifier, which tenants
/// choose and may share, so the test
/// `erasing_a_candidate_leaves_another_tenant_s_candidate_of_that_identifier`
/// calls it.
const WITHOUT_IDENTIFIERS: [&str; 8] = [
    "get_openapi_description",
    "get_request_credential",
    "create_root",
    "import_package",
    "list_topics",
    "list_events",
    "erase_candidate",
    "get_candidate_session",
];

/// The call of `operation` that names `ids`, made by a tenant holding
/// `own`; `None` for an operation of [`WITHOUT_IDENTIFIERS`] or an operator
/// endpoint, which acts on every tenant with the operator credential, a
/// credential of no tenant.
///
/// # Panics
///
/// Panics for an operation the suite does not know, so that an endpoint
/// added without a call here fails the suite.
fn call(operation: &str, ids: &Identifiers, own: &Own) -> Option<Call> {
    let operator = OPERATIONS
        .iter()
        .any(|listed| listed.id == operation && listed.kind == Kind::Operator);
    if operator || WITHOUT_IDENTIFIERS.contains(&operation) {
        return None;
    }
    let call = content_call(operation, ids)
        .or_else(|| filed_item_call(operation, ids))
        .or_else(|| delivery_call(operation, ids))
        .or_else(|| attempt_call(operation, ids))
        .or_else(|| candidate_call(operation, ids, own))
        .unwrap_or_else(|| panic!("{operation} is not covered by the tenant-isolation suite"));
    Some(call)
}

/// The call of `operation`, an operation on content, that names `ids`.
fn content_call(operation: &str, ids: &Identifiers) -> Option<Call> {
    let at = |path: &str| vec![("root", ids.root.clone()), ("path", path.to_owned())];
    let kinds = [
        ("item", "items", &ids.item, item("phobos", "Phobos", None)),
        (
            "test",
            "tests",
            &ids.test,
            test("phobos-test", &item_ref("I1", "items/moons.xml")),
        ),
        (
            "section",
            "sections",
            &ids.section,
            section(
                "phobos-section",
                "Phobos",
                &item_ref("M1", "../items/moons.xml"),
            ),
        ),
        (
            "stimulus",
            "stimuli",
            &ids.stimulus,
            stimulus("phobos-stimulus", "Phobos"),
        ),
    ];
    for (kind, collection, id, document) in kinds {
        let document_at = format!("{collection}/phobos.xml");
        let call = if operation == format!("create_{kind}") {
            Call::new(
                Method::POST,
                format!("/v1/{collection}"),
                Sender::Credential,
            )
        } else if operation == format!("create_{kind}_version") {
            Call::new(
                Method::POST,
                format!("/v1/{collection}/{id}/versions"),
                Sender::Credential,
            )
        } else if operation == format!("get_{kind}") {
            Call::new(
                Method::GET,
                format!("/v1/{collection}/{id}"),
                Sender::Credential,
            )
        } else if operation == format!("delete_{kind}") {
            Call::new(
                Method::DELETE,
                format!("/v1/{collection}/{id}"),
                Sender::Credential,
            )
        } else if operation == format!("get_{kind}_version") {
            Call::new(
                Method::GET,
                format!("/v1/{collection}/{id}/versions/1"),
                Sender::Credential,
            )
        } else if operation == format!("describe_{kind}_version") {
            Call::new(
                Method::GET,
                format!("/v1/{collection}/{id}/versions/1/description"),
                Sender::Credential,
            )
        } else {
            continue;
        };
        return Some(if operation.starts_with("create_") {
            call.query(at(&document_at))
                .body("application/xml", document.into_bytes())
        } else {
            call
        });
    }
    let call = match operation {
        "list_content" => Call::new(Method::GET, "/v1/content".to_owned(), Sender::Credential)
            .query(vec![("qti_identifier", ids.item_qti_identifier.clone())]),
        "get_root_file" => Call::new(
            Method::GET,
            format!("/v1/roots/{}/file", ids.root),
            Sender::Credential,
        )
        .query(vec![("path", IMAGE.to_owned())]),
        "create_asset" => Call::new(Method::POST, "/v1/assets".to_owned(), Sender::Credential)
            .query(at("images/phobos.png"))
            .body("image/png", provatia_service_testing::content::file(IMAGE)),
        "export_content" => Call::new(Method::POST, "/v1/exports".to_owned(), Sender::Credential)
            .json(&json!({ "items": [{ "item": ids.item, "version": 1 }] })),
        _ => return None,
    };
    Some(call)
}

/// The call of `operation`, an operation on where an item is filed and used,
/// that names `ids`.
fn filed_item_call(operation: &str, ids: &Identifiers) -> Option<Call> {
    let call = match operation {
        "update_item" => Call::new(
            Method::PATCH,
            format!("/v1/items/{}", ids.item),
            Sender::Credential,
        )
        .body(
            "application/merge-patch+json",
            json!({ "topic": "Ratios" }).to_string().into_bytes(),
        ),
        "list_content_references" => Call::new(
            Method::GET,
            format!("/v1/content/{}/references", ids.item),
            Sender::Credential,
        ),
        _ => return None,
    };
    Some(call)
}

/// The call of `operation`, an operation on deliveries, that names `ids`.
fn delivery_call(operation: &str, ids: &Identifiers) -> Option<Call> {
    let delivery = |rest: &str| format!("/v1/deliveries/{}{rest}", ids.delivery);
    let call = match operation {
        "create_delivery" => Call::new(
            Method::POST,
            "/v1/deliveries".to_owned(),
            Sender::Credential,
        )
        .json(&json!({ "test": ids.test, "test_version": 1 })),
        "list_deliveries" => {
            Call::new(Method::GET, "/v1/deliveries".to_owned(), Sender::Credential)
                .query(vec![("test", ids.test.clone())])
        }
        "get_delivery" => Call::new(Method::GET, delivery(""), Sender::Credential),
        "update_delivery" => Call::new(Method::PATCH, delivery(""), Sender::Credential).body(
            "application/merge-patch+json",
            json!({ "title": "Planets, resit" })
                .to_string()
                .into_bytes(),
        ),
        "close_delivery" => Call::new(Method::POST, delivery("/close"), Sender::Credential),
        "delete_delivery" => Call::new(Method::DELETE, delivery(""), Sender::Credential),
        "start_attempt" => Call::new(Method::POST, delivery("/attempts"), Sender::Credential)
            .json(&json!({ "candidate": CANDIDATE })),
        "list_attempts" => Call::new(Method::GET, delivery("/attempts"), Sender::Credential),
        "list_results" => Call::new(Method::GET, delivery("/results"), Sender::Credential),
        "rescore_delivery" => Call::new(Method::POST, delivery("/rescoring"), Sender::Credential)
            .json(&json!({ "item": ids.item, "version": 1 })),
        _ => return None,
    };
    Some(call)
}

/// The call of `operation`, a management operation on attempts and their
/// files, that names `ids`.
fn attempt_call(operation: &str, ids: &Identifiers) -> Option<Call> {
    let attempt = |rest: &str| format!("/v1/attempts/{}{rest}", ids.attempt);
    let (method, path) = match operation {
        "get_attempt" => (Method::GET, attempt("")),
        "get_attempt_trail" => (Method::GET, attempt("/trail")),
        "get_result" => (Method::GET, attempt("/result")),
        "get_result_revision" => (Method::GET, attempt("/result/revisions/1")),
        "get_result_item" => {
            return Some(
                Call::new(Method::GET, attempt("/result/items/I1"), Sender::Credential)
                    .query(vec![("view", "scorer".to_owned())]),
            );
        }
        "supply_external_scores" => {
            return Some(
                Call::new(Method::POST, attempt("/result/scores"), Sender::Credential).json(
                    &json!({
                        "scorer": "scorer-0001",
                        "scores": [{ "key": "I1", "outcome": "SCORE", "value": { "base": { "float": 1 } } }]
                    }),
                ),
            );
        }
        "issue_candidate_session_token" => (Method::POST, attempt("/candidate-session-tokens")),
        "revoke_candidate_session_tokens" => (Method::DELETE, attempt("/candidate-session-tokens")),
        "set_attempt_review_policy" => {
            return Some(
                Call::new(Method::PUT, attempt("/review-policy"), Sender::Credential)
                    .json(&json!({ "review_policy": "responses" })),
            );
        }
        "suspend_attempt" => (Method::POST, attempt("/suspension")),
        "resume_attempt" => (Method::POST, attempt("/resumption")),
        "terminate_attempt" => (Method::POST, attempt("/termination")),
        "grant_time" => {
            return Some(
                Call::new(Method::POST, attempt("/time"), Sender::Credential)
                    .json(&json!({ "unit": "planets", "seconds": 600 })),
            );
        }
        "get_file" => (Method::GET, format!("/v1/files/{}", ids.file)),
        _ => return None,
    };
    Some(Call::new(method, path, Sender::Credential))
}

/// The call of `operation`, a candidate operation or the asset route, that
/// names `ids`, made by a tenant holding `own`.
fn candidate_call(operation: &str, ids: &Identifiers, own: &Own) -> Option<Call> {
    let attempt = |rest: &str| format!("/v1/attempts/{}{rest}", ids.attempt);
    let save = |rest: &str, member: (&str, &str)| {
        let mut body = json!({ "save": "save-0001", "revision": 0 });
        body[member.0] = json!(member.1);
        Call::new(Method::POST, attempt(rest), Sender::Candidate).json(&body)
    };
    let call = match operation {
        "get_current_item" => Call::new(Method::GET, attempt("/item"), Sender::Candidate),
        "get_attempt_state" => Call::new(Method::GET, attempt("/state"), Sender::Candidate),
        "get_attempt_review" => Call::new(Method::GET, attempt("/review"), Sender::Candidate),
        "save_responses" => Call::new(
            Method::POST,
            attempt("/items/I1/responses"),
            Sender::Candidate,
        )
        .json(&json!({ "save": "save-0001", "revision": 0, "responses": { "RESPONSE": { "base": null } } })),
        "save_comment" => save("/items/I1/comment", ("comment", "Phobos is the larger moon.")),
        "play_media" => save("/items/I1/plays", ("response", "RESPONSE")),
        "upload_file" => Call::new(Method::POST, attempt("/items/I1/files"), Sender::Candidate)
            .query(vec![
                ("response", "RESPONSE".to_owned()),
                ("save", "save-0001".to_owned()),
                ("revision", "0".to_owned()),
                ("name", "report.pdf".to_owned()),
            ])
            .body("application/pdf", PDF.to_vec()),
        "submit_item" => Call::new(
            Method::POST,
            attempt("/items/I1/submission"),
            Sender::Candidate,
        )
        .json(&json!({ "save": "submission-1", "revision": 0 })),
        "move_candidate" => Call::new(Method::POST, attempt("/moves"), Sender::Candidate)
            .json(&json!({ "save": "move-1", "from": "I1", "move": "next" })),
        "take_break" => Call::new(Method::POST, attempt("/break"), Sender::Candidate)
            .json(&json!({ "save": "break-1" })),
        "return_from_break" => Call::new(Method::POST, attempt("/return"), Sender::Candidate)
            .json(&json!({ "break": "break-1" })),
        "end_attempt" => Call::new(Method::POST, attempt("/end"), Sender::Candidate),
        "get_candidate_file" => Call::new(
            Method::GET,
            format!("/v1/attempts/{}/files/{}", own.attempt, ids.file),
            Sender::Candidate,
        ),
        "get_asset" => {
            // The calling tenant's grant, for the other tenant's root.
            let segments: Vec<&str> = own.asset.split('/').collect();
            let [_, "v1", "assets", grant, _, path @ ..] = segments.as_slice() else {
                panic!("an asset URL is /v1/assets/<grant>/<root>/<path>: {}", own.asset)
            };
            Call::new(
                Method::GET,
                format!("/v1/assets/{grant}/{}/{}", ids.root, path.join("/")),
                Sender::Browser,
            )
        }
        _ => return None,
    };
    Some(call)
}

/// Fails unless `answer`, to the call of `operation` naming identifiers no
/// resource has, shows that the kernel looked the identifiers up: a list
/// filtered by one is empty, a body naming one is refused naming the
/// member that holds it, and any other call is answered 404 `not_found`.
/// An answer given before the lookup, such as a refusal of the body, would
/// be the same for another tenant's identifiers, and show nothing of the
/// tenant's isolation.
fn assert_unknown(operation: &str, answer: &Checked) {
    let field = match operation {
        "list_content" | "list_deliveries" => {
            assert_eq!(
                (answer.status, answer.json()),
                (StatusCode::OK, json!({ "data": [] })),
                "{operation}"
            );
            return;
        }
        "create_asset" | "create_item" | "create_test" | "create_section" | "create_stimulus" => {
            "root"
        }
        "export_content" => "/items/0",
        "create_delivery" => "/test",
        _ => {
            assert_eq!(
                (answer.status, answer.code()),
                (StatusCode::NOT_FOUND, json!("not_found")),
                "{operation}: {}",
                answer.text()
            );
            return;
        }
    };
    assert_eq!(
        (
            answer.status,
            answer.code(),
            &answer.json()["errors"][0]["field"]
        ),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_request"),
            &json!(field)
        ),
        "{operation}: {}",
        answer.text()
    );
}

/// Sends `call` as `sender` holding `own`.
async fn send(sender: &TenantClient, own: &Own, call: Call) -> Checked {
    let mut request = sender
        .api
        .request(call.method, &call.path)
        .query(&call.query);
    request = match call.sender {
        Sender::Credential => request.bearer_auth(sender.credential()),
        Sender::Candidate => request.bearer_auth(&own.token),
        Sender::Browser => request,
    };
    if let Some((media_type, body)) = call.body {
        request = request.header("content-type", media_type).body(body);
    }
    sender.api.send(request).await
}

/// The identifiers of the resources of `other`'s tenant: the content of its
/// attempt's package, a root holding an item, a section, and a stimulus,
/// the file its candidate uploaded, and the attempt, which ends with a
/// result.
async fn identifiers_of(other: &CandidateAttempt) -> Identifiers {
    let client = &other.tenant.client;
    let uploaded = other
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    let file = uploaded.json()["responses"]["RESPONSE"]["base"]["file"]["id"].clone();
    // Completed, so that the attempt has a result.
    let ended = other.end().await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    let tests = client.get("/v1/content?kind=test").await.json();
    let [root, item, section, stimulus] = content_of_a_root(client).await;
    let text = |value: &Value| {
        value
            .as_str()
            .unwrap_or_else(|| panic!("an identifier: {value}"))
            .to_owned()
    };
    Identifiers {
        root,
        item,
        item_qti_identifier: ROOT_ITEM_QTI_IDENTIFIER.to_owned(),
        test: text(&tests["data"][0]["id"]),
        section,
        stimulus,
        delivery: other.delivery.clone(),
        attempt: other.id.clone(),
        file: text(&file),
    }
}

/// kernel/access#Identifier from another tenant
#[tokio::test]
async fn every_endpoint_answers_another_tenant_s_identifiers_as_unknown_ones() {
    let other = CandidateAttempt::presenting(FILE_RESPONSE, UPLOAD).await;
    let theirs = identifiers_of(&other).await;
    let unknown = theirs.unknown();

    let sender = other.tenant.other_tenant(&EVERY_SCOPE).await;
    let (_, delivery) = sender.deliver_planets().await;
    let (attempt, token) = sender.start_attempt(&delivery, CANDIDATE).await;
    let view = sender
        .api
        .send(
            sender
                .api
                .get(&format!("/v1/attempts/{attempt}/item"), &token),
        )
        .await
        .json();
    let markup = view["markup"]
        .as_str()
        .expect("the item view holds its markup");
    let own = Own {
        attempt,
        token,
        asset: image_source(markup).to_owned(),
    };

    for operation in OPERATIONS.iter().map(|operation| operation.id) {
        let Some(their_call) = call(operation, &theirs, &own) else {
            continue;
        };
        let answered = send(&sender, &own, their_call).await;
        let unknown_call = call(operation, &unknown, &own).expect("the operation is called");
        let expected = send(&sender, &own, unknown_call).await;
        assert_unknown(operation, &expected);
        let mut body = answered.text().to_owned();
        for (their, unknown) in theirs.paired_with(&unknown) {
            body = body.replace(their, unknown);
        }
        assert_eq!(
            (answered.status, answered.content_type(), body.as_str()),
            (expected.status, expected.content_type(), expected.text()),
            "{operation}"
        );
    }
}

/// Tenants choose their candidates' identifiers, so two tenants may hold
/// the same one: erasing it in one tenant leaves the other's candidate.
#[tokio::test]
async fn erasing_a_candidate_leaves_another_tenant_s_candidate_of_that_identifier() {
    let other = CandidateAttempt::start().await;
    let sender = other.tenant.other_tenant(&EVERY_SCOPE).await;
    let (_, delivery) = sender.deliver_planets().await;
    let (attempt, _) = sender.start_attempt(&delivery, CANDIDATE).await;
    let erased = sender
        .post_json("/v1/erasures", &json!({ "candidate": CANDIDATE }), None)
        .await;
    assert_eq!(erased.status, StatusCode::ACCEPTED, "{}", erased.text());
    sender
        .events("candidate.removed", |events| events.len() == 1)
        .await;
    assert_eq!(
        sender.get(&format!("/v1/attempts/{attempt}")).await.status,
        StatusCode::NOT_FOUND
    );

    let theirs = other
        .tenant
        .client
        .get(&format!("/v1/attempts/{}", other.id))
        .await;
    assert_eq!(theirs.status, StatusCode::OK, "{}", theirs.text());
    assert_eq!(theirs.json()["candidate"], CANDIDATE);
    assert_eq!(other.item().await.status, StatusCode::OK);
}

/// Each operation the isolation test calls with no identifier names an
/// operation the description lists, so that none is left out by a typo.
#[test]
fn every_operation_the_suite_leaves_out_is_an_operation_of_the_description() {
    for left_out in WITHOUT_IDENTIFIERS {
        assert!(
            OPERATIONS.iter().any(|operation| operation.id == left_out),
            "{left_out}"
        );
    }
}

/// The isolation test fails on an operation it has no call for, so that an
/// endpoint added without one is not left unchecked.
#[test]
#[should_panic(expected = "list_planets is not covered by the tenant-isolation suite")]
fn an_operation_the_suite_does_not_call_fails_it() {
    let ids = Identifiers {
        root: "rot_01m92px12tetsrnqd61a3davm3".to_owned(),
        item: "itm_01m92px12tetsrnqd61a3davm3".to_owned(),
        item_qti_identifier: ROOT_ITEM_QTI_IDENTIFIER.to_owned(),
        test: "tst_01m92px12tetsrnqd61a3davm3".to_owned(),
        section: "sec_01m92px12tetsrnqd61a3davm3".to_owned(),
        stimulus: "stm_01m92px12tetsrnqd61a3davm3".to_owned(),
        delivery: "dlv_01m92px12tetsrnqd61a3davm3".to_owned(),
        attempt: "att_01m92px12tetsrnqd61a3davm3".to_owned(),
        file: "fil_01m92px12tetsrnqd61a3davm3".to_owned(),
    };
    let own = Own {
        attempt: ids.attempt.clone(),
        token: String::new(),
        asset: String::new(),
    };
    call("list_planets", &ids, &own);
}
