//! Questions and passages read through the API, changed in their title
//! alone, and stored: what a request does not carry would be lost.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query};
use axum::routing::{get, post};
use axum::{Json, Router};
use provatia_authoring::questions::Question;
use provatia_authoring::questions::passage::{Passage, PassageReference};
use provatia_platform::access::Role;
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Instance, SendChecked};
use crate::kernel::refusal;
use crate::support::{identifier, passage, question};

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
    let described = async || {
        Json(json!({
            "title": "Mars", "qti_identifier": "mars", "root": "rot_00000000000000000000000001",
            "path": "mars.xml", "outcomes": [], "interactions": [], "context_variables": [],
            "adaptive_sections": [], "features": [], "vendor_extensions": [],
            "misfit_rules": [], "plays_sound": false, "items": [],
        }))
    };
    let held = async |Path(id): Path<String>, Query(asked): Query<HashMap<String, u32>>| match asked
        .get("version")
    {
        Some(&MISSING) => Err(refusal(StatusCode::NOT_FOUND, "not_found")),
        version => Ok(Json(content(&id, version.copied().unwrap_or(1)))),
    };
    let read = Arc::clone(&document);
    let read = async move |Path((_, version)): Path<(String, u32)>| {
        if version == MISSING {
            return Err(refusal(StatusCode::NOT_FOUND, "not_found"));
        }
        Ok(read.lock().expect("the document").clone())
    };
    let stored = async move |Path(id): Path<String>, body: String| {
        *document.lock().expect("the document") = body;
        (StatusCode::CREATED, Json(content(&id, 2)))
    };
    let listed = async || {
        let passage = content("stm_00000000000000000000000001", 1);
        Json(json!({ "data": [passage], "next_cursor": null }))
    };
    let app = Router::new()
        .route(
            "/v1/content/{id}/versions/{version}/description",
            get(described),
        )
        .route("/v1/content/{id}", get(held))
        .route("/v1/content/{id}/versions/{version}", get(read))
        .route("/v1/content/{id}/versions", post(stored))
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
    held: Arc<Mutex<String>>,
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

    /// Has the kernel hold `document` as the latest of both.
    pub(crate) fn hold(&self, document: String) {
        *self.held.lock().expect("the document") = document;
    }

    /// What is stored once `document`, read at `path` as `member`, is sent
    /// back with `changes`.
    async fn change(
        &self,
        document: String,
        (path, member): (&str, &str),
        changes: &Value,
    ) -> String {
        self.hold(document);
        let read = self
            .instance
            .get(&format!("{path}?version=1"), &self.session)
            .await;
        assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
        let read: Value = read.json();
        let mut body = read[member].clone();
        body["version"] = json!(1);
        let members = body.as_object_mut().expect("an object");
        members.extend(changes.as_object().expect("the changes").clone());
        let answer = self
            .instance
            .with_session(Method::POST, &format!("{path}/versions"), &self.session)
            .header("idempotency-key", Uuid::now_v7().to_string())
            .json(&body)
            .send_checked()
            .await;
        assert_eq!(
            answer.status(),
            StatusCode::CREATED,
            "{body}: {}",
            answer.text()
        );
        self.held.lock().expect("the document").clone()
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
    let changes = json!({ "title": title });

    let mut question = question();
    question.common.passage = Some(PassageReference {
        identifier: identifier("mars"),
        href: "mars.xml".to_owned(),
    });
    let document = question.document(&identifier("items"));
    let stored = author.change(document, QUESTION, &changes).await;
    title.clone_into(&mut question.common.title);
    assert_eq!(Question::read(&stored), Ok(question));

    let mut passage = passage();
    let document = passage.document(&identifier("stimuli"));
    let stored = author.change(document, PASSAGE, &changes).await;
    title.clone_into(&mut passage.title);
    assert_eq!(Passage::read(&stored), Ok(passage));
}
