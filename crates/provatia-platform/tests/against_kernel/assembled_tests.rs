//! Tests assembled from items of the item bank: their test parts and
//! sections in order, their time limits, their scores, the item versions
//! they refer to, and their QTI identifiers.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use provatia_kernel_testing::move_to_item;
use provatia_platform::access::Role;
use provatia_platform::id::{OrganizationId, TestId};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{
    PreviewAttempt, import_package, kernel, numbered_package, read, send, signed_in, title,
};

/// Imports a package of the test `test` and the items `q<number>` of
/// `items`, returning the identifiers of the items in order.
async fn import_items(
    instance: &Instance,
    session: &str,
    test: &str,
    items: std::ops::RangeInclusive<u32>,
) -> Vec<String> {
    imported_items(instance, session, &numbered_package(test, items)).await
}

/// Imports the package of `files`, returning the identifiers of its items
/// in order of path.
pub(crate) async fn imported_items(
    instance: &Instance,
    session: &str,
    files: &[(String, Vec<u8>)],
) -> Vec<String> {
    let imported = import_package(instance, session, files).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    imported.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .iter()
        .filter(|content| content["kind"] == "item")
        .map(|content| content["id"].as_str().expect("an identifier").to_owned())
        .collect()
}

/// The planets package, each of whose three items declares the maximum 1 of
/// its `SCORE`.
fn planets_of_three_points() -> Vec<(String, Vec<u8>)> {
    let declared = r#"identifier="SCORE" cardinality="single" base-type="float"/>"#;
    let with_maximum =
        r#"identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>"#;
    provatia_service_testing::content::files()
        .into_iter()
        .map(|(path, bytes)| {
            if path.starts_with("items/") {
                let item = String::from_utf8(bytes).expect("an item is UTF-8");
                assert!(item.contains(declared), "{path} declares its score");
                (path, item.replace(declared, with_maximum).into_bytes())
            } else {
                (path, bytes)
            }
        })
        .collect()
}

/// The identifier and the declared maximum of each outcome of version
/// `version` of `test`, in the order declared.
async fn declared_maxima(
    instance: &Instance,
    session: &str,
    test: &Value,
    version: u32,
) -> Vec<(String, Option<f64>)> {
    let id = test["id"].as_str().expect("an identifier");
    let path = format!("/v1/content/{id}/versions/{version}/description");
    read(instance, session, &path).await["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .map(|outcome| {
            let identifier = outcome["identifier"].as_str().expect("an identifier");
            (identifier.to_owned(), outcome["maximum"].as_f64())
        })
        .collect()
}

/// The maximum that version 1 of `test` declares for its `SCORE`.
async fn declared_maximum(instance: &Instance, session: &str, test: &Value) -> Option<f64> {
    let maxima = declared_maxima(instance, session, test, 1).await;
    let (identifier, maximum) = maxima.first().expect("the test declares its score first");
    assert_eq!(identifier, "SCORE");
    *maximum
}

/// A test part titled `title` of a section for each of `sections`, each its
/// items as the API names them.
fn part(title: &str, sections: &[Value]) -> Value {
    let sections: Vec<Value> = sections
        .iter()
        .map(|items| json!({ "title": "Equations", "shuffle": false, "items": items }))
        .collect();
    json!({ "title": title, "sections": sections })
}

/// An assembly of "Algebra 1", nonlinear, of one test part of a section for
/// each of `sections`, each its items as the API names them.
fn algebra(sections: &[Value]) -> Value {
    json!({
        "title": "Algebra 1",
        "navigation_mode": "nonlinear",
        "parts": [part("Algebra", sections)],
    })
}

/// `assembly` with the QTI identifiers the assessment platform generates
/// for its test parts and sections where it states none, as no other
/// test part or section of it has them, its score's scale, its points, and
/// its explanations, read after the test.
fn identified(assembly: &Value) -> Value {
    let mut identified = assembly.clone();
    identified["score_scale"] = json!("points");
    identified["explanations_shown"] = json!("after_test");
    let (mut parts, mut sections) = (0, 0);
    for part in identified["parts"].as_array_mut().expect("the parts") {
        parts += 1;
        part["qti_identifier"] = json!(format!("P{parts}"));
        for section in part["sections"].as_array_mut().expect("the sections") {
            sections += 1;
            section["qti_identifier"] = json!(format!("S{sections}"));
        }
    }
    identified
}

/// The answer to a request with `session` to assemble `assembly`.
pub(crate) async fn assemble(instance: &Instance, session: &str, assembly: &Value) -> Answer {
    instance
        .with_session(Method::POST, "/v1/tests", session)
        .json(assembly)
        .send_checked()
        .await
}

/// The test assembled from `assembly` with `session`, which must succeed,
/// as its assembly reads it: with its QTI identifier and its version.
pub(crate) async fn assembled(instance: &Instance, session: &str, assembly: &Value) -> Value {
    let answer = assemble(instance, session, assembly).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let test: Value = answer.json();
    let id = test["id"].as_str().expect("an identifier");
    read(instance, session, &format!("/v1/tests/{id}/assembly")).await
}

/// platform/test-assembly#Sixty questions in two versions each
#[tokio::test]
async fn a_test_of_sixty_pairs_presents_one_question_of_each_pair() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "pairs", 100..=219).await;
    let sections: Vec<Value> = items
        .chunks(2)
        .map(|pair| {
            json!({
                "title": "One of two",
                "items": [{ "item": pair[0] }, { "item": pair[1] }],
                "select": 1,
            })
        })
        .collect();
    let assembly = json!({
        "title": "Tryout",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "Tryout",
            "sections": sections,
        }],
    });

    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let titles = preview.titles().await;

    assert_eq!(titles.len(), 60, "{titles:?}");
    for (title, first) in titles.iter().zip((100..).step_by(2)) {
        let pair = [first, first + 1].map(|number| format!("Question {number}"));
        assert!(pair.contains(title), "{title} of {pair:?}");
    }
}

/// platform/test-assembly#Two sections
#[tokio::test]
async fn a_test_of_two_sections_presents_the_items_of_two_imports_in_order() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let first = import_items(&instance, &session, "first", 1..=2).await;
    let second = import_items(&instance, &session, "second", 3..=3).await;
    let assembly = algebra(&[
        json!([{ "item": first[0] }, { "item": second[0] }]),
        json!([{ "item": first[1] }]),
    ]);
    let test = assembled(&instance, &session, &assembly).await;
    assert_eq!(
        (&test["version"], &test["assembly"]),
        (&json!(1), &identified(&assembly))
    );

    let listed = read(&instance, &session, "/v1/content?kind=test&title=algebra").await;
    let [listed] = listed["data"].as_array().expect("a page").as_slice() else {
        panic!("one test is listed: {listed}")
    };
    for name in ["id", "qti_identifier", "version"] {
        assert_eq!(listed[name], test[name], "{name}");
    }
    assert_eq!(listed["title"], "Algebra 1");
    assert_eq!(
        PreviewAttempt::start(&instance, &session, &test, 1)
            .await
            .titles()
            .await,
        ["Question 1", "Question 3", "Question 2"]
    );

    let id = test["id"].as_str().expect("an identifier");
    let records: Vec<String> =
        sqlx::query_scalar("SELECT resource FROM audit_records WHERE action = 'content.assemble'")
            .fetch_all(&instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(records, [format!("{id}/versions/1")]);
    let states: Vec<Value> = sqlx::query_scalar(
        "SELECT state FROM events WHERE type = 'content.versioned' AND resource = $1",
    )
    .bind(id)
    .fetch_all(&instance.database.pool)
    .await
    .expect("the events");
    assert_eq!(
        states,
        [json!({ "kind": "test", "qti_identifier": test["qti_identifier"], "version": 1 })]
    );
}

/// The files of the reference simulation of `programme`,
/// `programmes/<programme>/package`, by their paths within it.
pub(crate) fn reference_package(programme: &str) -> Vec<(String, Vec<u8>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../programmes")
        .join(programme)
        .join("package");
    let mut files = Vec::new();
    let mut directories = vec![root.clone()];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(&directory).expect("the package is read") {
            let path = entry.expect("an entry of the package").path();
            if path.is_dir() {
                directories.push(path);
            } else {
                let name = path.strip_prefix(&root).expect("a file of the package");
                let name = name.to_str().expect("a path of the package is UTF-8");
                files.push((name.to_owned(), fs::read(&path).expect("a file is read")));
            }
        }
    }
    files
}

/// The test parts and sections that the description of version 1 of `test`
/// gives, with their identifiers, titles, modes, time limits, and item
/// references.
pub(crate) async fn structure_of(instance: &Instance, session: &str, test: &str) -> Value {
    let path = format!("/v1/content/{test}/versions/1/description");
    read(instance, session, &path).await["structure"].clone()
}

/// Imports the reference simulation of `programme`, and returns its content
/// and, of that, its test.
pub(crate) async fn imported_reference(
    instance: &Instance,
    session: &str,
    programme: &str,
) -> (Vec<Value>, Value) {
    let imported = import_package(instance, session, &reference_package(programme)).await;
    assert_eq!(
        imported.status(),
        StatusCode::CREATED,
        "{}",
        imported.text()
    );
    let content: Vec<Value> = imported.json::<Value>()["content"]
        .as_array()
        .expect("the content imported")
        .clone();
    let test = content
        .iter()
        .find(|content| content["kind"] == "test")
        .expect("the package holds its test")
        .clone();
    (content, test)
}

/// The choice of each item that the run `run` of the reference simulation of
/// `programme` answers, by the item's key there.
fn choices_of_run(programme: &str, run: &str) -> HashMap<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../programmes")
        .join(programme)
        .join("runs")
        .join(run);
    let run: Value =
        serde_json::from_slice(&fs::read(path).expect("the run is read")).expect("the run is JSON");
    let mut current = "TWK-01".to_owned();
    let mut choices = HashMap::new();
    for step in run["steps"].as_array().expect("the steps") {
        let input = &step["input"];
        if let Some(choice) = input["responses"]["RESPONSE"]["base"]["identifier"].as_str() {
            choices.insert(current.clone(), choice.to_owned());
        }
        if let Some(item) = input["target"]["item"].as_str() {
            item.clone_into(&mut current);
        }
    }
    choices
}

/// The assembly of SKD CPNS as its reference simulation is: 100 minutes for
/// three sections that candidates move through together, each with its
/// threshold, of the items of `content`, an import's of that simulation, which
/// names them `<section>-01` and on; with the key of each item in the test, by
/// its name there.
fn skd_cpns(content: &[Value]) -> (Value, HashMap<String, String>) {
    let mut keys = HashMap::new();
    let sections: Vec<Value> = [("TWK", 30, 65), ("TIU", 35, 80), ("TKP", 45, 166)]
        .into_iter()
        .map(|(section, count, least)| {
            let items: Vec<Value> = (1..=count)
                .map(|number| {
                    let name = format!("{section}-{number:02}");
                    let held = content
                        .iter()
                        .find(|held| held["kind"] == "item" && held["qti_identifier"] == name)
                        .expect("the package holds the item");
                    keys.insert(name, format!("I{}", keys.len() + 1));
                    json!({ "item": held["id"] })
                })
                .collect();
            json!({
                "title": section,
                "qti_identifier": section,
                "pass_score": least,
                "items": items,
            })
        })
        .collect();
    let assembly = json!({
        "title": "SKD CPNS",
        "navigation_mode": "nonlinear",
        "time_limit_seconds": 6000,
        "pass_label": "Memenuhi nilai ambang batas",
        "parts": [{ "title": "SKD", "sections": sections }],
    });
    (assembly, keys)
}

/// The scores and the verdict of SKD CPNS, assembled from the items of its
/// reference simulation with the threshold of each section, are those of the
/// package for the answers that just reach every threshold, and for those
/// that miss one by a point.
///
/// platform/test-assembly#Least score of each section
#[tokio::test]
async fn an_assembled_skd_cpns_passes_whom_its_reference_simulation_passes() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let (content, reference) = imported_reference(&instance, &session, "skd-cpns").await;
    let (stated, keys) = skd_cpns(&content);
    let test = assembled(&instance, &session, &stated).await;
    let held = &test["assembly"]["parts"][0]["sections"];
    let least = [0, 1, 2].map(|section| held[section]["pass_score"].as_f64());
    assert_eq!(least, [Some(65.0), Some(80.0), Some(166.0)]);

    for (run, scores, passes) in [
        ("threshold-met.json", [65.0, 80.0, 166.0, 311.0], true),
        ("threshold-missed.json", [65.0, 80.0, 165.0, 310.0], false),
    ] {
        let choices = choices_of_run("skd-cpns", run);
        for (test, is_assembled) in [(&reference, false), (&test, true)] {
            let preview = PreviewAttempt::start(&instance, &session, test, 1).await;
            for (item, choice) in &choices {
                let key = if is_assembled { &keys[item] } else { item };
                preview.answer(key, choice).await;
            }
            let ended = preview.ended(&credential).await;
            let reached = ["TWK", "TIU", "TKP", "SCORE"]
                .map(|outcome| ended[outcome]["base"]["float"].as_f64());
            assert_eq!(
                reached,
                scores.map(Some),
                "{run}, assembled: {is_assembled}"
            );
            assert_eq!(
                ended["PASS"]["base"]["boolean"], passes,
                "{run}, assembled: {is_assembled}"
            );
        }
    }
}

/// platform/test-assembly#Item updated after assembly
#[tokio::test]
async fn a_test_presents_the_version_named_or_the_latest_when_it_was_assembled() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    import_items(&instance, &session, "first", 1..=1).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": items[0] }, { "item": items[0], "version": 1 }])]);
    let test = assembled(&instance, &session, &assembly).await;
    import_items(&instance, &session, "first", 1..=1).await;

    let test = provatia_kernel_client::TestId::from(
        test["id"].as_str().expect("an identifier").to_owned(),
    );
    let test = kernel(&credential).get_test(&test).await.expect("the test");
    let versions: Vec<u32> = test.items.iter().map(|pinned| pinned.version).collect();
    assert_eq!(versions, [2, 1]);
}

/// platform/test-assembly#Ninety minutes
#[tokio::test]
async fn a_test_of_90_minutes_reports_its_time_alone() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=2).await;
    let mut assembly = algebra(&[json!([{ "item": items[0] }, { "item": items[1] }])]);
    assembly["time_limit_seconds"] = json!(5400);
    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let [(unit, seconds)] = preview
        .remaining()
        .await
        .try_into()
        .expect("one timed unit");
    assert_eq!(
        unit,
        test["qti_identifier"].as_str().expect("an identifier")
    );
    assert!((5340.0..=5400.0).contains(&seconds), "{seconds}");
}

/// platform/test-assembly#Section in a test part of its own
/// platform/test-assembly#Two test parts
/// platform/test-assembly#Test parts named
/// platform/test-assembly#Score of each test part
#[tokio::test]
async fn a_test_part_is_left_for_good_and_has_its_score() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &planets_of_three_points()).await;
    let named = |item: usize| json!({ "item": items[item] });
    let mut penalaran = part(
        "Penalaran",
        &[json!([named(0), named(1)]), json!([named(2)])],
    );
    penalaran["qti_identifier"] = json!("PU");
    let mut literasi = part("Literasi", &[json!([named(0), named(1)])]);
    literasi["qti_identifier"] = json!("PK");
    let assembly = json!({
        "title": "Tryout 1",
        "navigation_mode": "nonlinear",
        "parts": [penalaran, literasi],
    });
    let test = assembled(&instance, &session, &assembly).await;
    assert_eq!(
        declared_maxima(&instance, &session, &test, 1).await,
        [
            ("SCORE".to_owned(), Some(5.0)),
            ("PU".to_owned(), Some(3.0)),
            ("S1".to_owned(), Some(2.0)),
            ("S2".to_owned(), Some(1.0)),
            ("PK".to_owned(), Some(2.0)),
            ("S3".to_owned(), Some(2.0)),
        ]
    );
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let mut first_part = Vec::new();
    for (key, choice, onward) in [
        ("I1", "ChoiceB", "next"),
        ("I2", "ChoiceC", "next"),
        ("I3", "ChoiceB", "end_test_part"),
    ] {
        let item = preview.item().await;
        assert_eq!(item["item"], key);
        first_part.push(title(&item));
        preview.answer(key, choice).await;
        preview.moved(onward).await;
    }
    assert_eq!(first_part, ["Red planet", "Largest planet", "Morning star"]);
    // The second test part opens its two items, and none of the first.
    assert_eq!(preview.item().await["moves"]["items"], json!(["I4", "I5"]));
    assert_eq!(preview.titles().await, ["Red planet", "Largest planet"]);
    preview.answer("I5", "ChoiceC").await;
    preview.answer("I4", "ChoiceA").await;
    let outcomes = preview.ended(&credential).await;
    let value = |identifier: &str| outcomes[identifier]["base"]["float"].as_f64();
    assert_eq!(
        ["PU", "S1", "S2", "PK", "S3", "SCORE"].map(value),
        [
            Some(2.0),
            Some(2.0),
            Some(0.0),
            Some(1.0),
            Some(1.0),
            Some(3.0)
        ]
    );
}

/// platform/test-assembly#Linear navigation
#[tokio::test]
async fn a_candidate_of_a_linear_test_cannot_return_to_an_item_left() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=2).await;
    let mut assembly = algebra(&[json!([{ "item": items[0] }, { "item": items[1] }])]);
    assembly["navigation_mode"] = json!("linear");
    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;

    preview.moved("next").await;

    let second = preview.item().await;
    assert_eq!(second["item"], "I2");
    assert_eq!(second["moves"]["previous"], false, "{second}");
    assert_eq!(second["moves"]["items"], json!([]), "{second}");
}

/// platform/test-assembly#Three sections of one nonlinear test part
#[tokio::test]
async fn a_candidate_returns_from_the_last_section_to_the_first_and_changes_a_response() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &planets_of_three_points()).await;
    let section = |identifier: &str, item: usize| json!({ "title": identifier, "qti_identifier": identifier, "items": [{ "item": items[item] }] });
    let assembly = json!({
        "title": "SKD",
        "navigation_mode": "nonlinear",
        "parts": [{
            "title": "SKD",
            "sections": [section("TWK", 0), section("TIU", 1), section("TKP", 2)],
        }],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    preview.answer("I1", "ChoiceA").await;
    preview.answer("I3", "ChoiceA").await;
    let first = move_to_item(&preview.token, &preview.attempt, "I1").await;
    assert_eq!(title(&first), "Red planet");
    preview.answer("I1", "ChoiceB").await;
    let outcomes = preview.ended(&credential).await;
    let value = |identifier: &str| outcomes[identifier]["base"]["float"].as_f64();
    assert_eq!(
        ["TWK", "TIU", "TKP", "SCORE"].map(value),
        [Some(1.0), Some(0.0), Some(1.0), Some(2.0)]
    );
}

/// platform/test-assembly#Forty-two minutes and thirty seconds
/// platform/staff-interface#Section that closes the one before
///
/// The limit is shorter than the scenario's, and the test waits for it to
/// elapse, the condition it tests.
#[tokio::test]
async fn the_test_part_after_a_section_alone_in_its_own_opens_when_its_time_ends() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=3).await;
    let mut parts: Vec<Value> = items
        .iter()
        .map(|item| part("Penalaran Matematika", &[json!([{ "item": item }])]))
        .collect();
    parts[1]["sections"][0]["time_limit_seconds"] = json!(3);
    let assembly = json!({
        "title": "Tryout 1",
        "navigation_mode": "nonlinear",
        "parts": parts,
    });
    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let untimed: [(String, f64); 0] = [];
    assert_eq!(preview.remaining().await, untimed);

    preview.moved("end_test_part").await;

    let second = preview.item().await;
    assert_eq!(second["moves"]["previous"], false, "{second}");
    assert_eq!(second["moves"]["items"], json!(["I2"]), "{second}");
    let [(unit, seconds)] = preview
        .remaining()
        .await
        .try_into()
        .expect("one timed unit");
    assert_eq!(unit, "P2");
    assert!((0.0..=3.0).contains(&seconds), "{seconds}");
    tokio::time::sleep(std::time::Duration::from_secs_f64(seconds + 0.5)).await;
    let third = preview.item().await;
    assert_eq!(
        (&third["item"], &third["item_state"]),
        (&json!("I3"), &json!("interacting"))
    );
}

/// platform/test-assembly#Timed sections within a test part
///
/// The limits are shorter than the scenario's, and the test waits for the
/// first section's to elapse, the condition it tests.
#[tokio::test]
async fn a_timed_section_closes_its_items_and_the_test_runs_on() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=3).await;
    let section = |item: usize, seconds: u32| json!({ "title": "Timed", "time_limit_seconds": seconds, "items": [{ "item": items[item] }] });
    let mut assembly = algebra(&[]);
    assembly["time_limit_seconds"] = json!(1800);
    assembly["parts"][0]["sections"] = json!([section(0, 3), section(1, 600), section(2, 600)]);
    let test = assembled(&instance, &session, &assembly).await;
    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    let before = preview.remaining().await;
    let left = |remaining: &[(String, f64)], unit: &str| {
        remaining
            .iter()
            .find(|(identifier, _)| identifier == unit)
            .map(|(_, seconds)| *seconds)
    };
    let section_left = left(&before, "S1").expect("the first section is timed");
    tokio::time::sleep(std::time::Duration::from_secs_f64(section_left + 0.5)).await;

    let first = preview.item().await;
    assert_eq!(
        (&first["item"], &first["item_state"]),
        (&json!("I1"), &json!("closed")),
        "the first section's item is closed"
    );
    let remaining = preview.remaining().await;
    assert!(
        left(&remaining, "S1").is_none_or(|seconds| seconds == 0.0),
        "{remaining:?}"
    );
    let whole = test["qti_identifier"].as_str().expect("an identifier");
    let whole = left(&remaining, whole).expect("the test is timed");
    assert!((1700.0..=1797.0).contains(&whole), "{whole}");
}

/// platform/test-assembly#Ten of twenty, shuffled
#[tokio::test]
async fn each_candidate_is_presented_ten_of_twenty_items_in_an_order_of_its_own() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=20).await;
    let named: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    let mut assembly = algebra(&[json!(named)]);
    assembly["parts"][0]["sections"][0]["select"] = json!(10);
    assembly["parts"][0]["sections"][0]["shuffle"] = json!(true);
    let test = assembled(&instance, &session, &assembly).await;
    let mut orders = HashSet::new();
    for _ in 0..2 {
        let titles = PreviewAttempt::start(&instance, &session, &test, 1)
            .await
            .titles()
            .await;
        assert_eq!(titles.len(), 10);
        assert_eq!(titles.iter().collect::<HashSet<_>>().len(), 10);
        orders.insert(titles);
    }
    // Two draws of 10 of 20 in order are alike once in 6.7e11.
    assert_eq!(orders.len(), 2);
}

/// platform/test-assembly#Three items of one point
#[tokio::test]
async fn a_tests_score_is_the_sum_of_its_items_of_their_summed_maximum() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &planets_of_three_points()).await;
    let assembly = algebra(&[
        json!([{ "item": items[0] }]),
        json!([{ "item": items[1] }, { "item": items[2] }]),
    ]);
    let test = assembled(&instance, &session, &assembly).await;
    assert_eq!(
        declared_maximum(&instance, &session, &test).await,
        Some(3.0)
    );

    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;
    for (key, choice) in [("I1", "ChoiceB"), ("I2", "ChoiceC"), ("I3", "ChoiceB")] {
        preview.answer(key, choice).await;
    }
    let outcomes = preview.ended(&credential).await;
    assert_eq!(outcomes["SCORE"], json!({ "base": { "float": 2.0 } }));
}

/// platform/test-assembly#Item without a declared maximum
#[tokio::test]
async fn a_test_with_an_unbounded_item_or_a_selection_declares_no_maximum() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let bounded = imported_items(&instance, &session, &planets_of_three_points()).await;
    let unbounded = import_items(&instance, &session, "first", 1..=1).await;
    let with_unbounded = algebra(&[json!([{ "item": bounded[0] }, { "item": unbounded[0] }])]);
    let mut selecting = algebra(&[json!([{ "item": bounded[0] }, { "item": bounded[1] }])]);
    selecting["parts"][0]["sections"][0]["select"] = json!(1);
    for assembly in [with_unbounded, selecting] {
        let test = assembled(&instance, &session, &assembly).await;
        assert_eq!(declared_maximum(&instance, &session, &test).await, None);
    }
}

/// platform/test-assembly#Item missing from the item bank
#[tokio::test]
async fn an_item_the_item_bank_lacks_is_named_by_its_place_in_the_assembly() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=2).await;
    let held = json!({ "item": items[0] });
    let refused = assemble(
        &instance,
        &session,
        &algebra(&[
            json!([held, held]),
            json!([held, { "item": items[1], "version": 2 }]),
        ]),
    )
    .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(problem["code"], "invalid_request");
    assert_eq!(problem["errors"][0]["field"], "/parts/0/sections/1/items/1");
    assert_eq!(problem["errors"].as_array().map(Vec::len), Some(1));
}

/// platform/test-assembly#Identifier stated
/// platform/test-assembly#Two tests assembled without an identifier
#[tokio::test]
async fn a_test_has_the_qti_identifier_stated_or_one_of_its_own() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": items[0] }])]);
    let first = assembled(&instance, &session, &assembly).await;
    let second = assembled(&instance, &session, &assembly).await;
    assert_ne!(first["qti_identifier"], second["qti_identifier"]);

    let mut stated = assembly.clone();
    stated["qti_identifier"] = json!("algebra-1");
    let test = assembled(&instance, &session, &stated).await;
    let listed = read(&instance, &session, "/v1/content?kind=test&title=algebra").await;
    assert!(
        listed["data"]
            .as_array()
            .expect("a page")
            .iter()
            .any(|listed| listed["id"] == test["id"] && listed["qti_identifier"] == "algebra-1"),
        "{listed}"
    );
}

/// platform/test-assembly#Adding an item
#[tokio::test]
async fn a_revised_assembly_is_the_next_version_and_the_first_stays_as_it_was() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=4).await;
    let named: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    let mut first = algebra(&[json!(named[..3])]);
    first["scores_shown"] = json!({ "total_label": "Total", "each": "section" });
    let test = assembled(&instance, &session, &first).await;
    let id = test["id"].as_str().expect("an identifier");
    let held = read(&instance, &session, &format!("/v1/tests/{id}/assembly")).await;
    assert_eq!(held, test);

    let mut revised = held["assembly"].clone();
    revised["parts"][0]["sections"][0]["items"]
        .as_array_mut()
        .expect("the items")
        .push(named[3].clone());
    let versions = format!("/v1/tests/{id}/versions");
    let send_with_key = async || {
        let answer = instance
            .with_session(Method::POST, &versions, &session)
            .header("idempotency-key", "fourth")
            .json(&revised)
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
        answer.json::<Value>()
    };
    let second = send_with_key().await;
    assert_eq!(
        (&second["id"], &second["version"]),
        (&test["id"], &json!(2))
    );
    assert_eq!(send_with_key().await, second, "a repeat creates nothing");
    let now = read(&instance, &session, &format!("/v1/tests/{id}/assembly")).await;
    assert_eq!(
        (&now["qti_identifier"], &now["version"], &now["assembly"]),
        (&test["qti_identifier"], &json!(2), &revised)
    );
    assert_eq!(now["assembly"]["scores_shown"]["each"], "section");
    for (version, presented) in [(1, 3), (2, 4)] {
        let preview = PreviewAttempt::start(&instance, &session, &test, version).await;
        assert_eq!(preview.titles().await.len(), presented);
    }
}

/// platform/test-assembly#Test part moved
#[tokio::test]
async fn a_test_part_moved_first_is_presented_first_and_keeps_its_score() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &planets_of_three_points()).await;
    let named = |item: usize| json!({ "item": items[item] });
    let assembly = json!({
        "title": "Tryout 1",
        "navigation_mode": "nonlinear",
        "parts": [
            part("Penalaran", &[json!([named(0)])]),
            part("Literasi", &[json!([named(1), named(2)])]),
        ],
    });
    let test = assembled(&instance, &session, &assembly).await;
    let id = test["id"].as_str().expect("an identifier");
    let held = read(&instance, &session, &format!("/v1/tests/{id}/assembly")).await;
    assert_eq!(held["assembly"], identified(&assembly));

    let mut revised = held["assembly"].clone();
    revised["parts"]
        .as_array_mut()
        .expect("the parts")
        .swap(0, 1);
    let second = send(
        &instance,
        &session,
        (Method::POST, &format!("/v1/tests/{id}/versions")),
        Some(&revised),
        StatusCode::CREATED,
    )
    .await;
    assert_eq!(second["version"], 2);
    assert_eq!(
        read(&instance, &session, &format!("/v1/tests/{id}/assembly")).await["assembly"],
        revised
    );
    let preview = PreviewAttempt::start(&instance, &session, &test, 2).await;
    assert_eq!(preview.titles().await, ["Largest planet", "Morning star"]);
    preview.answer("I1", "ChoiceC").await;
    preview.answer("I2", "ChoiceA").await;
    let outcomes = preview.ended(&credential).await;
    let value = |identifier: &str| outcomes[identifier]["base"]["float"].as_f64();
    assert_eq!(
        ["P2", "P1", "SCORE"].map(value),
        [Some(2.0), Some(0.0), Some(2.0)]
    );
}

/// platform/test-assembly#Section replaced by another
#[tokio::test]
async fn a_section_added_to_a_test_has_the_identifier_of_none_it_ever_held() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=3).await;
    let of = |item: usize| algebra(&[json!([{ "item": items[item] }])]);
    let test = assembled(&instance, &session, &of(0)).await;
    let id = test["id"].as_str().expect("an identifier");
    let versions = format!("/v1/tests/{id}/versions");
    let mut identifiers =
        vec![test["assembly"]["parts"][0]["sections"][0]["qti_identifier"].clone()];

    for item in [1, 2] {
        let revision = (Method::POST, versions.as_str());
        let assembly = of(item);
        send(
            &instance,
            &session,
            revision,
            Some(&assembly),
            StatusCode::CREATED,
        )
        .await;
        let held = read(&instance, &session, &format!("/v1/tests/{id}/assembly")).await;
        identifiers.push(held["assembly"]["parts"][0]["sections"][0]["qti_identifier"].clone());
    }

    assert_eq!(identifiers, ["S1", "S2", "S3"]);
}

/// platform/test-assembly#Items of an assembly by title
///
/// The screen that revises an assembly names its items with one request,
/// however many they are.
#[tokio::test]
async fn the_items_of_an_assembly_are_named_once_each_in_their_order() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "named", 1..=3).await;
    let named = |item: usize| json!({ "item": items[item], "version": 1 });
    let sections = [json!([named(2), named(0)]), json!([named(2), named(1)])];
    let test = assembled(&instance, &session, &algebra(&sections)).await;
    let id = test["id"].as_str().expect("an identifier");

    let path = format!("/v1/tests/{id}/assembly/items");
    let answered = read(&instance, &session, &path).await;

    let mut listed = Vec::new();
    for item in [2, 0, 1] {
        let path = format!("/v1/content/{}", items[item]);
        listed.push(read(&instance, &session, &path).await);
    }
    assert_eq!(answered, json!({ "items": listed, "question_sets": [] }));
    assert_eq!(listed[0]["title"], "Question 3");
}

/// platform/test-assembly#Imported test
/// platform/test-assembly#QTI identifier of an imported test
#[tokio::test]
async fn an_imported_test_has_no_assembly_and_keeps_its_qti_identifier() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "algebra-1", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": items[0] }])]);
    let tests = read(&instance, &session, "/v1/content?kind=test").await;
    let id = tests["data"][0]["id"].as_str().expect("an identifier");
    let requests = [
        instance.with_session(Method::GET, &format!("/v1/tests/{id}/assembly"), &session),
        instance.with_session(
            Method::GET,
            &format!("/v1/tests/{id}/assembly/items"),
            &session,
        ),
        instance
            .with_session(Method::POST, &format!("/v1/tests/{id}/versions"), &session)
            .json(&assembly),
    ];
    for request in requests {
        let refused = request.send_checked().await;
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        assert_eq!(refused.json::<Value>()["code"], "test_not_assembled");
    }

    let mut stated = assembly;
    stated["qti_identifier"] = json!("algebra-1");
    let refused = assemble(&instance, &session, &stated).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "qti_identifier_in_use");
    assert_eq!(
        read(&instance, &session, "/v1/content?kind=test").await,
        tests,
        "the item bank holds no new test or version"
    );

    let absent = format!("/v1/tests/{}/assembly", TestId::generate());
    let answer = instance
        .with_session(Method::GET, &absent, &session)
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
}

/// platform/access#Test read by its author
#[tokio::test]
async fn an_author_reads_the_test_at_the_path_its_creation_names() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": items[0] }])]);

    let answer = assemble(&instance, &session, &assembly).await;

    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let test: Value = answer.json();
    let id = test["id"].as_str().expect("an identifier");
    let location = answer.headers()["location"]
        .to_str()
        .expect("a Location")
        .to_owned();
    assert_eq!(location, format!("/v1/tests/{id}"));
    assert_eq!(read(&instance, &session, &location).await, test);
    let members: Vec<&String> = test.as_object().expect("a test").keys().collect();
    assert_eq!(
        members,
        [
            "declares_context_variables",
            "id",
            "outcomes",
            "parts",
            "title",
            "version"
        ]
    );
    assert_eq!(
        (&test["title"], &test["version"]),
        (&json!("Algebra 1"), &json!(1))
    );
    let listed = read(&instance, &session, "/v1/tests?title=algebra").await;
    assert_eq!(listed["data"], json!([test]));
}

/// platform/access#Invigilator choosing a test
/// platform/access#Invigilator choosing the outcomes to rank by
#[tokio::test]
async fn an_invigilator_lists_the_tests_with_their_outcomes_and_parts_and_no_item() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let mut assembly = algebra(&[json!([{ "item": items[0] }])]);
    assembly["scores_shown"] = json!({ "total_label": "Total" });
    let test = assembled(&instance, &session, &assembly).await;
    let organization: Uuid = sqlx::query_scalar("SELECT organization_id FROM organizations")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the organisation");
    let invigilator = instance
        .staff_session(
            OrganizationId::from(organization),
            "ani@example.org",
            &[Role::Invigilator],
        )
        .await;
    let listed = read(&instance, &invigilator, "/v1/tests?title=ALGEBRA").await;
    let only = &listed["data"][0];
    assert_eq!(listed["data"].as_array().map(Vec::len), Some(1), "{listed}");
    let members: Vec<&String> = only.as_object().expect("a test").keys().collect();
    assert_eq!(
        members,
        [
            "declares_context_variables",
            "id",
            "outcomes",
            "parts",
            "title",
            "version"
        ]
    );
    assert_eq!(
        (&only["id"], &only["title"], &only["version"]),
        (&test["id"], &json!("Algebra 1"), &json!(1))
    );
    let score = only["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .find(|outcome| outcome["identifier"] == "SCORE")
        .expect("the test score");
    assert_eq!(score["label"], "Total", "{only}");
    assert_eq!(
        only["parts"][0]["sections"][0]["title"], "Equations",
        "{only}"
    );
    let refused = instance
        .with_session(Method::GET, "/v1/content?kind=test", &invigilator)
        .send_checked()
        .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_assembly_repeated_with_its_key_is_answered_with_the_test_it_made() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=2).await;
    let assembly = algebra(&[json!([{ "item": items[0] }])]);
    let send_with_key = async |assembly: &Value| {
        instance
            .with_session(Method::POST, "/v1/tests", &session)
            .header("idempotency-key", "algebra")
            .json(assembly)
            .send_checked()
            .await
    };
    let first = send_with_key(&assembly).await;
    assert_eq!(first.status(), StatusCode::CREATED, "{}", first.text());
    let repeated = send_with_key(&assembly).await;
    assert_eq!(repeated.status(), StatusCode::CREATED);
    assert_eq!(repeated.json::<Value>(), first.json::<Value>());
    let other = send_with_key(&algebra(&[json!([{ "item": items[1] }])])).await;
    assert_eq!(other.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(other.json::<Value>()["code"], "idempotency_key_reused");

    let test = first.json::<Value>()["id"].clone();
    let content = format!("/v1/content/{}", test.as_str().expect("an identifier"));
    let deleted = instance
        .with_session(Method::DELETE, &content, &session)
        .send_checked()
        .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        send_with_key(&assembly).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_test_of_1_000_items_the_most_an_assembly_names_is_assembled() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1000).await;
    let named: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    let halves = named.split_at(500);
    let test = assembled(
        &instance,
        &session,
        &algebra(&[json!(halves.0), json!(halves.1)]),
    )
    .await;
    assert_eq!(test["version"], 1);
}
