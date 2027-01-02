//! Tests assembled from items of the item bank: their test parts and
//! sections in order, their time limits, their scores, the item versions
//! they refer to, and their QTI identifiers.

use std::collections::HashSet;

use provatia_kernel_client as kernel_client;
use provatia_kernel_testing::move_to_item;
use provatia_platform::access::Role;
use provatia_platform::id::TestId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{
    PreviewAttempt, import_package, item_identifier, kernel, numbered_package, organization_of,
    signed_in,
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
pub(crate) fn planets_of_three_points() -> Vec<(String, Vec<u8>)> {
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
    instance.read(&path, session).await["outcomes"]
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
    instance.post("/v1/tests", session, assembly).await
}

/// The test assembled from `assembly` with `session`, which must succeed,
/// as its assembly reads it: with its QTI identifier and its version.
pub(crate) async fn assembled(instance: &Instance, session: &str, assembly: &Value) -> Value {
    let answer = assemble(instance, session, assembly).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let test: Value = answer.json();
    let id = test["id"].as_str().expect("an identifier");
    instance
        .read(&format!("/v1/tests/{id}/assembly"), session)
        .await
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
    let presented = preview.item_identifiers().await;

    assert_eq!(presented.len(), 60, "{presented:?}");
    for (item, first) in presented.iter().zip((100..).step_by(2)) {
        let pair = [first, first + 1].map(|number| format!("q{number}"));
        assert!(pair.contains(item), "{item} of {pair:?}");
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

    let listed = instance
        .read("/v1/content?kind=test&title=algebra", &session)
        .await;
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
            .item_identifiers()
            .await,
        ["q1", "q3", "q2"]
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

/// The test parts and sections that the description of version 1 of `test`
/// gives, with their identifiers, titles, modes, time limits, and item
/// references.
pub(crate) async fn structure_of(instance: &Instance, session: &str, test: &str) -> Value {
    let path = format!("/v1/content/{test}/versions/1/description");
    instance.read(&path, session).await["structure"].clone()
}

/// platform/test-assembly#Item updated after assembly
#[tokio::test]
async fn a_test_presents_the_version_named_or_the_latest_when_it_was_assembled() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let second = provatia_service_testing::content::revised(numbered_package("first", 1..=1));
    let third = provatia_service_testing::content::revised(second.clone());
    import_package(&instance, &session, &second).await;
    let assembly = algebra(&[json!([{ "item": items[0] }, { "item": items[0], "version": 1 }])]);
    let test = assembled(&instance, &session, &assembly).await;
    import_package(&instance, &session, &third).await;

    let test = test["id"].as_str().expect("an identifier").to_owned();
    let test = kernel_client::TestId::from(test);
    let test = kernel(&credential).get_content(&test).await;
    let test = test.expect("the test");
    let pinned = test.items.iter().flatten();
    let versions: Vec<u32> = pinned.map(|pinned| pinned.version).collect();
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
        first_part.push(item_identifier(&item));
        preview.answer(key, choice).await;
        preview.moved(onward).await;
    }
    assert_eq!(first_part, ["red-planet", "largest-planet", "morning-star"]);
    // The second test part opens its two items, and none of the first.
    assert_eq!(preview.item().await["moves"]["items"], json!(["I4", "I5"]));
    assert_eq!(
        preview.item_identifiers().await,
        ["red-planet", "largest-planet"]
    );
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
    assert_eq!(item_identifier(&first), "red-planet");
    preview.answer("I1", "ChoiceB").await;
    let outcomes = preview.ended(&credential).await;
    let value = |identifier: &str| outcomes[identifier]["base"]["float"].as_f64();
    assert_eq!(
        ["TWK", "TIU", "TKP", "SCORE"].map(value),
        [Some(1.0), Some(0.0), Some(1.0), Some(2.0)]
    );
}

/// platform/test-assembly#Forty-two minutes and thirty seconds
/// platform/staff-interface/tests#Section that closes the one before
///
/// The time is that of the test part, and the kernel presents the next part
/// once it is over (`specs/kernel/candidate-session`).
#[tokio::test]
async fn the_time_of_a_section_alone_in_its_test_part_runs_as_the_test_parts() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=3).await;
    let mut parts: Vec<Value> = items
        .iter()
        .map(|item| part("Penalaran Matematika", &[json!([{ "item": item }])]))
        .collect();
    parts[1]["sections"][0]["time_limit_seconds"] = json!(2550);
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
    assert!((2450.0..=2550.0).contains(&seconds), "{seconds}");
}

/// platform/test-assembly#Timed sections within a test part
///
/// The kernel closes the items of a section whose time is over
/// (`specs/kernel/candidate-session`).
#[tokio::test]
async fn the_time_of_a_section_and_that_of_the_test_run_side_by_side() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=3).await;
    let section = |item: usize, seconds: u32| json!({ "title": "Timed", "time_limit_seconds": seconds, "items": [{ "item": items[item] }] });
    let mut assembly = algebra(&[]);
    assembly["time_limit_seconds"] = json!(1800);
    assembly["parts"][0]["sections"] = json!([section(0, 600), section(1, 600), section(2, 600)]);
    let test = assembled(&instance, &session, &assembly).await;

    let preview = PreviewAttempt::start(&instance, &session, &test, 1).await;

    let remaining = preview.remaining().await;
    let whole = test["qti_identifier"].as_str().expect("an identifier");
    let limits = [(whole, 1800.0), ("S1", 600.0)];
    assert_eq!(remaining.len(), limits.len(), "{remaining:?}");
    for (unit, limit) in limits {
        let left = remaining.iter().find(|(timed, _)| timed == unit);
        let (_, left) = left.unwrap_or_else(|| panic!("{unit} is timed: {remaining:?}"));
        assert!((limit - 100.0..=limit).contains(left), "{remaining:?}");
    }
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
        let presented = PreviewAttempt::start(&instance, &session, &test, 1)
            .await
            .item_identifiers()
            .await;
        assert_eq!(presented.len(), 10);
        assert_eq!(presented.iter().collect::<HashSet<_>>().len(), 10);
        orders.insert(presented);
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
async fn a_test_with_an_unbounded_item_declares_no_maximum() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let bounded = imported_items(&instance, &session, &planets_of_three_points()).await;
    let unbounded = import_items(&instance, &session, "first", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": bounded[0] }, { "item": unbounded[0] }])]);
    let test = assembled(&instance, &session, &assembly).await;
    assert_eq!(declared_maximum(&instance, &session, &test).await, None);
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
    let listed = instance
        .read("/v1/content?kind=test&title=algebra", &session)
        .await;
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
    let held = instance
        .read(&format!("/v1/tests/{id}/assembly"), &session)
        .await;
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
    let now = instance
        .read(&format!("/v1/tests/{id}/assembly"), &session)
        .await;
    assert_eq!(
        (&now["qti_identifier"], &now["version"], &now["assembly"]),
        (&test["qti_identifier"], &json!(2), &revised)
    );
    assert_eq!(now["assembly"]["scores_shown"]["each"], "section");
    for (version, presented) in [(1, 3), (2, 4)] {
        let preview = PreviewAttempt::start(&instance, &session, &test, version).await;
        assert_eq!(preview.item_identifiers().await.len(), presented);
    }
}

/// What the platform keeps of a test, its assembly and its outline, goes with
/// the kernel's.
#[tokio::test]
async fn a_test_deleted_leaves_nothing() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = import_items(&instance, &session, "first", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": item[0] }])]);
    let test = assembled(&instance, &session, &assembly).await;
    let kept = async || {
        sqlx::query_as::<_, (i64, i64)>(
            "SELECT (SELECT count(*) FROM assemblies), (SELECT count(*) FROM test_outlines)",
        )
        .fetch_one(&instance.database.pool)
        .await
        .expect("what is kept")
    };
    assert_eq!(kept().await, (1, 1));

    let path = format!("/v1/content/{}", test["id"].as_str().expect("one"));
    let deleted = instance.delete(&path, &session).await;

    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    assert_eq!(kept().await, (0, 0));
}

/// The answer to the assembly of `item` titled `title`, whose test part and
/// section state no identifier, sent to `path` under the key `title`.
async fn send_titled(
    instance: &Instance,
    session: &str,
    path: &str,
    title: &str,
    item: &str,
) -> Answer {
    let mut assembly = algebra(&[json!([{ "item": item }])]);
    assembly["title"] = json!(title);
    instance
        .with_session(Method::POST, path, session)
        .header("idempotency-key", title)
        .json(&assembly)
        .send_checked()
        .await
}

/// platform/test-assembly#Revision cut off before a colleague's
#[tokio::test]
async fn a_revision_cut_off_is_stored_by_its_repeat_after_a_colleagues() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = import_items(&instance, &session, "first", 1..=1).await;
    let send = async |path: &str, title: &str| {
        send_titled(&instance, &session, path, title, &item[0]).await
    };
    let first: Value = send("/v1/tests", "first")
        .await
        .json_with(StatusCode::CREATED);
    let test = format!("/v1/tests/{}", first["id"].as_str().expect("one"));
    let versions = format!("{test}/versions");

    instance
        .database
        .fail_commits_writing("audit_records")
        .await;
    let failed = send(&versions, "author").await;
    instance
        .database
        .allow_commits_writing("audit_records")
        .await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let colleague = send(&versions, "colleague").await;
    assert_eq!(colleague.json_with(StatusCode::CREATED)["version"], 3);

    let repeated: Value = send(&versions, "author")
        .await
        .json_with(StatusCode::CREATED);
    assert_eq!(
        (&repeated["version"], &repeated["title"]),
        (&json!(4), &json!("author"))
    );
    let held = instance.read(&format!("{test}/assembly"), &session).await;
    assert_eq!(
        (&held["version"], &held["assembly"]["title"]),
        (&json!(4), &json!("author"))
    );
}

/// platform/test-assembly#Creation cut off before a revision
#[tokio::test]
async fn a_test_whose_creation_was_cut_off_is_revised_once_the_creation_is_repeated() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = import_items(&instance, &session, "first", 1..=1).await;
    let send = async |path: &str, title: &str| {
        send_titled(&instance, &session, path, title, &item[0]).await
    };
    let tests = async || -> Vec<Value> {
        let tests = instance.read("/v1/content?kind=test", &session).await;
        let ids = tests["data"].as_array().expect("the tests").iter();
        ids.map(|test| test["id"].clone()).collect()
    };
    let imported = tests().await;
    let database = &instance.database;
    database.fail_commits_writing("audit_records").await;
    let failed = send("/v1/tests", "first").await;
    database.allow_commits_writing("audit_records").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let mut stored = tests().await;
    stored.retain(|test| !imported.contains(test));
    let [test] = &stored[..] else {
        panic!("the kernel stored one test: {stored:?}");
    };
    let versions = format!("/v1/tests/{}/versions", test.as_str().expect("one"));

    let refused: Value = send(&versions, "second")
        .await
        .json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "test_not_assembled");
    let detail = refused["detail"].as_str().expect("a detail");
    assert!(detail.contains("repeat that request"), "{detail}");

    let repeated = send("/v1/tests", "first").await;
    assert_eq!(&repeated.json_with(StatusCode::CREATED)["id"], test);
    let revised = send(&versions, "second").await;
    assert_eq!(revised.json_with(StatusCode::CREATED)["version"], 2);
}

/// platform/item-bank#Colleague's version before the repeat
#[tokio::test]
async fn a_repeat_after_a_colleagues_revision_is_answered_with_its_own_version() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let item = import_items(&instance, &session, "first", 1..=1).await;
    let send = async |path: &str, title: &str| -> Value {
        let answer = send_titled(&instance, &session, path, title, &item[0]).await;
        answer.json_with(StatusCode::CREATED)
    };
    let first = send("/v1/tests", "first").await;
    let versions = format!("/v1/tests/{}/versions", first["id"].as_str().expect("one"));
    let second = send(&versions, "second").await;
    assert_eq!(send(&versions, "colleague").await["version"], 3);

    for (path, answered) in [(versions.as_str(), &second), ("/v1/tests", &first)] {
        let title = answered["title"].as_str().expect("a title");
        assert_eq!(send(path, title).await, *answered);
    }
    assert_eq!(
        [&first, &second].map(|test| (&test["version"], &test["title"])),
        [(&json!(1), &json!("first")), (&json!(2), &json!("second"))]
    );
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
    let held = instance
        .read(&format!("/v1/tests/{id}/assembly"), &session)
        .await;
    assert_eq!(held["assembly"], identified(&assembly));

    let mut revised = held["assembly"].clone();
    revised["parts"]
        .as_array_mut()
        .expect("the parts")
        .swap(0, 1);
    let second = instance
        .post(&format!("/v1/tests/{id}/versions"), &session, &revised)
        .await
        .json_with(StatusCode::CREATED);
    assert_eq!(second["version"], 2);
    assert_eq!(
        instance
            .read(&format!("/v1/tests/{id}/assembly"), &session)
            .await["assembly"],
        revised
    );
    let preview = PreviewAttempt::start(&instance, &session, &test, 2).await;
    assert_eq!(
        preview.item_identifiers().await,
        ["largest-planet", "morning-star"]
    );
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
        let assembly = of(item);
        instance
            .post(versions.as_str(), &session, &assembly)
            .await
            .json_with(StatusCode::CREATED);
        let held = instance
            .read(&format!("/v1/tests/{id}/assembly"), &session)
            .await;
        identifiers.push(held["assembly"]["parts"][0]["sections"][0]["qti_identifier"].clone());
    }

    assert_eq!(identifiers, ["S1", "S2", "S3"]);
}

/// platform/test-assembly#Imported test
/// platform/test-assembly#QTI identifier of an imported test
#[tokio::test]
async fn an_imported_test_has_no_assembly_and_keeps_its_qti_identifier() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "algebra-1", 1..=1).await;
    let assembly = algebra(&[json!([{ "item": items[0] }])]);
    let tests = instance.read("/v1/content?kind=test", &session).await;
    let id = tests["data"][0]["id"].as_str().expect("an identifier");
    let requests = [
        instance.with_session(Method::GET, &format!("/v1/tests/{id}/assembly"), &session),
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
        instance.read("/v1/content?kind=test", &session).await,
        tests,
        "the item bank holds no new test or version"
    );

    let absent = format!("/v1/tests/{}/assembly", TestId::generate());
    let answer = instance.get(&absent, &session).await;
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
    assert_eq!(instance.read(&location, &session).await, test);
    let members: Vec<&String> = test.as_object().expect("a test").keys().collect();
    assert_eq!(
        members,
        [
            "candidate_needs",
            "created_at",
            "created_by",
            "device_check",
            "draws_items",
            "id",
            "outcomes",
            "parts",
            "shows_solutions",
            "timed_units",
            "title",
            "version"
        ]
    );
    assert_eq!(
        (&test["title"], &test["version"]),
        (&json!("Algebra 1"), &json!(1))
    );
    let listed = instance
        .read("/v1/tests?title=alge%C2%ADbra", &session)
        .await;
    assert_eq!(listed["data"], json!([test]));
}

/// platform/access#Invigilator choosing a test
/// platform/access#Invigilator choosing the outcomes to rank by
/// platform/access#Two tests of one title
#[tokio::test]
async fn an_invigilator_lists_the_tests_with_their_outcomes_and_parts_and_no_item() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1).await;
    let mut assembly = algebra(&[json!([{ "item": items[0] }])]);
    assembly["scores_shown"] = json!({ "total_label": "Total" });
    let test = assembled(&instance, &session, &assembly).await;
    let organization = organization_of(&instance).await;
    let colleague = instance
        .staff_session(organization, "dedi@example.org", &[Role::Author])
        .await;
    sqlx::query(
        "UPDATE staff_members SET display_name = 'Dedi' WHERE email_address = 'dedi@example.org'",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the colleague is named");
    let newer = assembled(&instance, &colleague, &assembly).await;
    let invigilator = instance
        .staff_session(organization, "ani@example.org", &[Role::Invigilator])
        .await;
    let listed = instance.read("/v1/tests?title=ALGEBRA", &invigilator).await;
    let listed = listed["data"].as_array().expect("the tests");
    let ids: Vec<&Value> = listed.iter().map(|each| &each["id"]).collect();
    assert_eq!(ids, [&newer["id"], &test["id"]]);
    let authors: Vec<&Value> = listed.iter().map(|each| &each["created_by"]).collect();
    assert_eq!(authors, ["Dedi", "Rina Halim"]);
    let only = &listed[1];
    let members: Vec<&String> = only.as_object().expect("a test").keys().collect();
    assert_eq!(
        members,
        [
            "candidate_needs",
            "created_at",
            "created_by",
            "device_check",
            "draws_items",
            "id",
            "outcomes",
            "parts",
            "shows_solutions",
            "timed_units",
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
    let refused = instance.get("/v1/content?kind=test", &invigilator).await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
}

/// An assembly at each of its bounds: 1,000 items in 100 sections, each in a
/// test part of its own, with the longest texts and times and the most tries.
#[tokio::test]
async fn a_test_at_every_bound_of_an_assembly_is_assembled() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = import_items(&instance, &session, "first", 1..=1000).await;
    let title = "a".repeat(200);
    let parts: Vec<Value> = items
        .chunks(10)
        .map(|items| {
            let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
            json!({
                "title": title,
                "rules": { "tries": 100 },
                "sections": [{ "title": title, "time_limit_seconds": 86_400, "items": items }],
            })
        })
        .collect();
    let test = assembled(
        &instance,
        &session,
        &json!({
            "title": title,
            "navigation_mode": "nonlinear",
            "explanations_shown": "after_each_item",
            "time_limit_seconds": 86_400,
            "scores_shown": { "total_label": "a".repeat(100) },
            "parts": parts,
        }),
    )
    .await;
    assert_eq!(
        test["assembly"]["parts"].as_array().map(Vec::len),
        Some(100)
    );
}
