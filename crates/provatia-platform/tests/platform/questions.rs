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
pub(crate) fn request(changes: &Value) -> Value {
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
pub(crate) async fn assert_refused(path: &str, cases: &[(Value, &[&str])]) {
    let instance = Instance::start(NO_KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    for (body, expected) in cases {
        let answer = instance
            .with_session(Method::POST, path, &session)
            .json(body)
            .send_checked()
            .await;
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

/// `count` options, `O0` the first.
pub(crate) fn options(count: usize) -> Vec<Value> {
    (0..count)
        .map(|number| json!({ "id": format!("O{number}"), "text": "Mars" }))
        .collect()
}

/// platform/questions#No right option
/// platform/questions#Script in a text
/// platform/questions#Picture alone
/// platform/questions#Two things missing
#[tokio::test]
async fn a_question_out_of_its_bounds_is_refused_naming_each_member() {
    let cases: [(Value, &[&str]); 21] = [
        (json!({ "right": null }), &["/right"]),
        (json!({ "right": "C" }), &["/right"]),
        (
            json!({ "text": "<p>Which?</p><script>alert(1)</script>" }),
            &["/text"],
        ),
        (
            json!({ "text": "<details><summary>Hint</summary><p>It is red.</p></details><p>Which?</p>" }),
            &["/text"],
        ),
        (
            json!({ "text": "Which? <p>Mars</p>", "right": null }),
            &["/text", "/right"],
        ),
        (json!({ "text": "<p>?</p>" }), &["/title"]),
        (json!({ "title": "a".repeat(201) }), &["/title"]),
        (json!({ "language": "" }), &["/language"]),
        (json!({ "language": null }), &["/language"]),
        (json!({ "kind": "two_answers" }), &["/kind"]),
        (json!({ "points": 1000.5 }), &["/points"]),
        (json!({ "points": 0.125 }), &["/points"]),
        (json!({ "questions": 0 }), &["/questions"]),
        (json!({ "questions": 1000 }), &["/questions"]),
        (
            json!({ "text": "<p>Which?<img src=\"a.png\" alt=\"\" onerror=\"alert(1)\"/></p>" }),
            &["/text"],
        ),
        (
            json!({ "text": "<p><img src=\"mars.png\" alt=\"Mars\"/></p>" }),
            &["/title"],
        ),
        (
            json!({ "text": "<p>Which?<img src=\"mars.png\"/></p>", "right": null }),
            &["/text", "/right"],
        ),
        (
            json!({ "options": options(1), "right": "O0" }),
            &["/options"],
        ),
        (
            json!({ "options": options(21), "right": "O0" }),
            &["/options"],
        ),
        (
            json!({ "options": [{ "id": "B", "text": "Mars" }, { "id": "B", "text": "" }] }),
            &["/options/1/id", "/options/1/text"],
        ),
        (
            json!({ "options": [{ "id": "1", "text": "<p>Mars</p>" }, { "id": "B" }] }),
            &["/options/0/id", "/options/0/text", "/options/1/text"],
        ),
    ];
    let cases = cases.map(|(changes, expected)| (request(&changes), expected));
    assert_refused("/v1/questions", &cases).await;
}

/// platform/questions#Picture without a description
#[tokio::test]
async fn a_picture_without_a_description_is_named_by_its_number() {
    let instance = Instance::start(NO_KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Author])
        .await;
    let text = r#"<p>Which?<img src="a.png" alt="Mars"/><img src="b.png"/></p>"#;
    let refused = instance
        .with_session(Method::POST, "/v1/questions", &session)
        .json(&request(&json!({ "text": text })))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["errors"][0]["field"], "/text");
    let detail = problem["errors"][0]["detail"].as_str().expect("a detail");
    assert!(detail.contains("what picture 2 shows"), "{detail}");
}

/// The request of the kind `kind` that states `members` in the place of the
/// options and the right one.
pub(crate) fn of_kind(kind: &str, members: &Value) -> Value {
    let mut changes = json!({ "kind": kind, "options": null, "right": null });
    let stated = changes.as_object_mut().expect("an object");
    stated.extend(members.as_object().expect("an object").clone());
    request(&changes)
}

/// platform/questions#Any number may be chosen
#[tokio::test]
async fn answers_to_choose_out_of_their_bounds_are_refused_naming_each_member() {
    let columns = json!([{ "id": "T", "text": "True" }, { "id": "F", "text": "False" }]);
    let scored = |points: [Option<u32>; 2]| {
        let mut options = options(2);
        for (option, points) in options.iter_mut().zip(points) {
            if let Some(points) = points {
                option["points"] = json!(points);
            }
        }
        json!(options)
    };
    let each_right = |choose: &Value| {
        of_kind(
            "several_answers",
            &json!({
                "options": options(5),
                "right": ["O1", "O2"],
                "points_for": "each_right",
                "choose": choose,
            }),
        )
    };
    let cases: [(Value, &[&str]); 12] = [
        (
            request(&json!({ "options": scored([Some(1), None]), "right": "O0" })),
            &["/options"],
        ),
        (
            request(&json!({
                "options": scored([Some(1), Some(0)]),
                "right": "O0",
                "points": 1,
                "wrong_costs": 1,
            })),
            &["/wrong_costs", "/points"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": [] }),
            ),
            &["/right"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O1", "O1"] }),
            ),
            &["/right/1"],
        ),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O3"], "points_for": "most" }),
            ),
            &["/right/0", "/points_for"],
        ),
        (each_right(&json!(null)), &["/choose/greatest"]),
        (each_right(&json!({ "least": 1 })), &["/choose/greatest"]),
        (each_right(&json!({ "greatest": 3 })), &["/choose/greatest"]),
        (
            of_kind(
                "several_answers",
                &json!({ "options": options(3), "right": ["O1"], "wrong_costs": 1 }),
            ),
            &["/wrong_costs"],
        ),
        (
            of_kind(
                "statements",
                &json!({
                    "columns": columns,
                    "statements": [
                        { "id": "S1", "text": "Mars is red.", "right": ["T"] },
                        { "id": "T", "text": "Mars is a star.", "right": ["F"] },
                        { "id": "S3", "text": "Mars is flat.", "right": ["S1"] },
                    ],
                }),
            ),
            &["/statements/1/id", "/statements/2/right/0"],
        ),
        (
            of_kind(
                "statements",
                &json!({
                    "columns": columns,
                    "statements": [{ "id": "S1", "text": "Mars is red.", "right": ["T"] }],
                    "points_for": "each_right",
                }),
            ),
            &["/points_for"],
        ),
        (
            of_kind(
                "statements",
                &json!({ "columns": columns, "statements": [] }),
            ),
            &["/statements"],
        ),
    ];
    assert_refused("/v1/questions", &cases).await;
}

#[tokio::test]
async fn answers_typed_written_or_spoken_out_of_their_bounds_are_refused_naming_each_member() {
    let cases: [(Value, &[&str]); 9] = [
        (
            of_kind("typed", &json!({ "accepted": ["4"] })),
            &["/answer"],
        ),
        (
            of_kind(
                "typed",
                &json!({ "answer": "number", "accepted": ["4", "4.0"] }),
            ),
            &["/accepted/1"],
        ),
        (
            of_kind("typed", &json!({ "answer": "number", "accepted": ["3,5"] })),
            &["/accepted/0"],
        ),
        (
            of_kind(
                "typed",
                &json!({ "answer": "text", "accepted": ["Mars", " MARS ", "", " "] }),
            ),
            &["/accepted/1", "/accepted/2", "/accepted/3"],
        ),
        (
            of_kind(
                "typed",
                &json!({ "answer": "text", "accepted": ["a".repeat(201)] }),
            ),
            &["/accepted/0"],
        ),
        (
            of_kind(
                "essay",
                &json!({ "least_words": 250, "greatest_words": 100 }),
            ),
            &["/least_words"],
        ),
        (
            of_kind("essay", &json!({ "greatest_words": 0 })),
            &["/greatest_words"],
        ),
        (
            of_kind(
                "spoken",
                &json!({ "prepare_seconds": 601, "speak_seconds": 0 }),
            ),
            &["/prepare_seconds", "/speak_seconds"],
        ),
        (
            of_kind(
                "essay",
                &json!({ "guide": "<audio src=\"a.mp3\"/>", "explanation": "<audio src=\"a.mp3\"/>" }),
            ),
            &["/explanation", "/guide"],
        ),
    ];
    assert_refused("/v1/questions", &cases).await;
}

#[tokio::test]
async fn a_sound_that_nothing_stands_for_is_refused_naming_it() {
    let cases: [(Value, &[&str]); 5] = [
        (
            request(&json!({ "text": "<p>Listen.</p><audio src=\"a.mp3\"/>" })),
            &["/sounds"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3" }],
            })),
            &["/sounds/0/transcript"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "transcript": "<p>Mars.</p>", "tests_listening": true, "plays": 11 }],
            })),
            &["/sounds/0/tests_listening", "/sounds/0/plays"],
        ),
        (
            request(&json!({
                "text": "<p>Listen.</p><audio src=\"a.mp3\"/>",
                "sounds": [
                    { "file": "a.mp3", "transcript": "" },
                    { "file": "a.mp3", "tests_listening": true },
                    { "file": "b.mp3", "tests_listening": true },
                ],
            })),
            &["/sounds/0/transcript", "/sounds/1/file", "/sounds/2/file"],
        ),
        (
            request(
                &json!({ "text": "<p>Listen.</p><audio src=\"a.mp3\"/><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "tests_listening": true }] }),
            ),
            &["/text"],
        ),
    ];
    assert_refused("/v1/questions", &cases).await;
}

#[tokio::test]
async fn a_passage_out_of_its_bounds_is_refused_naming_each_member() {
    let passage = json!({ "title": "Mars", "language": "en", "text": "<p>Mars is red.</p>" });
    let with = |changes: Value| {
        let mut passage = passage.clone();
        for (name, value) in changes.as_object().expect("an object") {
            passage[name] = value.clone();
        }
        passage
    };
    let cases: [(Value, &[&str]); 4] = [
        (json!({}), &["/title", "/language", "/text"]),
        (with(json!({ "title": "a".repeat(201) })), &["/title"]),
        (
            with(json!({ "text": "<p>Mars</p><script>alert(1)</script>", "root": "mars" })),
            &["/root", "/text"],
        ),
        (
            with(json!({
                "text": "<p>Mars</p><audio src=\"a.mp3\"/>",
                "sounds": [{ "file": "a.mp3", "tests_listening": true, "plays": 2 }],
            })),
            &["/sounds/0/plays"],
        ),
    ];
    assert_refused("/v1/passages", &cases).await;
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
async fn a_question_written_with_a_read_scope_is_refused_naming_the_scope() {
    let instance = Instance::start(NO_KERNEL).await;
    let secret = reader(&instance).await;
    let refused = instance
        .request(Method::POST, "/v1/questions")
        .header(AUTHORIZATION, format!("Bearer {secret}"))
        .json(&request(&json!({})))
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "missing_scope");
    let detail = problem["detail"].as_str().expect("a detail");
    assert!(detail.contains("content:write"), "{detail}");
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
