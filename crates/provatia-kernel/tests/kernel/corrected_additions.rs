//! Questions to which a correction adds a part, or from which it takes one:
//! what of them is listed, and who is shown the part once the delivery is
//! rescored.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::corrected_parts::corrected_of;
use crate::corrected_passages::{passage, rescore, rescore_once, started_of};
use crate::rescoring::reader;
use crate::review::items;
use crate::support::documents::{ITEM_TYPE, STIMULUS_TYPE, TEST_TYPE, item, package, test};
use crate::support::{CandidateAttempt, TenantClient};

/// The question of each part, named for it: what stands in the document with
/// the part alone, and what the list says of it.
const PARTS: [(&str, &str, &[&str]); 6] = [
    ("passage", "two moons", &["text"]),
    ("picture", "<img", &["text", "files"]),
    ("sound", "<audio", &["text", "files"]),
    ("option", "Pluto", &["text"]),
    ("why", "Iron rusts.", &["explanation"]),
    ("guide", "One point.", &["guide"]),
];

/// What a candidate is shown as they answer.
const ASKED: [&str; 4] = ["passage", "picture", "sound", "option"];

/// The question `name`, with its part or without it.
fn question(name: &str, is_whole: bool) -> String {
    let (place, part) = match name {
        "picture" => (
            "<qti-item-body>",
            r#"<p><img src="mars.svg" alt="Mars"/></p>"#,
        ),
        "sound" => (
            "<qti-item-body>",
            r#"<audio src="mars.mp3" controls="controls"/>"#,
        ),
        "option" => (
            ">Mars</qti-simple-choice>",
            r#"<qti-simple-choice identifier="ChoiceC">Pluto</qti-simple-choice>"#,
        ),
        "why" => (
            r#"match_correct.xml"/>"#,
            r#"<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="shown" show-hide="show"><qti-content-body>Iron rusts.</qti-content-body></qti-modal-feedback>"#,
        ),
        "guide" => (
            "<qti-item-body>",
            r#"<qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>One point.</p></qti-content-body></qti-rubric-block>"#,
        ),
        _ => ("", ""),
    };
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let feedback = r#"<qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"><qti-default-value><qti-value>shown</qti-value></qti-default-value></qti-outcome-declaration>"#;
    let about = (name == "passage" && is_whole).then_some("p.xml");
    let document = item(name, name, about).replace(score, &format!("{feedback}{score}"));
    if part.is_empty() || !is_whole {
        return document;
    }
    assert_eq!(document.matches(place).count(), 1, "{name}");
    document.replace(place, &format!("{place}{part}"))
}

/// The package of a test of the questions of [`PARTS`], with their parts or
/// without them.
fn questions(is_whole: bool) -> Vec<(String, Vec<u8>)> {
    let references = PARTS.map(|(name, ..)| {
        format!(
            r#"<qti-assessment-item-ref identifier="{name}" href="{name}.xml"><qti-item-session-control show-feedback="true"/></qti-assessment-item-ref>"#
        )
    });
    let whole = test("planets", &references.concat());
    let mut resources = vec![(TEST_TYPE, "test.xml".to_owned(), whole)];
    resources.extend(PARTS.map(|(name, ..)| {
        let document = question(name, is_whole);
        (ITEM_TYPE, format!("{name}.xml"), document)
    }));
    if is_whole {
        let picture = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#;
        resources.extend([
            (STIMULUS_TYPE, "p.xml".to_owned(), passage("two moons")),
            ("webcontent", "mars.svg".to_owned(), picture.to_owned()),
            ("webcontent", "mars.mp3".to_owned(), "a sound".to_owned()),
        ]);
    }
    package(&resources)
}

/// The names of the parts that `shown`, the six questions in their order, hold.
fn held(shown: &[Value]) -> Vec<&'static str> {
    assert_eq!(shown.len(), PARTS.len());
    let parts = PARTS.iter().zip(shown);
    parts
        .filter(|((_, words, _), shown)| shown.to_string().contains(words))
        .map(|((name, ..), _)| *name)
        .collect()
}

/// The parts that `attempt` is shown as it goes through the questions, which
/// ends it.
async fn taken(attempt: &CandidateAttempt) -> Vec<&'static str> {
    let mut shown = Vec::new();
    for (name, ..) in PARTS {
        shown.push(attempt.view().await);
        attempt.move_from(name, "next").await;
    }
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    held(&shown)
}

/// The parts that the review of `attempt` and a scorer's view of it hold.
async fn reviewed(attempt: &CandidateAttempt, reader: &TenantClient) -> [Vec<&'static str>; 2] {
    let mut viewed = Vec::new();
    for (name, ..) in PARTS {
        let path = format!(
            "/v1/attempts/{}/result/items/{name}?view=scorer",
            attempt.id
        );
        let view = reader.get(&path).await;
        assert_eq!(view.status, StatusCode::OK, "{}", view.text());
        viewed.push(view.json());
    }
    [held(items(&attempt.review().await)), held(&viewed)]
}

/// What the list says that each question changes, and which version it is again.
async fn listed(attempt: &CandidateAttempt) -> Vec<(Value, Value)> {
    let rows = corrected_of(attempt, &attempt.delivery).await;
    let of_question = |name: &str| {
        let row = rows.iter().find(|row| row["title"] == name);
        let row = row.unwrap_or_else(|| panic!("{name} is not listed: {rows:?}"));
        (row["changes"].clone(), row["restored_version"].clone())
    };
    PARTS.map(|(name, ..)| of_question(name)).into()
}

/// kernel/results#Part added and taken out again
#[tokio::test]
async fn a_part_added_or_taken_out_reaches_whoever_starts_later_and_explains_every_score() {
    let (first, import) = started_of(&questions(false)).await;
    first.set_review_policy("responses_and_solutions").await;
    let client = &first.tenant.client;
    let reader = reader(&first).await;
    let begun = first.start_for("begun").await;
    assert_eq!(taken(&first).await, [""; 0]);
    let changes =
        |restored: Option<u32>| PARTS.map(|(_, _, parts)| (json!(parts), json!(restored)));

    let added = client.import(&questions(true)).await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text());
    assert_eq!(listed(&first).await, changes(None));
    let stored = import["items"].as_array().expect("the items");
    let about = stored.iter().find(|item| item["path"] == "passage.xml");
    let about = &about.expect("the question about the passage")["id"];
    let alone = json!({ "item": about, "version": 2 });
    let refused = rescore(&first, &alone).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    rescore_once(&first, &json!({ "test_version": 2 }), 1).await;
    let later = first.start_for("later").await;
    assert_eq!(taken(&later).await, ASKED);
    assert_eq!(taken(&begun).await, [""; 0]);
    for attempt in [&first, &begun] {
        let read = reviewed(attempt, &reader).await;
        assert_eq!(read, [vec!["why"], vec!["why", "guide"]]);
    }

    let taken_out = client.import(&questions(false)).await;
    assert_eq!(
        taken_out.status,
        StatusCode::CREATED,
        "{}",
        taken_out.text()
    );
    assert_eq!(listed(&first).await, changes(Some(1)));
    rescore_once(&first, &json!({ "test_version": 3 }), 2).await;
    let last = first.start_for("last").await;
    assert_eq!(taken(&last).await, [""; 0]);
    assert_eq!(reviewed(&first, &reader).await, [[""; 0]; 2]);
    assert_eq!(reviewed(&later, &reader).await, [ASKED, ASKED]);
}
