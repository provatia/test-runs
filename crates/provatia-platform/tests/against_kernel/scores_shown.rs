//! The scores that candidates read of an assembled test beside its total, by
//! section or by topic: what a topic changed later leaves, and the assemblies
//! refused.

use std::slice;

use provatia_kernel_testing::IssuedCredential;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::{assemble, assembled, imported_items};
use crate::instance::Instance;
use crate::pass_marks::{scored_package, take};
use crate::support::{Published, examination_of, open_window, publish, signed_in, taken_attempt};

/// Gives each of `items` its topic of `topics`.
async fn classify(instance: &Instance, session: &str, items: &[String], topics: &[&str]) {
    for (item, topic) in items.iter().zip(topics) {
        let path = format!("/v1/content/{item}");
        let change = json!({ "topic": topic });
        let changed = instance.patch(&path, session, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }
}

/// A section titled `title` of `items`.
fn section(title: &str, items: &[String]) -> Value {
    let items: Vec<Value> = items.iter().map(|item| json!({ "item": item })).collect();
    json!({ "title": title, "items": items })
}

/// An assembly of `sections` in one nonlinear test part, whose candidates
/// read the total and what `each` states, with `without_topic_label`, if any,
/// for the items without a topic.
fn assembly(sections: &[Value], each: &str, without_topic_label: Option<&str>) -> Value {
    let mut shown = json!({ "total_label": "Total", "each": each });
    if let Some(label) = without_topic_label {
        shown["without_topic_label"] = json!(label);
    }
    json!({
        "title": "Numbers",
        "scores_shown": shown,
        "navigation_mode": "nonlinear",
        "parts": [{ "title": "Numbers", "sections": sections }],
    })
}

/// The label, the value, and the maximum of each outcome that a candidate
/// who answers the items of `test` with `choices` reads once it is released.
async fn read_after(
    (instance, session, credential): (Instance, String, IssuedCredential),
    test: &Value,
    choices: &[&str],
) -> Vec<(Value, Value, Value)> {
    let examination = examination_of(&instance, &session, (test, 1), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let (entry, _) = published.codes[0];
    let entry_token = published.enter(entry).await;
    assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    take(&token, &attempt, choices, None).await;
    published.completed(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK);
    let shown: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
        .await
        .json();
    shown["results"][0]["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .map(|outcome| {
            let base = outcome["value"]["base"].as_object().expect("a value");
            (
                outcome["label"].clone(),
                base.values().next().expect("a value").clone(),
                outcome["maximum"].clone(),
            )
        })
        .collect()
}

/// platform/test-assembly#Two topics
/// platform/test-assembly#Topic changed after the assembly
#[tokio::test]
async fn a_candidate_reads_the_score_of_each_topic_the_items_had_when_the_test_was_assembled() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"); 5])).await;
    let topics = ["Ratios", "Ratios", "Ratios", "Percentages", "Percentages"];
    classify(&instance, &session, &items, &topics).await;
    let stated = assembly(&[section("Numbers", &items)], "topic", None);
    let test = assembled(&instance, &session, &stated).await;
    classify(&instance, &session, &items, &["Percentages"]).await;
    let id = test["id"].as_str().expect("an identifier");
    let versions = format!("/v1/tests/{id}/versions");
    instance
        .post(versions.as_str(), &session, &stated)
        .await
        .json_with(StatusCode::CREATED);
    let description = format!("/v1/content/{id}/versions/2/description");
    let revised = instance.read(&description, &session).await;
    let maxima: Vec<&Value> = revised["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .rev()
        .take(2)
        .map(|outcome| &outcome["maximum"])
        .collect();
    assert_eq!(maxima, [2.0, 3.0], "Ratios is the second topic to occur");

    let outcomes = read_after(
        (instance, session, credential),
        &test,
        &["A", "A", "B", "A", "A"],
    )
    .await;

    assert_eq!(
        outcomes,
        [
            (json!("Total"), json!(4.0), json!(5.0)),
            (json!("Ratios"), json!(2.0), json!(3.0)),
            (json!("Percentages"), json!(2.0), json!(2.0)),
        ]
    );
}

/// platform/test-assembly#Item without a topic
/// platform/test-assembly#Label missing
#[tokio::test]
async fn the_items_without_a_topic_are_scored_under_the_label_the_assembly_states() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"); 4])).await;
    classify(&instance, &session, &items, &["Ratios"; 3]).await;
    let numbers = [section("Numbers", &items)];
    let refused = assemble(&instance, &session, &assembly(&numbers, "topic", None)).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        refused.json::<Value>()["errors"][0]["field"],
        "/scores_shown/without_topic_label"
    );
    let labelled = assembly(&numbers, "topic", Some("Other"));
    let test = assembled(&instance, &session, &labelled).await;

    let outcomes = read_after(
        (instance, session, credential),
        &test,
        &["A", "B", "A", "A"],
    )
    .await;

    assert_eq!(
        outcomes,
        [
            (json!("Total"), json!(3.0), json!(4.0)),
            (json!("Ratios"), json!(2.0), json!(3.0)),
            (json!("Other"), json!(1.0), json!(1.0)),
        ]
    );
}

/// platform/test-assembly#Section scores shown
/// platform/test-assembly#Pass mark without a label
///
/// The third section is a question set, whose title is its own. Whether the
/// candidate passed has no label, which is their interface's to say.
#[tokio::test]
async fn a_candidate_reads_the_score_of_each_section_by_its_title() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"); 4])).await;
    let set = section("Tes Karakteristik Pribadi", &items[3..]);
    let set = instance
        .post("/v1/question-sets", &session, &set)
        .await
        .json_with(StatusCode::CREATED);
    let sections = [
        section("Tes Wawasan Kebangsaan", &items[..2]),
        section("Tes Intelegensia Umum", &items[2..3]),
        json!({ "question_set": set["id"] }),
    ];
    let mut stated = assembly(&sections, "section", None);
    stated["pass_score"] = json!(3);
    let test = assembled(&instance, &session, &stated).await;

    let outcomes = read_after(
        (instance, session, credential),
        &test,
        &["A", "B", "A", "A"],
    )
    .await;

    assert_eq!(
        outcomes,
        [
            (json!("Total"), json!(3.0), json!(4.0)),
            (Value::Null, json!(true), Value::Null),
            (json!("Tes Wawasan Kebangsaan"), json!(1.0), json!(2.0)),
            (json!("Tes Intelegensia Umum"), json!(1.0), json!(1.0)),
            (json!("Tes Karakteristik Pribadi"), json!(1.0), json!(1.0)),
        ]
    );
}

/// platform/test-assembly#More topics than candidates read
///
/// And of more sections, each of them with the total.
#[tokio::test]
async fn a_test_of_more_scores_than_candidates_read_is_refused() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"); 21])).await;
    let topics: Vec<String> = (1..=21).map(|number| format!("Topic {number}")).collect();
    let topics: Vec<&str> = topics.iter().map(String::as_str).collect();
    classify(&instance, &session, &items, &topics).await;
    // The total is one of the 20 outcomes too.
    let of_topics = |count| assembly(&[section("Numbers", &items[..count])], "topic", None);
    let of_sections = |count| {
        let sections = items[..count]
            .iter()
            .map(|item| section("Number", slice::from_ref(item)));
        assembly(&sections.collect::<Vec<_>>(), "section", None)
    };
    for allowed in [of_topics(19), of_sections(19)] {
        assembled(&instance, &session, &allowed).await;
    }

    let mut with_pass_mark = of_sections(19);
    with_pass_mark["pass_score"] = json!(10);
    with_pass_mark["pass_label"] = json!("Passed");
    for refused in [
        of_topics(20),
        of_topics(21),
        of_sections(20),
        with_pass_mark,
    ] {
        let refused = assemble(&instance, &session, &refused).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            refused.json::<Value>()["errors"][0]["field"],
            "/scores_shown"
        );
    }
}
