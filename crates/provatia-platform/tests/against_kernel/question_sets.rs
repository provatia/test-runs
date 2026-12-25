//! Question sets: stored and changed as sections of the item bank, held by
//! several tests, scored in each under its own identifier, and refused by
//! the place of what is missing.

use std::collections::HashSet;

use provatia_platform::access::Role;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assemble, assembled, imported_items};
use crate::instance::{Answer, Instance, SendChecked};
use crate::pass_marks::scored_package;
use crate::questions::recorded;
use crate::support::{PreviewAttempt, import_package, package_of, read, send, signed_in};

/// The answer to a request with `session` to store `body` at `path`, a
/// question set's, under the idempotency key `key`.
async fn write(instance: &Instance, session: &str, path: &str, body: &Value, key: &str) -> Answer {
    instance
        .with_session(Method::POST, path, session)
        .header("idempotency-key", key)
        .json(body)
        .send_checked()
        .await
}

/// The question set created of `body` with `session`, under a key of its own.
async fn created(instance: &Instance, session: &str, body: &Value) -> Value {
    let created = send(
        instance,
        session,
        (Method::POST, "/v1/question-sets"),
        Some(body),
        StatusCode::CREATED,
    );
    created.await
}

/// `count` items that are worth a point each for the answer `A`, imported
/// with `session`.
async fn points(instance: &Instance, session: &str, count: usize) -> Vec<String> {
    imported_items(instance, session, &scored_package(&vec![(1, "A"); count])).await
}

/// The set "Ratios" of `items`.
fn ratios(items: &[String]) -> Value {
    let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    json!({ "title": "Ratios", "shuffle": false, "items": items })
}

/// An assembly of a test of one nonlinear test part of `sections`.
fn test_of(sections: &Value) -> Value {
    json!({
        "title": "Numbers",
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Numbers", "sections": sections }],
    })
}

/// The path of `resource`, `id` of the collection `collection`.
fn path_of(collection: &str, resource: &Value) -> String {
    format!(
        "/v1/{collection}/{}",
        resource["id"].as_str().expect("an identifier")
    )
}

/// The value and the maximum of each outcome of `test` that ends an attempt
/// whose candidate answers each item with `A`, by its identifier.
async fn scores(
    (instance, session): (&Instance, &str),
    credential: &provatia_kernel_testing::IssuedCredential,
    test: &Value,
) -> Vec<(String, Value, Value)> {
    let preview = PreviewAttempt::start(instance, session, test, 1).await;
    let keys = preview.item().await["moves"]["items"].clone();
    for key in keys.as_array().expect("the items") {
        preview.answer(key.as_str().expect("a key"), "A").await;
    }
    let ended = preview.ended(credential).await;
    let path = format!("{}/versions/1/description", path_of("content", test));
    let described = read(instance, session, &path).await;
    let outcomes = described["outcomes"].as_array().expect("the outcomes");
    let outcomes = outcomes.iter().map(|outcome| {
        let identifier = outcome["identifier"].as_str().expect("an identifier");
        (
            identifier.to_owned(),
            ended[identifier]["base"]["float"].clone(),
            outcome["maximum"].clone(),
        )
    });
    outcomes.collect()
}

/// platform/item-bank#Set filled over several days
#[tokio::test]
async fn a_set_is_read_and_listed_with_the_points_of_its_items() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let package = scored_package(&[(5, "A"); 30]);
    let items = imported_items(&instance, &session, &package).await;
    let listed = async || {
        let listed = read(&instance, &session, "/v1/content?kind=section").await;
        ["version", "points"].map(|member| listed["data"][0][member].clone())
    };

    let set = created(&instance, &session, &ratios(&items[..12])).await;
    assert_eq!(set["points"], 60.0);
    assert_eq!(listed().await, [json!(1), json!(60.0)]);

    let path = path_of("question-sets", &set);
    let versions = format!("{path}/versions");
    let filled = write(&instance, &session, &versions, &ratios(&items), "filled").await;
    assert_eq!(filled.status(), StatusCode::CREATED, "{}", filled.text());
    assert_eq!(listed().await, [json!(2), json!(150.0)]);
    let first = read(&instance, &session, &format!("{path}?version=1")).await;
    assert_eq!(first, set);
}

/// A question set in the place of a section has a least score as a section
/// does.
#[tokio::test]
async fn a_set_in_a_test_has_a_least_score_of_its_own() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = points(&instance, &session, 3).await;
    let set = created(&instance, &session, &ratios(&items[..2])).await;
    let stated = |least: u32| {
        let mut assembly = test_of(&json!([
            { "question_set": set["id"], "pass_score": least },
            { "title": "Alone", "items": [{ "item": items[2] }] },
        ]));
        assembly["pass_label"] = json!("Passed");
        assembly
    };

    let refused = assemble(&instance, &session, &stated(3)).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/parts/0/sections/0/pass_score"
    );

    let test = assembled(&instance, &session, &stated(2)).await;
    for (choices, passes) in [(["A", "A", "B"], true), (["A", "B", "A"], false)] {
        let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
        let keys = preview.item().await["moves"]["items"].clone();
        let keys = keys.as_array().expect("the items").iter();
        for (key, choice) in keys.zip(choices) {
            preview.answer(key.as_str().expect("a key"), choice).await;
        }
        let ended = preview.ended(&credential).await;
        assert_eq!(ended["SCORE"]["base"]["float"], 2.0);
        assert_eq!(ended["PASS"]["base"]["boolean"], passes);
    }
}

/// platform/item-bank#Set of twenty
/// platform/test-assembly#Set in two tests
#[tokio::test]
async fn a_set_of_twenty_is_held_by_two_tests_and_scored_in_each() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = points(&instance, &session, 21).await;
    let (alone, items) = items.split_first().expect("the items");
    let mut set = ratios(items);
    set["instructions"] = json!("<p>Work without a calculator.</p>");
    set["shuffle"] = json!(true);
    set["select"] = json!(5);

    let stored = created(&instance, &session, &set).await;

    assert_eq!(stored["version"], 1);
    assert_eq!(stored["question_set"], set);
    let path = path_of("question-sets", &stored);
    assert_eq!(read(&instance, &session, &path).await, stored);
    let listed = read(&instance, &session, "/v1/content?kind=section").await;
    assert_eq!(listed["data"][0]["id"], stored["id"]);
    assert_eq!(listed["data"][0]["title"], "Ratios");
    assert_eq!(listed["data"][0]["version"], 1);
    let named = read(&instance, &session, &format!("{path}/items")).await;
    let named = named["items"].as_array().expect("the items").iter();
    let named: Vec<&str> = named.filter_map(|item| item["id"].as_str()).collect();
    assert_eq!(named, items);

    let first = test_of(&json!([
        { "title": "Alone", "items": [{ "item": alone }] },
        { "question_set": stored["id"], "qti_identifier": "RATIOS" },
    ]));
    let second = test_of(&json!([{ "question_set": stored["id"], "version": 1 }]));
    let mut tests = Vec::new();
    for (assembly, expected) in [
        (
            &first,
            vec![("SCORE", 6.0), ("P1", 6.0), ("S1", 1.0), ("RATIOS", 5.0)],
        ),
        (&second, vec![("SCORE", 5.0), ("P1", 5.0), ("S1", 5.0)]),
    ] {
        let test = assembled(&instance, &session, assembly).await;
        let held = scores((&instance, &session), &credential, &test).await;
        let held: Vec<(&str, f64)> = held
            .iter()
            .map(|(outcome, value, _)| (outcome.as_str(), value.as_f64().expect("a score")))
            .collect();
        assert_eq!(held, expected);
        let titles = PreviewAttempt::start(&instance, &session, &test, 1)
            .await
            .titles()
            .await;
        assert_eq!(titles.iter().collect::<HashSet<_>>().len(), titles.len());

        let holds = format!("{}/assembly/items", path_of("tests", &test));
        let holds = read(&instance, &session, &holds).await;
        assert_eq!(holds["question_sets"][0]["title"], "Ratios");
        tests.push(test["id"].clone());
    }

    let exported = instance
        .with_session(Method::POST, "/v1/exports", &session)
        .json(&json!({ "test": tests[0], "test_version": 1 }))
        .send_checked()
        .await;
    let (elsewhere, stranger, _) = signed_in(&[Role::Author]).await;
    let imported = elsewhere
        .with_session(Method::POST, "/v1/packages", &stranger)
        .header(CONTENT_TYPE, "application/zip")
        .body(exported.body().to_vec())
        .send_checked()
        .await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let sections = read(&elsewhere, &stranger, "/v1/content?kind=section").await;
    assert_eq!(sections["data"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        sections["data"][0]["qti_identifier"],
        stored["qti_identifier"]
    );
    let document = format!("{}/versions/1", path_of("content", &sections["data"][0]));
    let document = elsewhere
        .with_session(Method::GET, &document, &stranger)
        .send_checked()
        .await;
    assert!(document.text().contains("Work without a calculator."));
}

/// The scores by topic of a test that holds a set: its items are summed with
/// those of their topic outside it.
#[tokio::test]
async fn the_items_of_a_set_are_summed_by_the_topics_they_have() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = points(&instance, &session, 5).await;
    for (item, topic) in items.iter().zip(["Ratios", "Ratios", "Percentages"]) {
        let path = format!("/v1/content/{item}");
        let given = instance
            .patch(&path, &session, &json!({ "topic": topic }))
            .await;
        assert_eq!(given.status(), StatusCode::OK, "{}", given.text());
    }
    // Of the set, one of each topic and one without.
    let set = [&items[1], &items[2], &items[3]].map(Clone::clone);
    let set = created(&instance, &session, &ratios(&set)).await;
    let mut assembly = test_of(&json!([
        { "question_set": set["id"] },
        { "title": "Alone", "items": [{ "item": items[0] }, { "item": items[4] }] },
    ]));
    assembly["scores_shown"] =
        json!({ "total_label": "Total", "each": "topic", "without_topic_label": "Others" });

    let test = assembled(&instance, &session, &assembly).await;
    let held = scores((&instance, &session), &credential, &test).await;

    let expected = [
        ("SCORE", 5.0),
        ("P1", 5.0),
        ("S1", 3.0),
        ("S2", 2.0),
        ("T1", 2.0),
        ("T2", 1.0),
        ("T3", 2.0),
    ];
    let expected =
        expected.map(|(outcome, points)| (outcome.to_owned(), json!(points), json!(points)));
    assert_eq!(held, expected);
}

/// platform/item-bank#Set corrected
#[tokio::test]
async fn a_set_corrected_reaches_the_tests_assembled_afterwards_alone() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = points(&instance, &session, 3).await;
    let first = write(
        &instance,
        &session,
        "/v1/question-sets",
        &ratios(&items[..2]),
        "set",
    )
    .await;
    let again = write(
        &instance,
        &session,
        "/v1/question-sets",
        &ratios(&items[..2]),
        "set",
    )
    .await;
    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    let stored: Value = first.json();
    assert_eq!(again.json::<Value>(), stored);
    let assembly = test_of(&json!([{ "question_set": stored["id"] }]));
    let before = assembled(&instance, &session, &assembly).await;

    let path = path_of("question-sets", &stored);
    let versions = format!("{path}/versions");
    for _ in 0..2 {
        let changed = write(
            &instance,
            &session,
            &versions,
            &ratios(&items[1..]),
            "corrected",
        )
        .await;
        assert_eq!(changed.status(), StatusCode::CREATED, "{}", changed.text());
        let changed: Value = changed.json();
        assert_eq!(changed["version"], 2);
        assert_eq!(changed["qti_identifier"], stored["qti_identifier"]);
        assert_eq!(read(&instance, &session, &path).await, changed);
    }
    let of_first = read(&instance, &session, &format!("{path}?version=1")).await;
    assert_eq!(of_first, stored);
    for (query, held) in [("?version=1", &items[..2]), ("", &items[1..])] {
        let named = read(&instance, &session, &format!("{path}/items{query}")).await;
        let named = named["items"].as_array().expect("the items").iter();
        let named: Vec<&str> = named.filter_map(|item| item["id"].as_str()).collect();
        assert_eq!(named, held);
    }
    for of_it in ["", "/items"] {
        let missing = instance
            .with_session(Method::GET, &format!("{path}{of_it}?version=3"), &session)
            .send_checked()
            .await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    let after = assembled(&instance, &session, &assembly).await;
    for (test, titles) in [
        (&before, ["Question 0", "Question 1"]),
        (&after, ["Question 1", "Question 2"]),
    ] {
        let attempt = PreviewAttempt::start(&instance, &session, test, 1).await;
        assert_eq!(attempt.titles().await, titles);
    }

    let id = stored["id"].as_str().expect("an identifier");
    let records = recorded(&instance, &session).await;
    for version in [1, 2] {
        let record = (
            "content.write".to_owned(),
            format!("{id}/versions/{version}"),
        );
        assert_eq!(records.iter().filter(|held| **held == record).count(), 1);
    }
}

/// platform/item-bank#Change of a set cut off
#[tokio::test]
async fn a_change_of_a_set_that_was_cut_off_is_repeated_or_made_again() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = points(&instance, &session, 3).await;
    let stored = created(&instance, &session, &ratios(&items[..2])).await;
    let path = path_of("question-sets", &stored);
    let versions = format!("{path}/versions");
    let assembly = test_of(&json!([{ "question_set": stored["id"] }]));
    let change = async |held: &[String], key| {
        write(&instance, &session, &versions, &ratios(held), key).await
    };
    let cut_off = async |held: &[String], key| {
        let database = &instance.database;
        database.fail_commits_writing("question_sets").await;
        let failed = change(held, key).await;
        database.allow_commits_writing("question_sets").await;
        assert_eq!(
            failed.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "{}",
            failed.text()
        );
        assert_eq!(
            read(&instance, &session, &path).await["version"],
            stored["version"]
        );
        let refused = assemble(&instance, &session, &assembly).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            refused.json::<Value>()["errors"][0]["field"],
            "/parts/0/sections/0/question_set"
        );
    };

    cut_off(&items[1..], "cut-off").await;
    let listed = read(&instance, &session, &path_of("content", &stored)).await;
    assert_eq!(listed["version"], 2);
    let other = change(&items[..1], "another").await;
    assert_eq!(other.status(), StatusCode::CREATED, "{}", other.text());
    assert_eq!(other.json::<Value>()["version"], 3);
    assembled(&instance, &session, &assembly).await;

    let repeated = change(&items[1..], "cut-off").await;
    assert_eq!(
        repeated.status(),
        StatusCode::CREATED,
        "{}",
        repeated.text()
    );
    assert_eq!(repeated.json::<Value>()["version"], 2);
    let latest = read(&instance, &session, &path).await;
    assert_eq!(latest["version"], 3);
    assert_eq!(latest["question_set"], ratios(&items[..1]));
}

/// The kernel holds a section of which the platform knows nothing, as it does
/// of one that a package brought.
#[tokio::test]
async fn a_set_cut_off_as_it_was_created_is_completed_by_a_repeat_or_deleted() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = points(&instance, &session, 1).await;
    let create = async |key| {
        write(
            &instance,
            &session,
            "/v1/question-sets",
            &ratios(&items),
            key,
        )
        .await
    };
    let database = &instance.database;
    database.fail_commits_writing("question_sets").await;
    for key in ["repeated", "deleted"] {
        assert_eq!(
            create(key).await.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
    database.allow_commits_writing("question_sets").await;

    let repeated = create("repeated").await;
    assert_eq!(
        repeated.status(),
        StatusCode::CREATED,
        "{}",
        repeated.text()
    );
    let stored: Value = repeated.json();
    assert_eq!(
        read(&instance, &session, &path_of("question-sets", &stored)).await,
        stored
    );

    let sections = "/v1/content?kind=section";
    let listed = read(&instance, &session, sections).await;
    let listed = listed["data"].as_array().expect("the sections");
    assert_eq!(listed.len(), 2);
    let other = listed.iter().find(|section| section["id"] != stored["id"]);
    let other = other.expect("the section cut off");
    let deleted = instance
        .with_session(Method::DELETE, &path_of("content", other), &session)
        .send_checked()
        .await;
    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    let left = read(&instance, &session, sections).await;
    assert_eq!(left["data"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn a_set_deleted_leaves_nothing_and_a_repeat_of_its_creation_finds_none() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = points(&instance, &session, 1).await;
    let stored: Value = write(
        &instance,
        &session,
        "/v1/question-sets",
        &ratios(&items),
        "set",
    )
    .await
    .json();
    let path = path_of("content", &stored);

    let deleted = instance
        .with_session(Method::DELETE, &path, &session)
        .send_checked()
        .await;

    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM question_sets")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the question sets");
    assert_eq!(kept, 0);
    let repeated = write(
        &instance,
        &session,
        "/v1/question-sets",
        &ratios(&items),
        "set",
    )
    .await;
    assert_eq!(
        repeated.status(),
        StatusCode::NOT_FOUND,
        "{}",
        repeated.text()
    );
}

/// A package whose test refers to a section kept as a document of its own.
fn package_with_a_section() -> Vec<(String, Vec<u8>)> {
    let mut files = package_of("imported", &[]);
    let section = r#"<qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="imported-section" title="Imported" visible="true"/>"#;
    for (path, bytes) in &mut files {
        let text = String::from_utf8(bytes.clone()).expect("a document is UTF-8");
        let changed = if path == "test.xml" {
            let start = text.find("<qti-assessment-section").expect("a section");
            let end = "</qti-assessment-section>";
            let end = text.find(end).expect("its end") + end.len();
            format!(
                r#"{}<qti-assessment-section-ref identifier="S" href="section.xml"/>{}"#,
                &text[..start],
                &text[end..]
            )
        } else {
            text.replace(
                "</resources>",
                r#"<resource identifier="section" type="imsqti_section_xmlv3p0" href="section.xml"><file href="section.xml"/></resource></resources>"#,
            )
        };
        *bytes = changed.into_bytes();
    }
    files.push(("section.xml".to_owned(), section.as_bytes().to_vec()));
    files
}

/// platform/test-assembly#Section that is no question set
#[tokio::test]
async fn an_item_or_a_set_the_item_bank_lacks_is_named_by_its_place() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = points(&instance, &session, 1).await;
    let imported = import_package(&instance, &session, &package_with_a_section()).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let listed = read(&instance, &session, "/v1/content?kind=section").await;
    let section = &listed["data"][0];
    let set = created(&instance, &session, &ratios(&items)).await;
    let mut lacking = ratios(&items);
    lacking["items"] = json!([{ "item": items[0] }, { "item": items[0], "version": 2 }]);
    let stated = json!({ "title": "Alone", "items": [{ "item": items[0] }] });
    let many = vec![json!({ "item": items[0] }); 1000];

    let refused = async |answer: Answer, field: &str| {
        assert_eq!(
            answer.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            answer.text()
        );
        let problem: Value = answer.json();
        assert_eq!(
            problem["errors"].as_array().map(Vec::len),
            Some(1),
            "{problem}"
        );
        assert_eq!(problem["errors"][0]["field"], field, "{problem}");
    };
    let answer = write(
        &instance,
        &session,
        "/v1/question-sets",
        &lacking,
        "lacking",
    )
    .await;
    refused(answer, "/items/1").await;
    for (sections, field) in [
        (
            json!([stated, { "question_set": set["id"], "version": 2 }]),
            "/parts/0/sections/1",
        ),
        (
            json!([stated, { "question_set": section["id"] }]),
            "/parts/0/sections/1/question_set",
        ),
        (
            json!([{ "title": "Many", "items": many }, { "question_set": set["id"] }]),
            "/parts",
        ),
    ] {
        refused(
            assemble(&instance, &session, &test_of(&sections)).await,
            field,
        )
        .await;
    }

    let path = path_of("question-sets", section);
    let changes = (
        Method::POST,
        format!("{path}/versions"),
        Some(ratios(&items)),
    );
    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (Method::GET, format!("{path}/items"), None),
        changes,
    ] {
        let mut request = instance.with_session(method, &path, &session);
        if let Some(body) = &body {
            request = request.json(body);
        }
        let answer = request.send_checked().await;
        assert_eq!(answer.status(), StatusCode::CONFLICT, "{}", answer.text());
        assert_eq!(answer.json::<Value>()["code"], "not_a_question_set");
    }
}
