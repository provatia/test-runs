//! The questions refused before the kernel is asked.

use provatia_platform::access::Role;
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Instance, SendChecked};

/// The URL of a kernel no test of this module asks.
const NO_KERNEL: &str = "http://127.0.0.1:9";

/// A request of a question, with the members of `changes` in place of its
/// own, and without those that `changes` holds as `null`.
fn request(changes: &Value) -> Value {
    let mut request = json!({
        "kind": "one_answer",
        "language": "en",
        "text": "<p>Which planet is known as the red planet?</p>",
        "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
        "right": "B",
    });
    let members = request.as_object_mut().expect("an object");
    for (name, value) in changes.as_object().expect("an object of members") {
        if value.is_null() {
            members.remove(name);
        } else {
            members.insert(name.clone(), value.clone());
        }
    }
    request
}

/// Fails unless a request to `path` with the body of each of `cases` is
/// refused, naming the members beside it in order.
async fn assert_refused(path: &str, cases: &[(Value, &[&str])]) {
    let instance = Instance::start(NO_KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    for (body, expected) in cases {
        let answer = instance.post(path, &session, body).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        let problem: Value = answer.json();
        assert_eq!(problem["code"], "invalid_request");
        let fields: Vec<&Value> = problem["errors"]
            .as_array()
            .expect("the invalid fields")
            .iter()
            .map(|error| &error["field"])
            .collect();
        assert_eq!(fields, *expected, "{body}: {problem}");
    }
}

#[tokio::test]
async fn a_question_and_a_passage_out_of_their_bounds_are_refused_naming_each_member() {
    let question = request(&json!({ "root": "mars", "passage": "mars", "right": null }));
    let members: &[&str] = &["/root", "/passage", "/right"];
    assert_refused("/v1/questions", &[(question, members)]).await;
    let passage = json!({ "root": "mars", "title": "Mars", "language": "en" });
    let members: &[&str] = &["/root", "/text"];
    assert_refused("/v1/passages", &[(passage, members)]).await;
}

/// The secret of a platform credential that reads content and changes none.
async fn reader(instance: &Instance) -> String {
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let credential = instance
        .platform_credential(&administrator, &["content:read"])
        .await;
    credential["secret"].as_str().expect("a secret").to_owned()
}

/// platform/access#Question written with a read scope
#[tokio::test]
async fn a_question_previewed_with_a_read_scope_is_refused_naming_the_scope() {
    let instance = Instance::start(NO_KERNEL).await;
    let secret = reader(&instance).await;
    let refused = instance
        .request(Method::POST, "/v1/previews")
        .header(AUTHORIZATION, format!("Bearer {secret}"))
        .json(&json!({ "question": request(&json!({})) }))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let detail = refused.json::<Value>()["detail"].to_string();
    assert!(detail.contains("content:write"), "{detail}");
}

/// platform/item-bank#Set out of its bounds
#[tokio::test]
async fn a_question_set_out_of_its_bounds_is_refused_naming_each_member() {
    let item = json!({ "item": "itm_01m92pkxq2ebc9va3d6mefk9v4" });
    let with = |changes: Value| {
        let mut set = json!({ "title": "Ratios", "items": [item, item] });
        for (name, value) in changes.as_object().expect("an object") {
            set[name] = value.clone();
        }
        set
    };
    let cases: [(Value, &[&str]); 6] = [
        (json!({}), &["/title", "/items"]),
        (with(json!({ "items": [] })), &["/items"]),
        (
            with(json!({ "items": vec![item.clone(); 201] })),
            &["/items"],
        ),
        (with(json!({ "select": 3 })), &["/select"]),
        (
            with(json!({ "items": [{ "item": "mars" }, { "version": 0 }] })),
            &["/items/0/item", "/items/1/item", "/items/1/version"],
        ),
        (
            with(json!({ "instructions": "<p><img src=\"a.png\" alt=\"A\"/></p>", "title": "" })),
            &["/title", "/instructions"],
        ),
    ];
    assert_refused("/v1/question-sets", &cases).await;
}
