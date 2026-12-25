//! Questions and passages read through the API, changed in their title
//! alone, and stored: what a request does not carry would be lost.

use std::sync::{Arc, Mutex};

use axum::extract::Path;
use axum::routing::{get, post};
use axum::{Json, Router};
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use provatia_platform::access::Role;
use provatia_platform::content::questions::documents::passage::Passage;
use provatia_platform::content::questions::documents::points::Points;
use provatia_platform::content::questions::documents::typed::{Accepted, Typed};
use provatia_platform::content::questions::documents::{Answers, Question};
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Instance, SendChecked};
use crate::kernel::refusal;
use crate::question_documents::{any_passage, any_question, identifier, question};

/// The questions drawn, among them several of each kind.
const DRAWN: usize = 256;

/// The version of either that the stand-in does not hold.
pub(crate) const MISSING: u32 = 9;

/// Version `version` of the content object `id`, as the kernel answers it.
fn content(id: &str, version: u32) -> Value {
    json!({
        "id": id, "kind": "stimulus", "qti_identifier": "mars", "title": "Mars",
        "version": version, "root": "rot_00000000000000000000000001", "path": "mars.xml",
        "created_at": "2026-12-05T09:05:37Z",
    })
}

/// A kernel that holds one item and one stimulus, whose latest document,
/// whichever of the two was asked for, is `document`.
async fn holding(document: Arc<Mutex<String>>) -> LocalServer {
    let described = async |Path((kind, _, _)): Path<(String, String, u32)>| {
        Json(json!({
            "title": "Mars", "qti_identifier": kind, "root": "rot_00000000000000000000000001",
            "path": "mars.xml", "outcomes": [], "interactions": [], "context_variables": [],
            "adaptive_sections": [], "features": [], "vendor_extensions": [],
            "misfit_rules": [], "items": [],
        }))
    };
    let read = Arc::clone(&document);
    let read = async move |Path((_, _, version)): Path<(String, String, u32)>| {
        if version == MISSING {
            return Err(refusal(StatusCode::NOT_FOUND, "not_found"));
        }
        Ok(read.lock().expect("the document").clone())
    };
    let stored = async move |Path((_, id)): Path<(String, String)>, body: String| {
        *document.lock().expect("the document") = body;
        (StatusCode::CREATED, Json(content(&id, 2)))
    };
    let listed = async || {
        let passage = content("stm_00000000000000000000000001", 1);
        Json(json!({ "data": [passage], "next_cursor": null }))
    };
    let app = Router::new()
        .route(
            "/v1/{kind}/{id}/versions/{version}/description",
            get(described),
        )
        .route("/v1/{kind}/{id}/versions/{version}", get(read))
        .route("/v1/{kind}/{id}/versions", post(stored))
        .route("/v1/content", get(listed))
        .route(
            "/v1/assets",
            post(async || (StatusCode::CREATED, Json(json!({})))),
        );
    LocalServer::start(std::future::ready(app)).await
}

/// An author at an instance whose kernel holds one item and one stimulus.
pub(crate) struct Author {
    /// The latest document of whichever of the two was asked for.
    pub(crate) held: Arc<Mutex<String>>,
    pub(crate) instance: Instance,
    pub(crate) session: String,
    _kernel: LocalServer,
}

impl Author {
    pub(crate) async fn new() -> Self {
        let held = Arc::new(Mutex::new(String::new()));
        let kernel = holding(Arc::clone(&held)).await;
        let instance = Instance::start(kernel.url().as_str()).await;
        let organization = instance.database.store_organization("Northfield").await;
        let session = instance
            .staff_session(organization, "rina@example.org", &[Role::Author])
            .await;
        Self {
            held,
            instance,
            session,
            _kernel: kernel,
        }
    }

    /// What is stored once `document`, read at `path` as `member`, is sent
    /// back with `changes`, of which `null` takes a member out; `None` where that is refused, naming what no
    /// author may state, as a video without captions.
    async fn change(
        &self,
        document: String,
        (path, member): (&str, &str),
        changes: Value,
    ) -> Option<String> {
        *self.held.lock().expect("the document") = document;
        let read = self
            .instance
            .with_session(Method::GET, &format!("{path}?version=1"), &self.session)
            .send_checked()
            .await;
        assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
        let read: Value = read.json();
        let mut body = read[member].clone();
        body["version"] = json!(1);
        let members = body.as_object_mut().expect("an object");
        members.extend(changes.as_object().expect("the changes").clone());
        members.retain(|_, value| !value.is_null());
        let answer = self
            .instance
            .with_session(Method::POST, &format!("{path}/versions"), &self.session)
            .header("idempotency-key", Uuid::now_v7().to_string())
            .json(&body)
            .send_checked()
            .await;
        if answer.status() == StatusCode::UNPROCESSABLE_ENTITY {
            let refused: Value = answer.json();
            assert_ne!(refused["errors"], json!([]), "{refused}");
            return None;
        }
        assert_eq!(
            answer.status(),
            StatusCode::CREATED,
            "{body}: {}",
            answer.text()
        );
        Some(self.held.lock().expect("the document").clone())
    }
}

/// The question that the stand-in holds.
const QUESTION: (&str, &str) = ("/v1/questions/itm_00000000000000000000000001", "question");

/// The passage that it holds.
const PASSAGE: (&str, &str) = ("/v1/passages/stm_00000000000000000000000001", "passage");

/// platform/questions#Question read as it was written
#[tokio::test]
async fn a_change_of_a_title_loses_nothing_of_a_question_or_a_passage() {
    let author = Author::new().await;
    let title = "Another title";
    let mut runner = TestRunner::default();
    let mut stored_questions = 0;

    for _ in 0..DRAWN {
        let drawn = any_question().new_tree(&mut runner);
        let mut question = drawn.expect("a question").current();
        let document = question.document(&identifier("items"));
        let changes = json!({ "title": title });
        let Some(stored) = author.change(document, QUESTION, changes).await else {
            continue;
        };
        title.clone_into(&mut question.common.title);
        assert_eq!(Question::read(&stored), Ok(question));
        stored_questions += 1;
    }
    for _ in 0..DRAWN / 8 {
        let drawn = any_passage().new_tree(&mut runner);
        let mut passage = drawn.expect("a passage").current();
        let document = passage.document(&identifier("stimuli"));
        let changes = json!({ "title": title });
        let Some(stored) = author.change(document, PASSAGE, changes).await else {
            continue;
        };
        title.clone_into(&mut passage.title);
        assert_eq!(Passage::read(&stored), Ok(passage));
    }

    assert!(
        stored_questions > DRAWN / 4,
        "{stored_questions} of {DRAWN} were stored"
    );
}

/// platform/questions#Accepted text with a space after it
#[tokio::test]
async fn an_accepted_text_is_kept_without_the_white_space_around_it() {
    let author = Author::new().await;
    let typed = Answers::Typed(Typed {
        accepted: Accepted::Text(vec!["Mons Olympus".to_owned()]),
        wrong_costs: Points::ZERO,
    });
    let texts = json!(["Olympus Mons ", "\u{a0}Mons Olympus"]);
    let answer = json!({ "answer": "text", "accepted": texts });
    let mut part = answer.clone();
    part["id"] = json!("p1");
    part["kind"] = json!("typed");
    part["text"] = json!("<p>What is it called?</p>");
    let mut second = part.clone();
    second["id"] = json!("p2");
    let mut gap = answer.clone();
    gap["id"] = json!("g1");
    let gapped = "<p>It is <span id=\"g1\"/>.</p>";
    for changes in [
        answer,
        json!({
            "kind": "parts", "parts": [part, second],
            "answer": null, "accepted": null, "wrong_costs": null,
        }),
        json!({
            "kind": "gaps", "filled": "typed", "text": gapped, "gaps": [gap],
            "answer": null, "accepted": null, "wrong_costs": null,
        }),
    ] {
        let document = question(Some(Points::ONE), typed.clone()).document(&identifier("items"));
        let stored = author.change(document, QUESTION, changes).await;
        let stored = stored.expect("the question is stored");
        for text in ["Olympus Mons", "Mons Olympus"] {
            assert!(stored.contains(&format!("map-key=\"{text}\"")), "{stored}");
        }
    }
}
