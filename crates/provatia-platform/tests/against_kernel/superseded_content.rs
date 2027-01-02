//! What the test of a draft holds in an earlier version than the item bank
//! has: named until the draft offers a version of the test that holds the
//! latest, and in the answer to a publication.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::assembled_tests::assembled;
use crate::instance::Instance;
use crate::passages::rivers;
use crate::questions::{create, red_planet};
use crate::support::{
    PreviewAttempt, examination_of, open_window, organization_of, publish, signed_in,
};

/// Stores what `body` states at `path` with `session`, and returns the
/// identifier of what was stored.
async fn store(instance: &Instance, session: &str, path: &str, body: &Value) -> Value {
    let stored = instance.post(path, session, body).await;
    stored.json_with(StatusCode::CREATED)["id"].clone()
}

/// The path of the versions of `content`, of the collection `collection`.
fn versions(collection: &str, content: &Value) -> String {
    let content = content.as_str().expect("an identifier");
    format!("/v1/{collection}/{content}/versions")
}

/// Has the draft `examination` offer version `version` of its test.
async fn offer(instance: &Instance, session: &str, examination: &str, version: u32) {
    let path = format!("/v1/examinations/{examination}");
    let change = json!({ "test_version": version });
    let changed = instance.patch(&path, session, &change).await;
    changed.json_with(StatusCode::OK);
}

/// The version of its test that the draft `examination` offers, the latest one,
/// and what it names in an earlier version than there is, as `session` reads it.
async fn told(instance: &Instance, session: &str, examination: &str) -> [Value; 3] {
    let path = format!("/v1/examinations/{examination}");
    let read = instance.read(&path, session).await;
    ["test_version", "latest_test_version", "superseded_content"].map(|name| read[name].clone())
}

/// platform/examinations#Question corrected before anybody sat
/// platform/examinations#Question set from which a question was taken
/// platform/examinations#Corrected question read by an invigilator
/// platform/examinations#Draft of an earlier version of its test
#[tokio::test]
async fn a_draft_names_what_was_corrected_until_its_test_holds_the_latest() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let ran = |text: &str| rivers(&format!("Water ran {text}."));
    let passage = store(&instance, &session, "/v1/passages", &ran("there")).await;
    let mut questions = Vec::new();
    for title in ["Red", "Small", "Large"] {
        let mut question = red_planet();
        question["title"] = json!(title);
        if title == "Red" {
            question["passage"] = passage.clone();
        }
        let created = create(&instance, &session, &question, title).await;
        questions.push(created.json_with(StatusCode::CREATED)["id"].clone());
    }
    let [red, small, large] = questions.as_slice() else {
        panic!("three questions are written")
    };
    let sizes = |items: &[&Value]| {
        let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
        json!({ "title": "Sizes", "shuffle": false, "items": items })
    };
    let set = store(
        &instance,
        &session,
        "/v1/question-sets",
        &sizes(&[small, large]),
    )
    .await;
    let assembly = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Planets",
            "sections": [
                { "title": "Mars", "items": [{ "item": red }] },
                { "question_set": set },
            ],
        }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let draft = examination_of(&instance, &session, (&test, 0), &open_window()).await;
    let nothing = json!([]);
    assert_eq!(
        told(&instance, &session, &draft).await,
        [json!(1), json!(1), nothing.clone()]
    );

    let mut corrected = red_planet();
    corrected["title"] = json!("Red");
    corrected["version"] = json!(1);
    corrected["right"] = json!("A");
    store(&instance, &session, &versions("questions", red), &corrected).await;
    let named = |id: &Value, kind: &str, title: &str| json!({ "id": id, "kind": kind, "version": 1, "latest_version": 2, "title": title });
    let question = named(red, "item", "Red");
    assert_eq!(
        told(&instance, &session, &draft).await,
        [json!(1), json!(1), json!([question])]
    );
    let mut once = ran("there once");
    once["version"] = json!(1);
    store(&instance, &session, &versions("passages", &passage), &once).await;
    let without = sizes(&[small]);
    let of_set = versions("question-sets", &set);
    store(&instance, &session, &of_set, &without).await;
    let passage = named(&passage, "stimulus", "The rivers of Mars");
    let mut expected = json!([passage, question, named(&set, "section", "Sizes")]);
    assert_eq!(
        told(&instance, &session, &draft).await[2],
        expected,
        "with titles"
    );
    let organization = organization_of(&instance).await;
    let invigilator = instance
        .staff_session(organization, "eka@example.org", &[Role::Invigilator])
        .await;
    for content in expected.as_array_mut().expect("a list") {
        content.as_object_mut().expect("a member").remove("title");
    }
    assert_eq!(
        told(&instance, &invigilator, &draft).await[2],
        expected,
        "without titles"
    );

    let next = versions("tests", &test["id"]);
    store(&instance, &session, &next, &test["assembly"]).await;
    let [offered, latest, held] = told(&instance, &session, &draft).await;
    assert_eq!([offered, latest], [json!(1), json!(2)]);
    let held = held.as_array().expect("a list").iter();
    let held: Vec<&Value> = held.map(|content| &content["in_latest_test"]).collect();
    assert_eq!(held, [&json!(true); 3]);
    offer(&instance, &session, &draft, 2).await;
    assert_eq!(
        told(&instance, &session, &draft).await,
        [json!(2), json!(2), nothing.clone()]
    );
    let presented = PreviewAttempt::start(&instance, &session, &test, 2).await;
    let shown = presented.item().await.to_string();
    assert!(shown.contains("Water ran there once."), "{shown}");
    assert_eq!(presented.item_identifiers().await.len(), 2);
}

/// platform/examinations#Question put back before anybody sat
#[tokio::test]
async fn a_draft_names_the_earlier_version_that_a_question_is_again() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let mut question = red_planet();
    question["title"] = json!("Red");
    let created = create(&instance, &session, &question, "Red").await;
    let red = created.json_with(StatusCode::CREATED)["id"].clone();
    let right = question["right"].clone();
    let corrects = async |right: Value, version: u32| {
        let mut next = question.clone();
        next["version"] = json!(version);
        next["right"] = right;
        store(&instance, &session, &versions("questions", &red), &next).await;
    };
    corrects(json!("A"), 1).await;
    let section = json!({ "title": "Mars", "items": [{ "item": red }] });
    let assembly = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Planets", "sections": [section] }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let draft = examination_of(&instance, &session, (&test, 0), &open_window()).await;

    corrects(right, 2).await;
    let mut named = json!({
        "id": red, "kind": "item", "version": 2, "latest_version": 3, "restored_version": 1,
        "title": "Red",
    });
    let held = told(&instance, &session, &draft).await;
    assert_eq!(held, [json!(1), json!(1), json!([named])]);

    let mut pinned = test["assembly"].clone();
    let next = versions("tests", &test["id"]);
    for (version, is_held) in [(2, false), (3, true)] {
        pinned["parts"][0]["sections"][0]["items"][0]["version"] = json!(version);
        store(&instance, &session, &next, &pinned).await;
        named["in_latest_test"] = json!(is_held);
        let held = told(&instance, &session, &draft).await;
        assert_eq!(held, [json!(1), json!(version), json!([named])]);
    }
}

/// platform/examinations#Examination published with a wrong key
#[tokio::test]
async fn a_publication_names_what_its_test_holds_in_an_earlier_version() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let mut question = red_planet();
    question["title"] = json!("Red");
    let created = create(&instance, &session, &question, "Red").await;
    let red = created.json_with(StatusCode::CREATED)["id"].clone();
    let section = json!({ "title": "Mars", "items": [{ "item": red }] });
    let assembly = json!({
        "title": "Planets",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Planets", "sections": [section] }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let mut drafts = Vec::new();
    for _ in 0..2 {
        drafts.push(examination_of(&instance, &session, (&test, 0), &open_window()).await);
    }
    question["version"] = json!(1);
    question["right"] = json!("A");
    store(&instance, &session, &versions("questions", &red), &question).await;
    let next = versions("tests", &test["id"]);
    store(&instance, &session, &next, &test["assembly"]).await;
    offer(&instance, &session, &drafts[0], 2).await;

    let mut published = Vec::new();
    for draft in &drafts {
        let answer = publish(&instance, &session, draft).await;
        let answer = answer.json_with(StatusCode::OK);
        let named = answer["corrected_content"].as_array().expect("a list");
        let named: Vec<Value> = named.iter().map(|named| named["title"].clone()).collect();
        published.push(named.contains(&json!("Red")));
    }
    assert_eq!(published, [false, true]);
}
