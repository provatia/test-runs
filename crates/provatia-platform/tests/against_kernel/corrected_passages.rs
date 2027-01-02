//! A passage corrected, and a question set changed, while an examination that
//! presents them is open: what is listed of them, who reads the passage once
//! the examination is rescored with it, and that no result says it changed.

use provatia_kernel_testing::move_to_item;
use provatia_platform::access::Role;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::assembled_tests::assembled;
use crate::exchanged_questions::{imported, pictured_package};
use crate::finding_content::passage_package;
use crate::instance::Instance;
use crate::passages::rivers;
use crate::questions::{create, red_planet};
use crate::release_at_completion::{answer, at_completion, read_results, started};
use crate::rescoring::rescore;
use crate::support::{Published, end, examination_of, open_window, publish, signed_in};

/// The title of the passage.
const RIVERS: &str = "The rivers of Mars";

/// The answer to `body`, stored at `path` with `session`.
async fn store(instance: &Instance, session: &str, path: &str, body: &Value) -> Value {
    let stored = instance.post(path, session, body).await;
    stored.json_with(StatusCode::CREATED)
}

/// Stores the next version of `passage`, which says `text`, in the place of
/// version `version`.
async fn correct(
    instance: &Instance,
    session: &str,
    passage: &Value,
    (version, text): (u32, &str),
) {
    let mut corrected = rivers(text);
    corrected["version"] = json!(version);
    let path = format!("/v1/passages/{}/versions", identifier(passage));
    store(instance, session, &path, &corrected).await;
}

/// The identifier of `content`, as it was stored.
fn identifier(content: &Value) -> &str {
    content["id"].as_str().expect("an identifier")
}

/// The passage, and the question about it called `title`, as they are stored.
async fn about_rivers(instance: &Instance, session: &str, title: &str) -> [Value; 2] {
    let passage = rivers("Water ran there.");
    let passage = store(instance, session, "/v1/passages", &passage).await;
    let mut question = red_planet();
    question["title"] = json!(title);
    question["passage"] = passage["id"].clone();
    let question = create(instance, session, &question, title).await;
    [passage, question.json_with(StatusCode::CREATED)]
}

/// The assembly of the test `title` of one section.
fn test_of(title: &str, section: &Value) -> Value {
    json!({
        "title": title,
        "navigation_mode": "nonlinear",
        "parts": [{ "title": title, "sections": [section] }],
    })
}

/// What was corrected since `examination`: of each its kind, version, title,
/// scoring, how many items it holds, passages, and differences.
async fn corrected(instance: &Instance, session: &str, examination: &str) -> Vec<Value> {
    let path = format!("/v1/examinations/{examination}/corrected-content");
    let listed = instance.read(&path, session).await;
    let listed = listed["data"].as_array().expect("a page");
    listed
        .iter()
        .map(|content| {
            json!([
                content["kind"],
                content["version"],
                content["title"],
                content["scoring"],
                content["items"].as_array().map(Vec::len),
                content["passages"],
                content["differences"]
            ])
        })
        .collect()
}

/// Publishes `examination`, and reads what its answer names as corrected: of
/// each its kind and its title.
async fn named_at_publication(instance: &Instance, session: &str, examination: &str) -> Vec<Value> {
    let answered = publish(instance, session, examination).await;
    let answered = answered.json_with(StatusCode::OK);
    let named = answered["corrected_content"].as_array().expect("a list");
    named
        .iter()
        .map(|content| json!([content["kind"], content["title"]]))
        .collect()
}

/// Whether the candidate of `attempt`, who holds `token`, reads that water ran
/// there once, as the corrected passage says.
async fn reads_corrected(token: &str, attempt: &str) -> bool {
    let shown = move_to_item(token, attempt, "I1").await.to_string();
    assert!(shown.contains("Water ran there"), "{shown}");
    shown.contains("Water ran there once.")
}

/// One candidate has ended, and one is in the middle, as the passage is
/// corrected; a third starts after the rescoring.
///
/// platform/rescoring#Passage corrected while a practice examination is open
/// platform/item-bank#Passage of an open examination
#[tokio::test]
async fn whoever_starts_after_the_rescoring_reads_the_passage_and_no_result_is_corrected() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let [passage, question] = about_rivers(&instance, &session, "Red").await;
    let section = json!({ "title": "Mars", "items": [{ "item": question["id"] }] });
    let test = assembled(&instance, &session, &test_of("Mars", &section)).await;
    let window = at_completion("score");
    let examination = examination_of(&instance, &session, (&test, 3), &window).await;
    let answered = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answered).await;
    let (instance, session) = (&published.instance, published.session.as_str());
    let examination = published.examination.as_str();
    let (ended, token, attempt) = started(&published, 0).await;
    answer(&token, &attempt, "I1", "B").await;
    end(&token, &attempt).await;
    let before = read_results(&published, &ended).await["results"].clone();
    let (_, writing, written) = started(&published, 1).await;
    assert!(!reads_corrected(&writing, &written).await);
    let holding = format!("/v1/content/{}/examinations", identifier(&passage));
    let presented = async || {
        let listed = instance.read(&holding, session).await;
        let [held] = &listed["data"].as_array().expect("a page")[..] else {
            panic!("one examination holds the passage: {listed}");
        };
        assert_eq!(held["id"], examination);
        held["versions"].clone()
    };

    correct(instance, session, &passage, (1, "Water ran there once.")).await;
    let goes_with_test = json!([{ "kind": "passage" }]);
    let alone = json!(["stimulus", 2, RIVERS, null, null, null, goes_with_test]);
    assert_eq!(corrected(instance, session, examination).await, [alone]);
    let versions = format!("/v1/tests/{}/versions", identifier(&test));
    store(instance, session, &versions, &test["assembly"]).await;
    let pinned = json!(["test", 2, "Mars", null, 0, [RIVERS], []]);
    assert_eq!(corrected(instance, session, examination).await, [pinned]);
    assert_eq!(presented().await, json!([1]));

    let with_test = json!({ "test_version": 2, "reason": "It ran there only once" });
    rescore(&published, session, &with_test).await;

    let (_, token, attempt) = started(&published, 2).await;
    assert!(reads_corrected(&token, &attempt).await);
    assert!(!reads_corrected(&writing, &written).await);
    assert_eq!(presented().await, json!([2]));
    assert_eq!(
        corrected(instance, session, examination).await,
        [json!(null); 0]
    );
    let after = read_results(&published, &ended).await["results"].clone();
    assert_eq!(after, before);
    assert_eq!(after[0].get("corrected_at"), None, "{after}");
    let last = published.read().await["last_rescoring"].clone();
    assert_eq!(
        json!([last["scores_changed"], last["ranks_changed"]]),
        json!([0, 0]),
        "{last}"
    );

    // One that offers the test's first version is told of what the second holds.
    let another = examination_of(instance, session, (&test, 0), &open_window()).await;
    assert_eq!(
        named_at_publication(instance, session, &another).await,
        [json!(["stimulus", RIVERS])]
    );
}

/// platform/rescoring#Picture of the instructions while an examination is open
#[tokio::test]
async fn an_open_examination_says_that_its_test_shows_another_picture_since() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let (instance, session) = (&instance, session.as_str());
    let mut files = pictured_package();
    let test = json!({ "id": imported(instance, session, &files).await, "version": 1 });
    let open = examination_of(instance, session, (&test, 0), &open_window()).await;
    let named = named_at_publication(instance, session, &open).await;
    assert_eq!(named, [json!(null); 0]);

    let (_, picture) = files.last_mut().expect("the picture");
    picture.push(0);
    imported(instance, session, &files).await;
    let path = format!("/v1/examinations/{open}/corrected-content");
    let listed = instance.read(&path, session).await["data"].clone();
    let [content] = &listed.as_array().expect("a page")[..] else {
        panic!("the test alone is another: {listed}");
    };
    assert_eq!(
        json!([
            content["id"],
            content["version"],
            content["other_files"],
            content["scoring"],
            content["items"].as_array().map(Vec::len),
            content["passages"],
            content["differences"]
        ]),
        json!([test["id"], 2, true, null, 0, [], []]),
        "{content}"
    );
}

/// platform/rescoring#Question about another passage
#[tokio::test]
async fn a_question_about_another_passage_goes_with_its_test_which_names_it_while_anybody_may_start()
 {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let mut files = passage_package();
    let test = json!({ "id": imported(&instance, &session, &files).await, "version": 1 });
    let examination = examination_of(&instance, &session, (&test, 1), &open_window()).await;
    let answered = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answered).await;
    let (instance, session) = (&published.instance, published.session.as_str());
    let examination = published.examination.as_str();
    let (_, token, attempt) = started(&published, 0).await;
    end(&token, &attempt).await;

    let (_, passage) = files.last_mut().expect("the passage");
    let document = String::from_utf8(passage.clone()).expect("the passage is UTF-8");
    *passage = document
        .replace(r#"identifier="passage""#, r#"identifier="phobos""#)
        .into_bytes();
    imported(instance, session, &files).await;
    let listed = async || {
        let mut listed = corrected(instance, session, examination).await;
        listed.sort_by_key(|content| content[0].to_string());
        listed
            .iter()
            .map(|content| json!([content[0], content[1], content[4], content[5], content[6]]))
            .collect::<Vec<_>>()
    };
    let question = json!(["item", 2, null, null, [{ "kind": "passage" }]]);
    let with_test = |passages: &[&str]| json!(["test", 2, 1, passages, []]);
    assert_eq!(listed().await, [question.clone(), with_test(&["Mars"])]);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    assert_eq!(listed().await, [question, with_test(&[])]);
    let path = format!("/v1/examinations/{examination}/release");
    let told = instance.read(&path, session).await["corrected_content"].clone();
    let told = told.as_array().expect("a list").iter();
    let kinds: Vec<_> = told.map(|content| content["kind"].clone()).collect();
    assert_eq!(kinds, [json!("item")]);
}

/// platform/rescoring#Question taken out of a set while an examination is open
/// platform/examinations#Passage corrected before the publication
#[tokio::test]
async fn an_open_examination_names_a_changed_set_and_its_publication_a_corrected_passage() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let (instance, session) = (&instance, session.as_str());
    let [passage, red] = about_rivers(instance, session, "Red").await;
    let small = create(instance, session, &red_planet(), "small").await;
    let small = small.json_with(StatusCode::CREATED);
    let set_of = |questions: &[&Value]| {
        let items: Vec<Value> = questions
            .iter()
            .map(|question| json!({ "item": question["id"] }))
            .collect();
        json!({ "title": "Sizes", "shuffle": false, "items": items })
    };
    let set = set_of(&[&red, &small]);
    let set = store(instance, session, "/v1/question-sets", &set).await;
    let section = json!({ "question_set": set["id"] });
    let test = assembled(instance, session, &test_of("Planets", &section)).await;
    let [open, later] = [
        examination_of(instance, session, (&test, 0), &open_window()).await,
        examination_of(instance, session, (&test, 0), &open_window()).await,
    ];
    let named = named_at_publication(instance, session, &open).await;
    assert_eq!(named, [json!(null); 0]);

    let versions = format!("/v1/question-sets/{}/versions", identifier(&set));
    store(instance, session, &versions, &set_of(&[&small])).await;
    let other = json!([{ "kind": "questions" }]);
    let without = json!(["section", 2, "Sizes", null, null, null, other]);
    assert_eq!(corrected(instance, session, &open).await, [without]);
    correct(instance, session, &passage, (1, "Water ran there once.")).await;
    assert_eq!(
        named_at_publication(instance, session, &later).await,
        [json!(["stimulus", RIVERS]), json!(["section", "Sizes"])]
    );

    let closing = format!("/v1/examinations/{open}/close");
    let closed = instance.post(&closing, session, None).await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());
    assert_eq!(
        corrected(instance, session, &open).await,
        [json!(null); 0],
        "nobody starts a closed examination"
    );
}
