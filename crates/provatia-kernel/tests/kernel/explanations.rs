//! What explains the scoring of an item once a rescoring has put another
//! version of it in place.

use reqwest::StatusCode;
use serde_json::Value;

use crate::annulment::annulled;
use crate::rescoring::{answered, reader, red_planet, rescore_accepted, rescored, revise_item_of};
use crate::review::{
    EXPLANATION, explained, explained_and_ended, explained_attempt, items, markup,
};
use crate::support::{CandidateAttempt, TenantClient, image_source};

/// The explanation that a version of [`explained`] corrects.
const CORRECTED: &str = "Mars is red since iron rusts.";

/// [`explained`] with [`CORRECTED`] as its explanation.
fn corrected() -> String {
    explained().replace(EXPLANATION, CORRECTED)
}

/// [`corrected`] with another prompt, another value of `FEEDBACK` that shows
/// its explanation, and, so that it can be annulled, a score.
fn reworded() -> String {
    let feedback = r#"<qti-outcome-declaration identifier="FEEDBACK""#;
    let score = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>"#;
    let rule = r#"<qti-set-outcome-value identifier="FEEDBACK">"#;
    let point = r#"<qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>"#;
    corrected()
        .replace("known as", "called")
        .replace(r#"identifier="EXPLANATION""#, r#"identifier="CORRECTED""#)
        .replace(">EXPLANATION<", ">CORRECTED<")
        .replace(feedback, &format!("{score}{feedback}"))
        .replace(rule, &format!("{point}{rule}"))
}

/// Rescores the delivery of `attempt` with `document` as the next version of
/// its item `reference`, stored at `path`, for the `count`th time; returns the
/// item.
async fn rescore_with(
    attempt: &CandidateAttempt,
    reader: &TenantClient,
    (reference, path, document): (&str, &str, &str),
    count: usize,
) -> String {
    let (item, version) = revise_item_of(reference, attempt, reader, path, document).await;
    rescore_accepted(attempt, &item, version).await;
    rescored(reader, count).await;
    item
}

/// Which of `words` the markup of each item of `review` holds.
fn holding<const N: usize>(review: &Value, words: [&str; N]) -> Vec<[bool; N]> {
    let reviewed = items(review).iter();
    reviewed
        .map(|item| words.map(|words| markup(item).contains(words)))
        .collect()
}

/// kernel/results#Explanation corrected with the key
#[tokio::test]
async fn a_rescored_question_is_explained_by_the_version_that_scored_it() {
    let attempt = explained_and_ended(true, "responses_and_solutions").await;
    let reader = reader(&attempt).await;
    let words = ["known as", "called", EXPLANATION, CORRECTED];

    let document = reworded();
    let revised = ("P1I1", "items/reworded.xml", document.as_str());
    let item = rescore_with(&attempt, &reader, revised, 1).await;
    let review = attempt.review().await;
    assert_eq!(
        holding(&review, words),
        [[true, false, false, true]; 2],
        "{review}"
    );

    annulled(&attempt, &reader, &item, 2).await;
    let review = attempt.review().await;
    assert_eq!(
        holding(&review, words),
        [[true, false, false, false]; 2],
        "{review}"
    );
}

/// kernel/results#Rescored back to the version delivered
#[tokio::test]
async fn an_item_that_the_version_delivered_scores_again_is_shown_as_before() {
    let attempt = explained_and_ended(true, "responses_and_solutions").await;
    let reader = reader(&attempt).await;
    let path = format!("/v1/attempts/{}/result/items/P1I1?view=scorer", attempt.id);
    let shown = async || {
        let viewed = reader.get(&path).await.json();
        let review = attempt.review().await;
        (
            markup(&items(&review)[0]).to_owned(),
            markup(&viewed).to_owned(),
        )
    };
    let before = shown().await;

    let document = corrected().replace("known as", "called");
    let revised = ("P1I1", "items/reworded.xml", document.as_str());
    let item = rescore_with(&attempt, &reader, revised, 1).await;
    let between = shown().await;
    assert!(
        before.0 != between.0 && before.1 != between.1,
        "{between:?}"
    );

    rescore_accepted(&attempt, &item, 1).await;
    rescored(&reader, 2).await;
    assert_eq!(shown().await, before);
}

/// kernel/results#Guide for scorers corrected
#[tokio::test]
async fn a_scorer_reads_the_guide_of_the_version_that_scored() {
    let attempt = answered(Some("ChoiceB")).await;
    let reader = reader(&attempt).await;
    let guide = r#"<qti-item-body><qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>No point for Venus.</p><img src="../../images/mars.png" alt="Mars"/></qti-content-body></qti-rubric-block>"#;
    let document = red_planet("ChoiceA")
        .replace("known as", "called")
        .replace("../images/", "../../images/")
        .replace("../styles/", "../../styles/")
        .replacen("<qti-item-body>", guide, 1);
    let revised = ("I1", "items/corrected/item-1.xml", document.as_str());
    rescore_with(&attempt, &reader, revised, 1).await;

    let read = async |view: &str| {
        let path = format!("/v1/attempts/{}/result/items/I1?view={view}", attempt.id);
        let viewed = reader.get(&path).await;
        assert_eq!(viewed.status, StatusCode::OK, "{}", viewed.text());
        let viewed = viewed.json();
        viewed["markup"].as_str().expect("XML").to_owned()
    };
    let words = [
        "known as",
        "called",
        "No point for Venus.",
        "<qti-value>ChoiceA<",
    ];
    let scorer = read("scorer").await;
    let candidate = read("candidate").await;
    assert_eq!(
        [&scorer, &candidate].map(|markup| words.map(|words| markup.contains(words))),
        [[true, false, true, true], [true, false, false, false]],
        "{scorer}\n{candidate}"
    );
    let (_, guide) = scorer.split_once("No point for Venus.").expect("the guide");
    let picture = attempt.tenant.client.api.load(image_source(guide)).await;
    assert_eq!(picture.status, StatusCode::OK, "{guide}");
}

/// kernel/results#Explanation read in the middle of an attempt
#[tokio::test]
async fn an_attempt_under_way_is_explained_by_the_version_delivered_until_it_ends() {
    let control = r#"max-attempts="1" show-feedback="true""#;
    let attempt = explained_attempt(1, "individual", control).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let saved = attempt.save("P1I1", "save-1", 0, "ChoiceB").await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let reader = reader(&attempt).await;
    let document = corrected();
    let revised = ("P1I1", "items/corrected.xml", document.as_str());
    rescore_with(&attempt, &reader, revised, 1).await;

    let submitted = attempt.submit("P1I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert_eq!(
        [EXPLANATION, CORRECTED].map(|words| submitted.text().contains(words)),
        [true, false],
        "{}",
        submitted.text()
    );

    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses_and_solutions").await;
    let review = attempt.review().await;
    assert_eq!(
        holding(&review, [EXPLANATION, CORRECTED]),
        [[false, true]],
        "{review}"
    );
}
