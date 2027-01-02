//! A later version of a question, by what of it is another than what an
//! examination presents and scores it by: what the list of the corrected
//! content, the release, and a publication say of it, and which version a
//! rescoring refuses.

use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::assembled_tests::assembled;
use crate::changed_questions::change;
use crate::exchanged_questions::imported;
use crate::instance::Instance;
use crate::pass_marks::scored_package;
use crate::questions::{create, red_planet, test_of};
use crate::release_at_completion::{answer, started};
use crate::rescoring::rescore;
use crate::support::{Published, end, examination_of, open_window, publish, signed_in};

/// The red planet question called `title`.
fn called(title: &str) -> Value {
    let mut question = red_planet();
    question["title"] = json!(title);
    question
}

/// `test`, which holds one question first, published by an author who is an
/// administrator, answered with `choice` by its one candidate, and closed.
async fn answered(
    signed_in: (Instance, String, IssuedCredential),
    test: &Value,
    choice: &str,
) -> Published {
    let (instance, session, credential) = signed_in;
    let examination = examination_of(&instance, &session, (test, 1), &open_window()).await;
    let answer_to_it = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer_to_it).await;
    let (_, token, attempt) = started(&published, 0).await;
    answer(&token, &attempt, "I1", choice).await;
    end(&token, &attempt).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published
}

/// What was corrected since the examination of `published`, of `kind`.
async fn corrected(published: &Published, kind: &str) -> Vec<Value> {
    let path = format!(
        "/v1/examinations/{}/corrected-content",
        published.examination
    );
    let listed = published.instance.read(&path, &published.session).await;
    let mut listed = listed["data"].as_array().expect("a page").clone();
    listed.retain(|content| content["kind"] == kind);
    listed
}

/// The titles of the questions that the release of `published` names, each
/// with whether it is an earlier version again, and whether one like it was
/// replaced there.
async fn named_at_release(published: &Published) -> Vec<Value> {
    let path = format!("/v1/examinations/{}/release", published.examination);
    let counted = published.instance.read(&path, &published.session).await;
    questions_of(&counted)
}

/// The same of the questions that `answered` names as corrected.
fn questions_of(answered: &Value) -> Vec<Value> {
    let named = answered["corrected_content"].as_array().expect("a list");
    named
        .iter()
        .filter(|content| content["kind"] == "item")
        .map(|content| {
            json!([
                content["title"],
                content["restored"],
                content["was_replaced"]
            ])
        })
        .collect()
}

/// platform/rescoring#Option reworded and made the right answer
/// platform/rescoring#Right answer that candidates did not have
#[tokio::test]
async fn a_later_version_says_what_of_the_question_it_changes_and_none_scores_an_unseen_option() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let mut questions = Vec::new();
    for title in ["Reworded", "Renamed", "Extended"] {
        let question = create(&instance, &session, &called(title), title).await;
        questions.push(question.json_with(StatusCode::CREATED)["id"].clone());
    }
    let items: Vec<Value> = questions.iter().map(|id| json!({ "item": id })).collect();
    let assembly = json!({
        "title": "Mars",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Mars", "sections": [{ "title": "Mars", "items": items }] }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let published = answered((instance, session, credential), &test, "D").await;
    let (instance, session) = (&published.instance, published.session.as_str());

    let mut reworded = called("Reworded");
    reworded["options"][3]["text"] = json!("The fourth planet");
    reworded["right"] = json!("D");
    let mut extended = called("Extended");
    let fifth = json!({ "id": "E", "text": "The fourth planet" });
    extended["options"]
        .as_array_mut()
        .expect("the options")
        .push(fifth);
    extended["right"] = json!("E");
    let renamed = called("Planets");
    let versions = [("1", &reworded), ("2", &renamed), ("3", &extended)];
    for (question, (key, version)) in questions.iter().zip(versions) {
        let changed = change(instance, session, (question, 1), version, key).await;
        changed.json_with(StatusCode::CREATED);
    }

    let mut said: Vec<Value> = corrected(&published, "item")
        .await
        .iter()
        .map(|content| {
            let differences = content["differences"].as_array().expect("a list");
            let kinds: Vec<&Value> = differences.iter().map(|other| &other["kind"]).collect();
            json!([content["title"], content["changes"], kinds])
        })
        .collect();
    said.sort_by_key(|content| content[0].to_string());
    assert_eq!(
        said,
        [
            json!(["Extended", ["key", "text"], ["choice_missing"]]),
            json!(["Planets", [], []]),
            json!(["Reworded", ["key", "text"], []]),
        ]
    );
    let mut named = named_at_release(&published).await;
    named.sort_by_key(|content| content[0].to_string());
    assert_eq!(
        named,
        [
            json!(["Extended", false, false]),
            json!(["Reworded", false, false])
        ]
    );

    let path = format!("/v1/examinations/{}/rescoring", published.examination);
    let unseen = json!({ "item": questions[2], "version": 2, "reason": "E is right" });
    let refused = instance.post(&path, session, &unseen).await;
    assert_eq!(
        refused.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );

    // The test, once it has a pass mark and holds them, says the same of each.
    let versions = format!("/v1/tests/{}/versions", test["id"].as_str().expect("one"));
    let mut next = assembly;
    next["pass_score"] = json!(1);
    let stored = instance.post(&versions, session, &next).await;
    stored.json_with(StatusCode::CREATED);
    let [holding] = &corrected(&published, "test").await[..] else {
        panic!("the test holds them");
    };
    let mut held: Vec<Value> = holding["items"]
        .as_array()
        .expect("the items")
        .iter()
        .map(|item| json!([item["title"], item["version"], item["changes"]]))
        .collect();
    held.sort_by_key(|item| item[0].to_string());
    assert_eq!(
        held,
        [
            json!(["Extended", 2, ["key", "text"]]),
            json!(["Planets", 2, []]),
            json!(["Reworded", 2, ["key", "text"]]),
        ]
    );
}

/// The latest version of the one question of `published` that was corrected:
/// its number, the earlier version that it is again, who had one like it
/// replaced and why, and what of it is another.
async fn put_back(published: &Published) -> Value {
    let [question] = &corrected(published, "item").await[..] else {
        panic!("one question has a later version");
    };
    json!([
        question["version"],
        question["restored_version"],
        question["taken_back"]["asked_by"],
        question["taken_back"]["reason"],
        question["changes"]
    ])
}

/// The older package is of a test that weighs the question otherwise, so that
/// a rescoring with the test would take the question along.
///
/// platform/rescoring#Wrong key put back by an older package
/// platform/rescoring#Question put back that the test holds
/// platform/results-release#Older package imported before the release
#[tokio::test]
async fn a_key_that_an_older_package_puts_back_is_named_as_such_by_the_question_and_its_test() {
    let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
    let [wrong, right] = ["A", "B"].map(|key| scored_package(&[(1, key)]));
    let id = imported(&signed_in.0, &signed_in.1, &wrong).await;
    let test = json!({ "id": id, "version": 1 });
    let published = answered(signed_in, &test, "B").await;
    let (instance, session) = (&published.instance, published.session.as_str());
    imported(instance, session, &right).await;
    assert_eq!(
        put_back(&published).await,
        json!([2, null, null, null, ["key"]]),
        "a correction"
    );
    let question = corrected(&published, "item").await[0]["id"].clone();
    let version = json!({ "item": question, "version": 2, "reason": "B is right" });
    rescore(&published, session, &version).await;

    imported(instance, session, &weighed(wrong)).await;
    let replaced = json!([3, 1, "Rina Halim", "B is right", ["key"]]);
    assert_eq!(put_back(&published).await, replaced);
    let named = json!(["Question 0", true, true]);
    assert_eq!(named_at_release(&published).await, [named]);
    let [test] = &corrected(&published, "test").await[..] else {
        panic!("the test weighs the question otherwise");
    };
    assert_eq!(
        test["items"],
        json!([{
            "id": question, "title": "Question 0", "version": 3, "changes": ["key"],
            "restored_version": 1, "was_replaced": true,
        }])
    );

    // An examination of the version between never had the first.
    let between = json!({ "id": test["id"], "version": 2 });
    let another = examination_of(instance, session, (&between, 0), &open_window()).await;
    let published = publish(instance, session, &another).await;
    assert_eq!(
        questions_of(&published.json_with(StatusCode::OK)),
        [json!(["Question 0", true, false])]
    );
}

/// The files of `package`, whose test counts its question twice.
fn weighed(mut package: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    for (path, bytes) in &mut package {
        if path == "test.xml" {
            let test = String::from_utf8(bytes.clone()).expect("the test is UTF-8");
            let weight = r#"href="items/q0.xml"><qti-weight identifier="DOUBLE" value="2"/></qti-assessment-item-ref>"#;
            let weighed = test.replace(r#"href="items/q0.xml"/>"#, weight);
            assert_ne!(weighed, test);
            *bytes = weighed.into_bytes();
        }
    }
    package
}

/// platform/rescoring#Correction that was the mistake
#[tokio::test]
async fn a_correction_that_was_the_mistake_is_named_until_the_key_put_back_scores_again() {
    let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
    let stored = create(&signed_in.0, &signed_in.1, &called("Mars"), "Mars").await;
    let question = stored.json_with(StatusCode::CREATED)["id"].clone();
    let test = test_of(&signed_in.0, &signed_in.1, &question).await;
    let published = answered(signed_in, &test, "B").await;
    let (instance, session) = (&published.instance, published.session.as_str());
    assert_eq!(score(&published).await, json!(1.0));

    let mut mistaken = called("Mars");
    mistaken["right"] = json!("C");
    let changed = change(instance, session, (&question, 1), &mistaken, "C").await;
    changed.json_with(StatusCode::CREATED);
    let version = |version: u32| json!({ "item": question, "version": version, "reason": "Key" });
    rescore(&published, session, &version(2)).await;
    assert_eq!(score(&published).await, json!(0.0));
    assert_eq!(named_at_release(&published).await, [json!(null); 0]);

    let changed = change(instance, session, (&question, 2), &called("Mars"), "B").await;
    changed.json_with(StatusCode::CREATED);
    let replaced = json!([3, 1, "Rina Halim", "Key", ["key"]]);
    assert_eq!(put_back(&published).await, replaced);
    let named = json!(["Mars", true, true]);
    assert_eq!(named_at_release(&published).await, [named]);

    rescore(&published, session, &version(3)).await;
    assert_eq!(score(&published).await, json!(1.0));
    assert_eq!(named_at_release(&published).await, [json!(null); 0]);
}

/// platform/rescoring#Version that a colleague took back
#[tokio::test]
async fn a_version_taken_back_says_who_did_so_last_and_why_and_names_no_other_client() {
    let signed_in = signed_in(&[Role::Author, Role::Administrator]).await;
    let stored = create(&signed_in.0, &signed_in.1, &called("Mars"), "Mars").await;
    let question = stored.json_with(StatusCode::CREATED)["id"].clone();
    let test = test_of(&signed_in.0, &signed_in.1, &question).await;
    let published = answered(signed_in, &test, "B").await;
    let (instance, session) = (&published.instance, published.session.as_str());
    let mut other = called("Mars");
    other["right"] = json!("C");
    let changed = change(instance, session, (&question, 1), &other, "C").await;
    changed.json_with(StatusCode::CREATED);
    for (version, reason) in [(2, "C"), (1, "B"), (2, "C after all"), (1, "B stays")] {
        let asked = json!({ "item": question, "version": version, "reason": reason });
        rescore(&published, session, &asked).await;
    }
    let replaced = json!([2, null, "Rina Halim", "B stays", ["key"]]);
    assert_eq!(put_back(&published).await, replaced);

    sqlx::query("UPDATE rescorings SET number = NULL WHERE reason = 'B stays'")
        .execute(&instance.database.pool)
        .await
        .expect("the rescoring of no one here");
    let [listed] = &corrected(&published, "item").await[..] else {
        panic!("one question has a later version");
    };
    assert_eq!(listed["taken_back"], json!({}));
}

/// The score of the one attempt of `published`.
async fn score(published: &Published) -> Value {
    let path = format!("/v1/examinations/{}/results", published.examination);
    let listed = published.instance.read(&path, &published.session).await;
    listed["data"][0]["attempts"][0]["outcomes"][0]["value"]["base"]["float"].clone()
}
