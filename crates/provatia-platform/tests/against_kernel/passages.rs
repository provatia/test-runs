//! Passages: stored once, shown beside each question about them, and
//! corrected without a change of a test that holds them.

use provatia_kernel_testing::move_to_item;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked};
use crate::questions::{create, created, recorded, red_planet};
use crate::support::{PreviewAttempt, signed_in};

/// The passage about the rivers of Mars that says `text`.
pub(crate) fn rivers(text: &str) -> Value {
    json!({
        "title": "The rivers of Mars",
        "language": "en",
        "text": format!("<p>{text}</p>"),
    })
}

/// The answer to a request with `session` to `path` that states `passage`,
/// under the idempotency key `key`.
pub(crate) async fn write(
    instance: &Instance,
    session: &str,
    path: &str,
    passage: &Value,
    key: &str,
) -> Answer {
    instance
        .with_session(Method::POST, path, session)
        .header("idempotency-key", key)
        .json(passage)
        .send_checked()
        .await
}

/// The test assembled with `session` of `questions` in one section.
pub(crate) async fn test_of_questions(
    instance: &Instance,
    session: &str,
    questions: &[Value],
) -> Value {
    let items: Vec<Value> = questions
        .iter()
        .map(|question| json!({ "item": question["id"] }))
        .collect();
    let assembly = json!({
        "title": "Mars",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Mars",
            "sections": [{ "title": "Mars", "items": items }],
        }],
    });
    instance
        .post("/v1/tests", session, &assembly)
        .await
        .json_with(StatusCode::CREATED)
}

/// platform/questions#Passage with two questions
/// platform/questions#Passage corrected
#[tokio::test]
async fn a_passage_is_shown_with_each_question_and_corrected_for_tests_to_come() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let passage = rivers("Water ran there.");
    let first = write(&instance, &session, "/v1/passages", &passage, "rivers").await;
    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    let repeated = write(&instance, &session, "/v1/passages", &passage, "rivers").await;
    let stored: Value = first.json();
    assert_eq!(repeated.json::<Value>(), stored);
    assert_eq!(stored["passage"], passage);
    let id = stored["id"].as_str().expect("an identifier");
    let path = format!("/v1/passages/{id}");
    assert_eq!(instance.read(&path, &session).await, stored);

    let mut questions = Vec::new();
    for key in ["first", "second"] {
        let mut question = red_planet();
        question["title"] = json!(format!("The {key} question"));
        question["passage"] = json!(id);
        let previewed = json!({ "question": question });
        let attempt = PreviewAttempt::of(&instance, &session, &previewed).await;
        assert!(
            attempt
                .item()
                .await
                .to_string()
                .contains("Water ran there.")
        );
        let answer = create(&instance, &session, &question, key).await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        let question: Value = answer.json();
        assert_eq!(question["passage"], id);
        assert_eq!(question["root"], stored["root"]);
        questions.push(question);
    }
    let before = test_of_questions(&instance, &session, &questions).await;

    let mut corrected = rivers("Water ran there once.");
    corrected["version"] = json!(1);
    let versions = format!("{path}/versions");
    for _ in 0..2 {
        let changed = write(&instance, &session, &versions, &corrected, "corrected").await;
        assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
        assert_eq!(changed.json::<Value>()["version"], 2);
    }
    let latest = instance.read(&path, &session).await;
    assert_eq!(latest["passage"], rivers("Water ran there once."));
    assert_eq!(
        instance.read(&format!("{path}?version=1"), &session).await,
        stored
    );

    let after = test_of_questions(&instance, &session, &questions).await;
    for (test, text) in [
        (&before, "Water ran there."),
        (&after, "Water ran there once."),
    ] {
        let attempt = PreviewAttempt::start(&instance, &session, test, 1).await;
        for key in ["I1", "I2"] {
            let shown = move_to_item(&attempt.token, &attempt.attempt, key).await;
            assert!(shown.to_string().contains(text), "{shown}");
        }
    }

    // A change of a question keeps its passage, which it does not state.
    let question = questions[0]["id"].as_str().expect("an identifier");
    let mut changed = red_planet();
    changed["version"] = json!(1);
    let versions = format!("/v1/questions/{question}/versions");
    let changed = write(&instance, &session, &versions, &changed, "question").await;
    assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
    assert_eq!(changed.json::<Value>()["passage"], id);

    let records = recorded(&instance, &session).await;
    for version in [1, 2] {
        let record = (
            "content.write".to_owned(),
            format!("{id}/versions/{version}"),
        );
        assert_eq!(records.iter().filter(|held| **held == record).count(), 1);
    }
}

#[tokio::test]
async fn a_question_about_no_passage_of_the_organization_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let (elsewhere, stranger, _) = signed_in(&[Role::Author]).await;
    let passage = rivers("Water ran there.");
    let own = write(&instance, &session, "/v1/passages", &passage, "own").await;
    let own: Value = own.json();
    let other = write(&elsewhere, &stranger, "/v1/passages", &passage, "other").await;
    let other: Value = other.json();
    for (passage, root, field) in [
        (&other["id"], None, "/passage"),
        (&own["id"], Some(&other["root"]), "/root"),
    ] {
        let mut question = red_planet();
        question["passage"] = passage.clone();
        if let Some(root) = root {
            question["root"] = root.clone();
        }
        let refused = create(
            &instance,
            &session,
            &question,
            field.trim_start_matches('/'),
        )
        .await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], field);
    }
    let path = format!(
        "/v1/passages/{}",
        other["id"].as_str().expect("an identifier")
    );
    let mut changed = passage;
    changed["version"] = json!(1);
    let read = instance.get(&path, &session).await;
    let versions = format!("{path}/versions");
    let written = write(&instance, &session, &versions, &changed, "changed").await;
    for refused in [read, written] {
        assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    }
}

/// platform/item-bank#Passage of a question in a question set
#[tokio::test]
async fn content_that_only_other_content_refers_to_is_refused_naming_it() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let rivers = rivers("Water ran there.");
    let passage = (write(&instance, &session, "/v1/passages", &rivers, "rivers").await)
        .json_with(StatusCode::CREATED)["id"]
        .clone();
    let mut question = red_planet();
    question["passage"] = passage.clone();
    let question = created(&instance, &session, &question).await["id"].clone();
    let set = json!({ "title": "Planets", "shuffle": false, "items": [{ "item": question }] });
    let set = (instance.post("/v1/question-sets", &session, &set).await)
        .json_with(StatusCode::CREATED)["id"]
        .clone();
    let delete = async |content: &Value| {
        let content = content.as_str().expect("an identifier");
        instance
            .delete(&format!("/v1/content/{content}"), &session)
            .await
    };

    for (content, referring, title) in [
        (
            &passage,
            &question,
            "Which planet is known as the red planet?",
        ),
        (&question, &set, "Planets"),
    ] {
        let refused = delete(content).await;

        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(
            refused.json::<Value>()["referenced_by"],
            json!({
                "examinations": 0,
                "test_versions": [],
                "content": [{ "content": referring, "title": title, "version": 1 }],
                "deliveries": [],
            })
        );
    }
    for content in [&set, &question, &passage] {
        let deleted = delete(content).await;
        assert_eq!(
            deleted.status(),
            StatusCode::NO_CONTENT,
            "{}",
            deleted.text()
        );
    }
}
