//! What of a question a correction changes, which one asks for an answer that
//! nobody could give, and which one brings an earlier version back.

use std::collections::BTreeMap;

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::annulment::annulled;
use crate::corrected_passages::{id, passage, rescore, rescore_once, revise, started_of};
use crate::rescoring::result;
use crate::support::CandidateAttempt;
use crate::support::documents::{
    ITEM_TYPE, STIMULUS_TYPE, TEST_TYPE, item, item_ref, package, test,
};

/// Questions, each named for the part that its correction changes, with that
/// part, what stands in its place, and what the list names. The picture of
/// `picture` and the passage of `about` are others.
const CORRECTED: [(&str, &str, &str, &[&str]); 8] = [
    (
        "key",
        "<qti-value>ChoiceB<",
        "<qti-value>ChoiceA<",
        &["key"],
    ),
    ("cost", r#"value="0""#, r#"value="-1""#, &["scoring"]),
    ("option", ">Venus<", ">Saturn<", &["text"]),
    ("picture", "", "", &["files"]),
    ("why", "Iron rusts.", "It is red.", &["explanation"]),
    ("guide", "One point.", "Two points.", &["guide"]),
    ("title", r#"title="title""#, r#"title="Mars""#, &[]),
    ("about", "", "", &["text"]),
];

/// The question `name`, with each part that [`CORRECTED`] names.
fn question(name: &str) -> String {
    let guide = r#"<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>One point.</p></qti-content-body></qti-rubric-block>"#;
    let parts = [
        (
            "</qti-correct-response>",
            r#"</qti-correct-response>
    <qti-mapping default-value="0"><qti-map-entry map-key="ChoiceB" mapped-value="1"/></qti-mapping>"#,
        ),
        (
            r#"<qti-outcome-declaration identifier="SCORE""#,
            r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE""#,
        ),
        (
            "<qti-item-body>",
            &format!(r#"<qti-item-body>{guide}<p><img src="{name}.svg" alt="Mars"/></p>"#),
        ),
        ("match_correct", "map_response"),
        (
            "</qti-assessment-item>",
            r#"<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="shown" show-hide="show"><qti-content-body>Iron rusts.</qti-content-body></qti-modal-feedback></qti-assessment-item>"#,
        ),
    ];
    let document = item(name, name, (name == "about").then_some("p.xml"));
    parts.iter().fold(document, |document, (part, whole)| {
        document.replace(part, whole)
    })
}

/// The package of a test of the questions of [`CORRECTED`], each of them as it
/// was or corrected.
fn questions(is_corrected: bool) -> Vec<(String, Vec<u8>)> {
    let (colour, about) = if is_corrected {
        ("teal", "moons")
    } else {
        ("red", "passage")
    };
    let stimulus = passage("two moons").replace(
        r#"identifier="passage""#,
        &format!(r#"identifier="{about}""#),
    );
    let references = CORRECTED.map(|(name, ..)| item_ref(name, &format!("{name}.xml")));
    let whole = test("planets", &references.concat());
    let mut resources = vec![
        (STIMULUS_TYPE, "p.xml".to_owned(), stimulus),
        (TEST_TYPE, "test.xml".to_owned(), whole),
    ];
    for (name, earlier, now, _) in CORRECTED {
        let mut document = question(name);
        if is_corrected && !earlier.is_empty() {
            assert_eq!(document.matches(earlier).count(), 1, "{name}");
            document = document.replace(earlier, now);
        }
        resources.push((ITEM_TYPE, format!("{name}.xml"), document));
        let fill = if name == "picture" { colour } else { "red" };
        let picture = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9" fill="{fill}"/>"#
        );
        resources.push(("webcontent", format!("{name}.svg"), picture));
    }
    package(&resources)
}

/// The corrected content of `delivery`, of the tenant of `attempt`.
pub(crate) async fn corrected_of(attempt: &CandidateAttempt, delivery: &str) -> Vec<Value> {
    let path = format!("/v1/deliveries/{delivery}/corrected-content");
    let page = attempt.tenant.client.get(&path).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.text());
    let rows = page.json()["data"].take();
    serde_json::from_value(rows).expect("the page's data")
}

/// kernel/results#Part that a correction changes
#[tokio::test]
async fn each_corrected_question_names_what_of_it_changed() {
    let (attempt, first) = started_of(&questions(false)).await;
    let import = attempt.tenant.client.import(&questions(true)).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());

    let expected: BTreeMap<String, Value> = first["items"]
        .as_array()
        .expect("the items")
        .iter()
        .map(|stored| {
            let path = stored["path"].as_str().expect("a path");
            let of_path = CORRECTED
                .iter()
                .find(|(name, ..)| path == format!("{name}.xml"));
            let (_, _, _, changes) = of_path.expect("a question");
            (stored["id"].to_string(), json!(changes))
        })
        .collect();
    let named = |rows: &[Value], member: &str| -> BTreeMap<String, Value> {
        let rows = rows.iter().filter(|row| row["kind"] != "test");
        rows.map(|row| (row[member].to_string(), row["changes"].clone()))
            .collect()
    };
    let rows = corrected_of(&attempt, &attempt.delivery).await;
    assert_eq!(named(&rows, "id"), expected);
    let whole = rows.iter().find(|row| row["kind"] == "test");
    let whole = whole.expect("the test, which brings the other passage");
    let brought = whole["items"].as_array().expect("the items it replaces");
    assert_eq!(named(brought, "item"), expected);
    assert_eq!(whole.get("changes"), None);
    for row in rows.iter().chain(brought) {
        assert_eq!(
            (row.get("restored_version"), row.get("replaced_by")),
            (None, None),
            "{row}"
        );
    }
}

/// An option that the first version of the question of [`planet`] lacks.
const PLUTO: &str = r#"<qti-simple-choice identifier="ChoiceC">Pluto</qti-simple-choice>"#;
/// What makes it a wrong answer.
const COSTS: &str =
    r#"<qti-mapping><qti-map-entry map-key="ChoiceC" mapped-value="-1"/></qti-mapping>"#;

/// The package of a test of one question, whose key is `key`, and which offers
/// `options` beside Venus and Mars, with `scoring` beside the key.
fn planet(key: &str, options: &str, scoring: &str) -> Vec<(String, Vec<u8>)> {
    let last = r#"<qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>"#;
    let score = r#"identifier="SCORE" cardinality="single" base-type="float""#;
    let document = item("one", "one", None)
        .replace(score, &format!(r#"{score} normal-maximum="1""#))
        .replace("<qti-value>ChoiceB<", &format!("<qti-value>{key}<"))
        .replace(
            "</qti-correct-response>",
            &format!("</qti-correct-response>{scoring}"),
        )
        .replace(last, &format!("{last}{options}"));
    package(&[
        (ITEM_TYPE, "one.xml".to_owned(), document),
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "one.xml")),
        ),
    ])
}

/// kernel/results#Right answer that nobody was given
/// kernel/results#Wrong answer added
#[tokio::test]
async fn a_key_that_nobody_could_choose_keeps_a_correction_from_being_taken() {
    let (attempt, first) = started_of(&planet("ChoiceB", "", "")).await;
    let client = &attempt.tenant.client;
    attempt.view().await;
    let saved = attempt.save("I1", "answer", 0, "ChoiceA").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let before = result(client, &attempt).await;
    let item = id(&first, "items", 0);

    client.import(&planet("ChoiceC", PLUTO, "")).await;
    let refuses = async |version: u32| {
        let rows = corrected_of(&attempt, &attempt.delivery).await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(
            rows[0]["differences"],
            json!([{ "kind": "choice_missing" }])
        );
        for (field, asked) in [
            ("/version", json!({ "item": item, "version": version })),
            ("/test_version", json!({ "test_version": version })),
        ] {
            let refused = rescore(&attempt, &asked).await;
            assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{asked}");
            let errors = &refused.json()["errors"];
            let detail = errors[0]["detail"].as_str().unwrap_or_default();
            assert_eq!(errors[0]["field"], field, "{errors}");
            let named = "ChoiceC in its scoring, which nobody who was given version 1 could choose";
            assert!(detail.contains(named), "{errors}");
        }
    };
    refuses(2).await;
    assert_eq!(result(client, &attempt).await, before);

    // A wrong answer that whoever starts later is given too does not make it one
    // that the first could have chosen.
    client.import(&planet("ChoiceA", PLUTO, COSTS)).await;
    let rows = corrected_of(&attempt, &attempt.delivery).await;
    assert_eq!(rows[0]["changes"], json!(["key", "scoring", "text"]));
    assert_eq!(rows[0]["differences"], json!([]));
    rescore_once(&attempt, &json!({ "item": item, "version": 3 }), 1).await;
    client.import(&planet("ChoiceC", PLUTO, "")).await;
    refuses(4).await;
}

/// kernel/results#Version that nobody was given
#[tokio::test]
async fn a_version_that_nobody_was_given_keeps_no_right_answer_from_being_taken() {
    let (first, import) = started_of(&planet("ChoiceB", "", "")).await;
    let client = &first.tenant.client;
    let item = id(&import, "items", 0);
    let delivery = client.deliver_test(id(&import, "tests", 0)).await;
    let attempt = CandidateAttempt {
        tenant: first.tenant.clone(),
        delivery,
        id: first.id.clone(),
        token: first.token.clone(),
    };
    client.import(&planet("ChoiceA", PLUTO, COSTS)).await;
    client.import(&planet("ChoiceC", PLUTO, "")).await;
    let puts = async |version: u32, ended: usize| {
        let asked = json!({ "item": item, "version": version });
        rescore_once(&attempt, &asked, ended).await;
    };
    let keeps = async || {
        let rows = corrected_of(&attempt, &attempt.delivery).await;
        rows[0]["differences"].clone()
    };
    // Nobody began with version 1, before the first rescoring or after the
    // second.
    puts(2, 1).await;
    attempt.start_for("second").await;
    puts(1, 2).await;
    assert_eq!(keeps().await, json!([]));
    attempt.start_for("third").await;
    assert_eq!(keeps().await, json!([{ "kind": "choice_missing" }]));
}

/// kernel/results#Question mended after its annulment
#[tokio::test]
async fn a_question_annulled_here_is_listed_as_such_until_a_version_scores_it() {
    let (attempt, first) = started_of(&planet("ChoiceA", "", "")).await;
    let client = &attempt.tenant.client;
    let item = id(&first, "items", 0);
    client.import(&planet("ChoiceB", "", "")).await;
    let is_annulled = async || {
        let rows = corrected_of(&attempt, &attempt.delivery).await;
        rows.iter()
            .map(|row| row["annulled"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(is_annulled().await, [json!(false)]);
    annulled(&attempt, client, item, 1).await;
    assert_eq!(is_annulled().await, [json!(true)]);
    rescore_once(&attempt, &json!({ "item": item, "version": 2 }), 2).await;
    client.import(&planet("ChoiceA", "", "")).await;
    assert_eq!(is_annulled().await, [json!(false)]);
}

/// kernel/results#Older package imported again
/// kernel/results#Correction taken back
#[tokio::test]
async fn a_correction_names_the_earlier_version_that_it_brings_back() {
    let (wrong, right) = (planet("ChoiceA", "", ""), planet("ChoiceB", "", ""));
    let (attempt, first) = started_of(&wrong).await;
    let client = &attempt.tenant.client;
    let item = id(&first, "items", 0);
    let listed = async |delivery: &str| {
        let rows = corrected_of(&attempt, delivery).await;
        let row = |row: &Value| {
            json!([
                row["version"],
                row["restored_version"],
                row["replaced_by"],
                row["changes"]
            ])
        };
        rows.iter().map(row).collect::<Vec<_>>()
    };
    client.import(&right).await;
    assert_eq!(
        listed(&attempt.delivery).await,
        [json!([2, null, null, ["key"]])]
    );
    let corrected = json!({ "test_version": 2 });
    let later = client
        .deliver_test_with(id(&first, "tests", 0), &corrected)
        .await;
    assert_eq!(listed(&later).await, [json!(null); 0]);
    rescore_once(&attempt, &json!({ "item": item, "version": 2 }), 1).await;
    assert_eq!(listed(&attempt.delivery).await, [json!(null); 0]);

    // Version 1 scores the delivery again, which took version 2 back.
    rescore_once(&attempt, &json!({ "item": item, "version": 1 }), 2).await;
    assert_eq!(
        listed(&attempt.delivery).await,
        [json!([2, null, 2, ["key"]])]
    );
    rescore_once(&attempt, &json!({ "item": item, "version": 2 }), 3).await;

    let again = client.import(&wrong).await.json();
    assert_eq!(listed(&attempt.delivery).await, [json!([3, 1, 3, ["key"]])]);
    assert_eq!(listed(&later).await, [json!([3, 1, null, ["key"]])]);

    // The test, scored otherwise, brings it along.
    let weighed = item_ref("I1", "one.xml").replace(
        "/>",
        r#"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref>"#,
    );
    let (tests, root) = (id(&first, "tests", 0), again["root"].as_str());
    revise(
        &attempt,
        tests,
        (root.expect("the root"), "test.xml"),
        &test("planets", &weighed),
    )
    .await;
    let rows = corrected_of(&attempt, &attempt.delivery).await;
    let whole = rows.iter().find(|row| row["kind"] == "test");
    let whole = whole.expect("the test, whose weight is another");
    assert_eq!(whole.get("replaced_by"), None);
    let brought = json!([{
        "item": item, "version": 3, "title": "one", "changes": ["key"],
        "restored_version": 1, "replaced_by": 3,
    }]);
    assert_eq!(whole["items"], brought);

    // With the test, which brings the item, it is one rescoring.
    let version = json!({ "test_version": whole["version"] });
    rescore_once(&attempt, &version, 4).await;
    assert_eq!(listed(&attempt.delivery).await, [json!(null); 0]);
    rescore_once(&attempt, &json!({ "item": item, "version": 2 }), 5).await;
    assert_eq!(listed(&attempt.delivery).await, [json!([3, 1, 5, ["key"]])]);
}
