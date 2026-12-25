//! The refusals of the kernel that the platform passes on, each asked of
//! every endpoint whose description names its code, with a kernel that
//! describes what it holds and refuses to store or deliver anything; and the
//! refusal of content that the editor of questions does not read.

use std::sync::{Arc, Mutex};

use axum::extract::Path;
use axum::http::header::CONTENT_TYPE;
use axum::routing::{get, post};
use axum::{Json, Router};
use provatia_platform::content::questions::documents::Answers;
use provatia_platform::content::questions::documents::passage::Passage;
use provatia_platform::content::questions::documents::points::Points;
use provatia_platform::content::questions::documents::typed::{Accepted, Typed};
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::SendChecked;
use crate::instance::staff_operations::{body, with_body};
use crate::promised_refusals::{ASSEMBLED, DRAFT, Stand, promising};
use crate::question_documents::{identifier, question};
use crate::shared_refusals::{Operation, body_of, departure, none};

const ROOT: &str = "rot_00000000000000000000000001";

/// The document of every test, which has one place.
const TEST: &str = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="mars" title="Mars">
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Mars" visible="true">
      <qti-assessment-item-ref identifier="I1" href="mars.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#;

/// What the kernel answers with.
#[derive(Clone, Copy)]
struct Kept {
    /// The status and the code of its refusal to store or deliver anything.
    refusal: (StatusCode, &'static str),
    /// Whether its documents print a variable, which the text of no question
    /// and no passage does.
    prints_a_variable: bool,
}

/// A kernel whose content objects each have one version, and which answers
/// as `kept` says.
async fn refusing(kept: Arc<Mutex<Kept>>) -> LocalServer {
    let content = |kind: &str, id: &str| {
        let item =
            json!({ "reference": "I1", "item": "itm_00000000000000000000000001", "version": 1 });
        json!({
            "id": id, "kind": kind, "qti_identifier": "mars", "title": "Mars", "version": 1,
            "root": ROOT, "path": "mars.xml", "created_at": "2026-12-05T09:05:37Z", "items": [item],
            "sections": [],
        })
    };
    // An item gives the points that the section of a template asks for.
    let score = json!({
        "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 30.0,
    });
    let described = async move || {
        Json(json!({
            "title": "Mars", "qti_identifier": "mars", "root": ROOT, "path": "mars.xml",
            "outcomes": [score], "interactions": [], "context_variables": [], "adaptive_sections": [],
            "features": [], "vendor_extensions": [], "misfit_rules": [], "items": [],
        }))
    };
    let read_as = Arc::clone(&kept);
    let read = async move |Path((kind, _, _)): Path<(String, String, u32)>| {
        let document = match kind.as_str() {
            "tests" => TEST.to_owned(),
            "stimuli" => Passage {
                title: "Mars".to_owned(),
                language: "en".parse().expect("a language"),
                text: "<p>Which?</p>".parse().expect("a text"),
                sounds: Vec::new(),
                videos: Vec::new(),
                help: Vec::new(),
            }
            .document(&identifier("mars")),
            _ => question(
                Some(Points::ONE),
                Answers::Typed(Typed {
                    accepted: Accepted::Text(vec!["Mars".to_owned()]),
                    wrong_costs: Points::ZERO,
                }),
            )
            .document(&identifier("mars")),
        };
        if read_as.lock().expect("the answers").prints_a_variable {
            document.replace("Which?", r#"<qti-printed-variable identifier="N"/>"#)
        } else {
            document
        }
    };
    let held = async move |Path((kind, id)): Path<(String, String)>| {
        Json(content(kind.trim_end_matches('s'), &id))
    };
    let rooted = async |Json(asked): Json<Value>| {
        let placed = |member: &str, kind: &str| -> Value {
            asked[member]
                .as_array()
                .into_iter()
                .flatten()
                .map(|asked| json!({ kind: asked[kind], "version": 1, "path": "mars.xml" }))
                .collect()
        };
        let root = json!({
            "id": ROOT, "items": placed("items", "item"), "sections": placed("sections", "section"),
        });
        (StatusCode::CREATED, Json(root))
    };
    let refused = async move || {
        let (status, code) = kept.lock().expect("the answers").refusal;
        let problem = json!({
            "type": "about:blank", "title": "Refused", "status": status.as_u16(), "code": code,
            "detail": "the kernel refuses it",
        });
        (
            status,
            [(CONTENT_TYPE, "application/problem+json")],
            problem.to_string(),
        )
    };
    let app = Router::new()
        .route(
            "/v1/{kind}/{id}/versions/{version}/description",
            get(described),
        )
        .route("/v1/{kind}/{id}/versions/{version}", get(read))
        .route("/v1/{kind}/{id}", get(held))
        .route("/v1/roots", post(rooted))
        .fallback(refused);
    LocalServer::start(std::future::ready(app)).await
}

/// A question, as `POST /questions` takes it.
fn asked() -> Value {
    body(&Method::POST, "/v1/questions", "").expect("a question")
}

/// What `answer` of `operation`, sent to `stand` with `body`, is instead of
/// the problem `code` with `status`.
async fn departs(
    stand: &Stand,
    (operation, body): (&Operation, Option<Value>),
    status: StatusCode,
    code: &str,
) -> Option<String> {
    let request = if operation.template == "/v1/packages" {
        stand
            .request(operation)
            .header(CONTENT_TYPE, "application/zip")
            .body("a package")
    } else {
        with_body(stand.request(operation), &operation.method, body.as_ref())
    };
    departure(&request.send_checked().await, status, code, operation)
}

#[tokio::test]
async fn every_endpoint_passes_on_why_the_kernel_stores_or_delivers_nothing() {
    let kept = Arc::new(Mutex::new(Kept {
        refusal: (StatusCode::OK, ""),
        prints_a_variable: false,
    }));
    let kernel = refusing(Arc::clone(&kept)).await;
    let draft = Stand::on(kernel.url().as_str(), &[DRAFT, ASSEMBLED]).await;
    // Items are replaced once the examination is published, and questions
    // exchanged in a test that was not assembled.
    let published = Stand::on(kernel.url().as_str(), &[]).await;
    let mut departures = Vec::new();
    for (status, code) in [
        (StatusCode::UNPROCESSABLE_ENTITY, "invalid_content"),
        (StatusCode::UNPROCESSABLE_ENTITY, "content_not_deliverable"),
        (StatusCode::UNPROCESSABLE_ENTITY, "cat_engine_refused"),
        (StatusCode::UNPROCESSABLE_ENTITY, "item_pool_mismatch"),
        (StatusCode::BAD_GATEWAY, "cat_engine_failed"),
    ] {
        kept.lock().expect("the answers").refusal = (status, code);
        for operation in &promising(code) {
            let of_published = ["/rescoring", "/question-exchanges"];
            let stand = if of_published
                .iter()
                .any(|end| operation.template.ends_with(end))
            {
                &published
            } else {
                &draft
            };
            let body = match operation.template.as_str() {
                "/v1/previews" if code == "invalid_content" => Some(json!({ "question": asked() })),
                _ => body_of(operation),
            };
            departures.extend(departs(stand, (operation, body), status, code).await);
        }
    }
    assert!(departures.is_empty(), "{departures:#?}");
}

#[tokio::test]
async fn every_endpoint_that_reads_a_question_or_a_passage_refuses_content_that_is_neither() {
    let kernel = refusing(Arc::new(Mutex::new(Kept {
        refusal: (StatusCode::NOT_FOUND, "not_found"),
        prints_a_variable: true,
    })))
    .await;
    let stand = Stand::on(kernel.url().as_str(), &[]).await;
    let mut departures = Vec::new();
    let code = "question_not_editable";
    for operation in &promising(code) {
        let body = match operation.template.as_str() {
            "/v1/previews" => {
                let mut changed = asked();
                changed["item"] = json!(none("item"));
                changed["version"] = json!(1);
                Some(json!({ "question": changed }))
            }
            _ => body_of(operation),
        };
        departures.extend(departs(&stand, (operation, body), StatusCode::CONFLICT, code).await);
    }
    assert!(departures.is_empty(), "{departures:#?}");
}
