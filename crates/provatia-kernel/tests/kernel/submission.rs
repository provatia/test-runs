//! Submitting an item, directly or through an end-attempt interaction:
//! the refusals its session control causes, adaptive items, and the item
//! and test feedback the submission returns.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::support::documents::{
    ITEM_TYPE, QTI, STIMULUS_TYPE, TEST_TYPE, item, item_of, item_ref, package, stimulus, test,
};
use crate::support::{CandidateAttempt, Checked, attempt_uuid, choice, float, intervene, poll};

/// The declarations of [`planets`]: a choice of planets, whose correct
/// response is Mars, the hint, and the outcomes response processing sets.
const DECLARATIONS: &str = r#"
  <qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="identifier">
    <qti-correct-response><qti-value>Mars</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-response-declaration identifier="HINT" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#;

/// The response processing of [`planets`]: `FEEDBACK` is `right` for Mars
/// alone and `wrong` otherwise, and so is the score 1 or 0.
const RESPONSE_PROCESSING: &str = r#"
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>
        <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>
        <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">right</qti-base-value></qti-set-outcome-value>
      </qti-response-if>
      <qti-response-else>
        <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">wrong</qti-base-value></qti-set-outcome-value>
      </qti-response-else>
    </qti-response-condition>
  </qti-response-processing>"#;

/// The text of the feedback [`planets`] shows for a wrong response.
const WRONG: &str = "Look for the planet the colour of rust.";

/// A choice item of the planets Venus, Mars, and Jupiter, at least
/// `min_choices` of which make a valid response, with a feedback block
/// shown for a wrong response, and a hint end-attempt interaction.
fn planets(min_choices: u32) -> String {
    item_of(
        "planets",
        DECLARATIONS,
        &format!(
            r#"
    <qti-choice-interaction response-identifier="RESPONSE" min-choices="{min_choices}" max-choices="3">
      <qti-prompt>Which planets are rocky?</qti-prompt>
      <qti-simple-choice identifier="Venus">Venus</qti-simple-choice>
      <qti-simple-choice identifier="Mars">Mars</qti-simple-choice>
      <qti-simple-choice identifier="Jupiter">Jupiter</qti-simple-choice>
    </qti-choice-interaction>
    <p><qti-end-attempt-interaction response-identifier="HINT" title="Show a hint"/></p>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="wrong" show-hide="show">
      <qti-content-body><p>{WRONG}</p></qti-content-body>
    </qti-feedback-block>"#
        ),
    )
    .replace(
        "</qti-assessment-item>",
        &format!("{RESPONSE_PROCESSING}\n</qti-assessment-item>"),
    )
}

/// Starts an attempt of the test `test`, whose item reference `I1` names
/// the item `item` at `items/item.xml`, and retrieves the item, which
/// presents it.
async fn presented(test: String, item: String) -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (ITEM_TYPE, "items/item.xml".to_owned(), item),
    ]))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt
}

/// A test of one item reference, `I1`, under the item session control
/// whose attributes are `control`.
fn controlled(control: &str) -> String {
    test(
        "planets",
        &format!(
            "<qti-item-session-control {control}/>{}",
            item_ref("I1", "items/item.xml")
        ),
    )
}

/// Saves `choices` as the response to `I1`, based on `revision`.
async fn choose(attempt: &CandidateAttempt, revision: i64, choices: &[&str]) {
    let responses = json!({ "RESPONSE": { "list": { "identifier": choices } } });
    let saved = attempt
        .save_responses("I1", &format!("save-{revision}"), revision, &responses)
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
}

/// The markup a submission answered with.
fn markup(submitted: &Checked) -> String {
    submitted.json()["markup"]
        .as_str()
        .expect("a submitted item carries its markup")
        .to_owned()
}

/// kernel/candidate-session#Closed item retrieved
#[tokio::test]
async fn the_item_view_states_the_item_session_closed_once_its_last_attempt_ends() {
    let attempt = presented(controlled(r#"max-attempts="1""#), planets(1)).await;
    assert_eq!(attempt.item().await.json()["item_state"], "interacting");
    choose(&attempt, 0, &["Mars"]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert_eq!(attempt.item().await.json()["item_state"], "closed");
}

/// kernel/candidate-session#Item submitted from a tab left behind
#[tokio::test]
async fn an_item_the_candidate_has_left_is_submitted_and_stays_open_for_its_next_attempt() {
    let two_attempts = test(
        "planets",
        &format!(
            r#"<qti-item-session-control max-attempts="2"/>{}{}"#,
            item_ref("I1", "items/item.xml"),
            item_ref("I2", "items/item.xml")
        ),
    );
    let attempt = presented(two_attempts, planets(1)).await;
    choose(&attempt, 0, &["Mars"]).await;
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    for _ in 0..2 {
        let submitted = attempt.submit_as("submission-0001", "I1", 1).await;
        assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
        let submitted = submitted.json();
        assert_eq!(
            (
                &submitted["item"],
                &submitted["item_state"],
                &submitted["revision"],
                &submitted["position"],
            ),
            (&json!("I1"), &json!("interacting"), &json!(2), &json!("I2"))
        );
    }
}

/// kernel/candidate-session#Attempts exhausted
#[tokio::test]
async fn a_second_submission_is_refused_when_one_attempt_is_allowed() {
    let attempt = presented(controlled(r#"max-attempts="1""#), planets(1)).await;
    choose(&attempt, 0, &["Mars"]).await;
    let first = attempt.submit("I1", 1).await;
    assert_eq!(
        (first.status, &first.json()["item_state"]),
        (StatusCode::OK, &json!("closed"))
    );
    let second = attempt.submit("I1", 2).await;
    assert_eq!(
        (second.status, second.code()),
        (StatusCode::CONFLICT, json!("item_not_open"))
    );
}

/// kernel/candidate-session#Constraint violated under validate-responses
#[tokio::test]
async fn a_submission_breaking_min_choices_under_validate_responses_is_refused() {
    let attempt = presented(controlled(r#"validate-responses="true""#), planets(2)).await;
    choose(&attempt, 0, &["Mars"]).await;
    let before = attempt.item().await.json();
    let refused = attempt.submit("I1", 1).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    let after = attempt.item().await.json();
    assert_eq!(
        (&after["revision"], &after["responses"]),
        (&before["revision"], &before["responses"]),
        "the item stays open with its response"
    );
    choose(&attempt, 1, &["Venus", "Mars"]).await;
    assert_eq!(attempt.submit("I1", 2).await.status, StatusCode::OK);
}

/// kernel/candidate-session#Item that may not be skipped submitted without a response
#[tokio::test]
async fn a_submission_of_an_item_that_may_not_be_skipped_without_a_response_names_none() {
    let attempt = presented(controlled(r#"allow-skipping="false""#), planets(0)).await;
    let refused = attempt.submit("I1", 0).await;
    assert_eq!(
        (refused.status, refused.code(), &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_response"),
            &Value::Null
        )
    );
}

/// kernel/candidate-session#Every violated constraint named
#[tokio::test]
async fn a_refused_submission_names_every_constraint_each_response_breaks() {
    let item = item_of(
        "moons",
        r#"
  <qti-response-declaration identifier="MOONS" cardinality="multiple" base-type="identifier"/>
  <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"/>"#,
        r#"
    <qti-choice-interaction response-identifier="MOONS" min-choices="2" max-choices="3">
      <qti-prompt>Which moons orbit Mars?</qti-prompt>
      <qti-simple-choice identifier="Phobos">Phobos</qti-simple-choice>
      <qti-simple-choice identifier="Deimos">Deimos</qti-simple-choice>
      <qti-simple-choice identifier="Io">Io</qti-simple-choice>
    </qti-choice-interaction>
    <p>The larger is <qti-text-entry-interaction response-identifier="NAME" pattern-mask="[A-Z][a-z]+"/>.</p>"#,
    );
    let attempt = presented(controlled(r#"validate-responses="true""#), item).await;
    let responses = json!({
        "MOONS": { "list": { "identifier": ["Phobos"] } },
        "NAME": { "base": { "string": "phobos" } }
    });
    let saved = attempt.save_responses("I1", "save-0", 0, &responses).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let refused = attempt.submit("I1", 1).await;
    assert_eq!(
        (refused.status, refused.code(), &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_response"),
            &json!([
                {
                    "pointer": "/responses/MOONS",
                    "constraint": "min_choices",
                    "detail": "the response to MOONS selects fewer choices than the 2 required"
                },
                {
                    "pointer": "/responses/NAME",
                    "constraint": "pattern_mask",
                    "detail": "the response to NAME does not match its pattern mask"
                }
            ])
        )
    );
}

/// A linear test of the item references `I1`, `I2`, and `I3`, each naming
/// the item at `items/item.xml`, under the item session control whose
/// attributes are `control`, `I1` branching to `I3` once its `SCORE` is at
/// least 1.
fn linear(control: &str) -> String {
    let branching = item_ref("I1", "items/item.xml").replace(
        "/>",
        r#"><qti-branch-rule target="I3">
          <qti-gte>
            <qti-variable identifier="I1.SCORE"/>
            <qti-base-value base-type="float">1</qti-base-value>
          </qti-gte>
        </qti-branch-rule></qti-assessment-item-ref>"#,
    );
    test(
        "planets",
        &format!(
            "<qti-item-session-control {control}/>{branching}{}{}",
            item_ref("I2", "items/item.xml"),
            item_ref("I3", "items/item.xml")
        ),
    )
    .replace(
        r#"navigation-mode="nonlinear""#,
        r#"navigation-mode="linear""#,
    )
}

/// kernel/candidate-session#Moving on submits in a linear part
#[tokio::test]
async fn moving_on_in_a_linear_part_submits_the_item_left_for_its_branch_rule() {
    let attempt = presented(linear(r#"max-attempts="1""#), planets(1)).await;
    choose(&attempt, 0, &["Mars"]).await;
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(
        moved.json()["item"],
        "I3",
        "the branch rule read the score of the submission"
    );
    let submitted = attempt
        .trail(50)
        .await
        .into_iter()
        .any(|entry| entry["kind"] == "item_submitted" && entry["item"] == "I1");
    assert!(submitted, "the item left was submitted");
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await
        .json();
    let left = result["items"]
        .as_array()
        .expect("the result lists its items")
        .iter()
        .find(|item| item["key"] == "I1")
        .expect("the result holds I1");
    assert_eq!(left["outcomes"]["SCORE"], float(1.0), "{result}");
}

/// kernel/attempts#Item submitted by a move
///
/// A hint asked for in between that counts no attempt submits nothing
/// (interpretation INT-028), so the move still does.
#[tokio::test]
async fn a_move_on_in_a_linear_part_records_the_submission_at_the_next_revision() {
    let uncounted = planets(1).replace(
        r#"title="Show a hint""#,
        r#"title="Show a hint" count-attempt="false""#,
    );
    let attempt = presented(linear(r#"max-attempts="1""#), uncounted).await;
    choose(&attempt, 0, &["Mars"]).await;
    let hinted = attempt.submit_through("I1", 1, "HINT").await;
    assert_eq!(hinted.status, StatusCode::OK, "{}", hinted.text());
    let moved = attempt.move_from("I1", "next").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());

    let actions: Vec<(String, Option<String>, Option<i64>)> = attempt
        .trail(50)
        .await
        .iter()
        .map(|entry| {
            (
                entry["kind"]
                    .as_str()
                    .expect("an entry has a kind")
                    .to_owned(),
                entry["item"].as_str().map(str::to_owned),
                entry["revision"].as_i64(),
            )
        })
        .collect();
    assert_eq!(
        actions[1..5],
        [
            ("response_saved".to_owned(), Some("I1".to_owned()), Some(1)),
            ("item_submitted".to_owned(), Some("I1".to_owned()), Some(2)),
            ("item_submitted".to_owned(), Some("I1".to_owned()), Some(3)),
            ("navigated".to_owned(), Some("I3".to_owned()), None),
        ]
    );
}

/// A move on in a linear part with individual submission is refused as the
/// submission it makes would be, naming the constraint the response breaks,
/// and the item says from the start that no response breaks one.
///
/// kernel/candidate-session#Item whose constraints ask for a response
#[tokio::test]
async fn a_move_on_whose_submission_breaks_min_choices_names_the_constraint() {
    let attempt = presented(linear(r#"validate-responses="true""#), planets(2)).await;
    let needs_response = async |attempt: &CandidateAttempt| {
        attempt.item().await.json()["moves"]["next_needs_response"].take()
    };
    assert_eq!(needs_response(&attempt).await, true);
    for (control, least) in [(r#"validate-responses="true""#, 0), ("", 2)] {
        let free = presented(linear(control), planets(least)).await;
        assert_eq!(
            needs_response(&free).await,
            false,
            "{control:?} with {least} choices at least"
        );
    }
    choose(&attempt, 0, &["Mars"]).await;
    let refused = attempt.move_from("I1", "next").await;
    assert_eq!(
        (refused.status, refused.code(), &refused.json()["errors"]),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("invalid_response"),
            &json!([{
                "pointer": "/responses/RESPONSE",
                "constraint": "min_choices",
                "detail": "the response to RESPONSE selects fewer choices than the 2 required"
            }])
        )
    );
    assert_eq!(attempt.item().await.json()["item"], "I1");
}

/// kernel/candidate-session#Submission computes outcomes
/// kernel/candidate-session#Further attempt allowed
#[tokio::test]
async fn a_wrong_first_response_of_two_attempts_returns_its_feedback_and_leaves_the_item_open() {
    let attempt = presented(controlled(r#"max-attempts="2""#), planets(1)).await;
    choose(&attempt, 0, &["Jupiter"]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert_eq!(
        (
            &submitted.json()["item_state"],
            &submitted.json()["revision"]
        ),
        (&json!("interacting"), &json!(2))
    );
    assert!(markup(&submitted).contains(WRONG), "{}", markup(&submitted));
    let view = attempt.item().await.json();
    assert!(
        view["markup"].as_str().expect("markup").contains(WRONG),
        "the item view shows the feedback too"
    );
}

/// kernel/candidate-session#Submissions left
#[tokio::test]
async fn the_item_view_and_the_result_count_each_attempt_at_an_item() {
    let control = r#"max-attempts="2" show-feedback="true""#;
    let attempt = presented(controlled(control), planets(1)).await;
    let left = async || attempt.item().await.json()["submissions_left"].clone();
    let mut stated = vec![left().await];
    for (revision, planet) in [(0, "Jupiter"), (2, "Mars")] {
        choose(&attempt, revision, &[planet]).await;
        let submitted = attempt.submit("I1", revision + 1).await;
        assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
        stated.push(left().await);
    }
    assert_eq!(stated, [json!(2), json!(1), json!(0)]);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let path = format!("/v1/attempts/{}/result", attempt.id);
    let result = attempt.tenant.client.get(&path).await.json();
    assert_eq!(result["items"][0]["num_attempts"], 2, "{result}");
}

/// kernel/candidate-session#Submission that would show nothing
#[tokio::test]
async fn the_item_view_says_that_the_last_attempt_would_show_nothing_and_counts_none() {
    let attempt = presented(controlled(r#"max-attempts="2""#), planets(1)).await;
    let stated = async || {
        let view = attempt.item().await.json();
        (
            view["submission_shows"].clone(),
            view["submissions_left"].clone(),
        )
    };
    assert_eq!(stated().await, (json!(true), json!(2)));
    choose(&attempt, 0, &["Jupiter"]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert_eq!(stated().await, (json!(false), Value::Null));
}

/// kernel/candidate-session#Last attempt with feedback enabled
#[tokio::test]
async fn the_last_attempt_returns_feedback_where_show_feedback_is_true() {
    let attempt = presented(controlled(r#"show-feedback="true""#), planets(1)).await;
    choose(&attempt, 0, &["Jupiter"]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.json()["item_state"], "closed");
    assert!(markup(&submitted).contains(WRONG), "{}", markup(&submitted));
}

/// kernel/candidate-session#Last attempt with feedback not declared
#[tokio::test]
async fn the_last_attempt_returns_no_feedback_where_show_feedback_is_not_declared() {
    let attempt = presented(controlled(r#"max-attempts="1""#), planets(1)).await;
    choose(&attempt, 0, &["Jupiter"]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.json()["item_state"], "closed");
    assert!(
        !markup(&submitted).contains(WRONG),
        "{}",
        markup(&submitted)
    );
    let view = attempt.item().await.json();
    assert!(!view["markup"].as_str().expect("markup").contains(WRONG));
}

/// The PNP document of a candidate who is given the signed cards.
const SIGNED: &str = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">
  <activate-at-initialization-set><sign-language/></activate-at-initialization-set>
</access-for-all-pnp>"#;

/// A test of two items that may not be reviewed: `I1`, a choice item of
/// labelled choices, which presents a stimulus, each with a signed card; and
/// `I2`, a portable custom interaction.
fn not_reviewable() -> Vec<(String, Vec<u8>)> {
    let signed = |content: String, body: &str| {
        content
            .replacen("<p>", r#"<p data-catalog-idref="signed">"#, 1)
            .replace(
                body,
                &format!(
                    r#"{body}<qti-catalog-info><qti-catalog id="signed"><qti-card support="sign-language"><qti-html-content>Signed.</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"#
                ),
            )
    };
    let labelled = item("planets", "Planets", Some("../stimuli/passage.xml")).replace(
        "<qti-choice-interaction ",
        r#"<p>Read the passage.</p><qti-choice-interaction class="qti-labels-upper-alpha" "#,
    );
    let note = item_of(
        "note",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>"#,
        r#"<qti-portable-custom-interaction response-identifier="RESPONSE" custom-interaction-type-identifier="urn:fdc:example.org:pci:note" module="note">
    <qti-interaction-modules><qti-interaction-module id="note" primary-path="modules/note"/></qti-interaction-modules>
    <qti-interaction-markup><div/></qti-interaction-markup>
  </qti-portable-custom-interaction>"#,
    );
    package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test(
                "planets",
                &format!(
                    r#"<qti-item-session-control allow-review="false" show-feedback="true"/>{}{}"#,
                    item_ref("I1", "items/planets.xml"),
                    item_ref("I2", "items/note.xml")
                ),
            ),
        ),
        (
            ITEM_TYPE,
            "items/planets.xml".to_owned(),
            signed(labelled, "</qti-item-body>"),
        ),
        (ITEM_TYPE, "items/note.xml".to_owned(), note),
        (
            STIMULUS_TYPE,
            "stimuli/passage.xml".to_owned(),
            signed(stimulus("passage", "Mars"), "</qti-stimulus-body>"),
        ),
        (
            "webcontent",
            "modules/note.js".to_owned(),
            "define([], function () { return {}; });".to_owned(),
        ),
    ])
}

/// kernel/candidate-session#Last attempt at an item that may not be reviewed
#[tokio::test]
async fn an_item_that_may_not_be_reviewed_comes_without_its_content_and_responses_once_submitted() {
    let attempt =
        CandidateAttempt::start_of_package_with_pnp_document(&not_reviewable(), SIGNED).await;
    let count = |view: &Value, member: &str| view[member].as_array().map(Vec::len);
    let view = attempt.item().await.json();
    assert!(view["markup"].is_string(), "{view}");
    assert_eq!(
        (count(&view, "stimuli"), count(&view, "catalog_cards")),
        (Some(1), Some(2)),
        "{view}"
    );
    let saved = attempt.save("I1", "save-1", 0, "ChoiceB").await.json();
    assert_eq!(
        (&saved["responses"], &saved["chosen_labels"]),
        (&choice("ChoiceB"), &json!(["B"]))
    );

    let submitted = attempt.submit_as("submit-1", "I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    let again = attempt.submit_as("submit-1", "I1", 1).await;
    let saved_again = attempt.save("I1", "save-1", 0, "ChoiceB").await;
    for answer in [&submitted, &again, &saved_again] {
        let answer = answer.json();
        assert_eq!(answer["responses"], json!({}), "{answer}");
        assert_eq!(answer.get("markup"), None, "{answer}");
        assert_eq!(answer.get("chosen_labels"), None, "{answer}");
    }

    let note = attempt.move_from("I1", "next").await.json();
    assert_eq!(
        count(&note, "portable_custom_interactions"),
        Some(1),
        "{note}"
    );
    let state = json!({ "RESPONSE": "typed" });
    let response = json!({ "RESPONSE": { "base": { "string": "Mars" } } });
    let saved = attempt
        .save_with_states("I2", ("save-2", 0), &response, &state)
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
    let submitted = attempt.submit("I2", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());

    let note = attempt.item().await.json();
    let first = attempt.move_from("I2", "previous").await.json();
    for (view, item) in [(note, "I2"), (first, "I1")] {
        assert_eq!(
            (&view["item"], &view["item_state"]),
            (&json!(item), &json!("closed")),
            "{view}"
        );
        assert_eq!(view["moves"]["answered"], json!(["I1", "I2"]), "{view}");
        assert_eq!(view["moves"]["chosen_labels"], json!({}), "{view}");
        assert_eq!(view["responses"], json!({}), "{view}");
        assert_eq!(view.get("markup"), None, "{view}");
        for member in ["stimuli", "catalog_cards", "portable_custom_interactions"] {
            assert_eq!(view[member], json!([]), "{view}");
        }
    }
}

/// kernel/candidate-session#Adaptive item
#[tokio::test]
async fn an_adaptive_item_left_incomplete_stays_open_with_its_feedback() {
    let adaptive = planets(1)
        .replace(r#"title="Planets""#, r#"title="Planets" adaptive="true""#)
        .replace(
            r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">right</qti-base-value></qti-set-outcome-value>"#,
            r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">right</qti-base-value></qti-set-outcome-value>
        <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>"#,
        );
    let attempt = presented(controlled(r#"max-attempts="1""#), adaptive).await;
    choose(&attempt, 0, &["Jupiter"]).await;
    let incomplete = attempt.submit("I1", 1).await;
    assert_eq!(incomplete.json()["item_state"], "interacting");
    assert!(
        markup(&incomplete).contains(WRONG),
        "{}",
        markup(&incomplete)
    );
    choose(&attempt, 2, &["Mars"]).await;
    let completed = attempt.submit("I1", 3).await;
    assert_eq!(completed.json()["item_state"], "closed");
}

/// kernel/candidate-session#Last attempt at an adaptive item
#[tokio::test]
async fn the_last_attempt_at_an_adaptive_item_returns_its_feedback_without_show_feedback() {
    let adaptive = planets(1)
        .replace(r#"title="Planets""#, r#"title="Planets" adaptive="true""#)
        .replace(
            r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">wrong</qti-base-value></qti-set-outcome-value>"#,
            r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">wrong</qti-base-value></qti-set-outcome-value>
        <qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>"#,
        );
    let attempt = presented(controlled(r#"max-attempts="1""#), adaptive).await;
    choose(&attempt, 0, &["Jupiter"]).await;
    let completed = attempt.submit("I1", 1).await;
    assert_eq!(completed.json()["item_state"], "closed");
    assert!(markup(&completed).contains(WRONG), "{}", markup(&completed));
}

/// kernel/candidate-session#End-attempt interaction
#[tokio::test]
async fn an_end_attempt_interaction_submits_the_item() {
    let attempt = presented(controlled(r#"max-attempts="1""#), planets(1)).await;
    let refused = attempt.submit_through("I1", 0, "RESPONSE").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], "interaction");
    let ended = attempt.submit_through("I1", 0, "HINT").await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.text());
    assert_eq!(
        (
            &ended.json()["item_state"],
            &ended.json()["responses"]["HINT"]
        ),
        (&json!("closed"), &json!({ "base": { "boolean": true } }))
    );
}

/// kernel/candidate-session#Answer to a submission lost
/// kernel/candidate-session#Submission that never arrived
/// kernel/candidate-session#Submission sent again once the attempt ended
#[tokio::test]
async fn a_submission_sent_again_is_answered_with_the_item_and_not_made_again() {
    let attempt = presented(controlled(r#"max-attempts="0""#), planets(1)).await;
    choose(&attempt, 0, &["Mars"]).await;
    let stale = attempt.submit_as("submission-1", "I1", 0).await;
    assert_eq!(
        (stale.status, stale.code()),
        (StatusCode::CONFLICT, json!("stale_revision"))
    );
    let submitted = attempt.submit_as("submission-1", "I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    choose(&attempt, 2, &["Jupiter"]).await;
    let again = async || attempt.submit_as("submission-1", "I1", 1).await;
    let answered = again().await;
    assert_eq!(answered.status, StatusCode::OK, "{}", answered.text());
    let answered = answered.json();
    assert_eq!(
        (&answered["revision"], &answered["responses"]["RESPONSE"]),
        (&json!(3), &json!({ "list": { "identifier": ["Jupiter"] } }))
    );
    let client = &attempt.tenant.client;
    for (intervention, code) in [
        ("suspension", "attempt_suspended"),
        ("termination", "attempt_not_in_progress"),
    ] {
        let intervened = intervene(client, &attempt.id, intervention, None).await;
        assert_eq!(intervened.status, StatusCode::OK, "{}", intervened.text());
        let refused = again().await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!(code)),
            "after the {intervention}"
        );
    }
}

/// kernel/candidate-session#One item of a part that submits its items together
#[tokio::test]
async fn an_item_of_a_part_submitted_together_is_not_submitted_alone() {
    let simultaneous = controlled(r#"max-attempts="1""#).replace(
        r#"submission-mode="individual""#,
        r#"submission-mode="simultaneous""#,
    );
    let attempt = presented(simultaneous, planets(1)).await;
    let refused = attempt.submit("I1", 0).await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("simultaneous_submission"))
    );
}

/// kernel/candidate-session#Item of a part that submits simultaneously
#[tokio::test]
async fn the_item_view_states_the_submission_mode_of_its_test_part() {
    let explained = controlled(r#"show-feedback="true""#);
    let individual = presented(explained.clone(), planets(1)).await;
    let view = individual.item().await.json();
    assert_eq!(view["submission_mode"], json!("individual"));
    assert_eq!(view["submission_shows"], json!(true));
    let simultaneous = explained.replace(
        r#"submission-mode="individual""#,
        r#"submission-mode="simultaneous""#,
    );
    let together = presented(simultaneous, planets(1)).await;
    let view = together.item().await.json();
    assert_eq!(view["submission_mode"], json!("simultaneous"));
    assert_eq!(view["submission_shows"], json!(false));
}

/// kernel/candidate-session#Test feedback during the test
#[tokio::test]
async fn a_submission_returns_the_test_feedback_with_access_during_it_makes_visible() {
    let feedback = test("planets", &item_ref("I1", "items/item.xml"))
        .replace(
            "<qti-test-part ",
            r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>
  <qti-test-part "#,
        )
        .replace(
            "</qti-test-part>",
            r#"<qti-test-feedback access="during" outcome-identifier="LEVEL" show-hide="show" identifier="high">
      <qti-content-body><p>You have passed the threshold.</p></qti-content-body>
    </qti-test-feedback>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value>
    <qti-outcome-condition>
      <qti-outcome-if>
        <qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-gte>
        <qti-set-outcome-value identifier="LEVEL"><qti-base-value base-type="identifier">high</qti-base-value></qti-set-outcome-value>
      </qti-outcome-if>
    </qti-outcome-condition>
  </qti-outcome-processing>"#,
        );
    let attempt = presented(feedback, planets(1)).await;
    assert_eq!(attempt.item().await.json()["test_feedback"], json!([]));
    choose(&attempt, 0, &["Mars"]).await;
    let submitted = attempt.submit("I1", 1).await.json();
    let shown = submitted["test_feedback"]
        .as_array()
        .expect("a submission lists the test feedback");
    assert_eq!(shown.len(), 1, "{submitted}");
    assert!(
        shown[0]
            .as_str()
            .expect("a test feedback is markup")
            .contains("You have passed the threshold."),
        "{submitted}"
    );
}

/// kernel/candidate-session#Test feedback at the end of a test part
#[tokio::test]
async fn the_feedback_for_the_end_of_a_test_part_is_shown_until_the_candidate_goes_on() {
    let part = |number: u8, items: &[&str]| {
        let items: String = items
            .iter()
            .map(|reference| item_ref(reference, "items/item.xml"))
            .collect();
        format!(
            r#"<qti-test-part identifier="P{number}" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S{number}" title="Part {number}" visible="true">{items}</qti-assessment-section>
    <qti-test-feedback access="atEnd" outcome-identifier="MISSED" show-hide="hide" identifier="P{number}">
      <qti-content-body><p>Part {number} complete</p></qti-content-body>
    </qti-test-feedback>
  </qti-test-part>"#
        )
    };
    let test = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="MISSED" cardinality="multiple" base-type="identifier"/>
  {}{}{}
</qti-assessment-test>"#,
        part(1, &["I1"]),
        part(2, &["I2", "I3"]),
        part(3, &["I4"]),
    );
    // The parts whose feedback `answer` carries.
    let told = |answer: &Value| -> String {
        let feedback = answer["test_feedback"]
            .as_array()
            .unwrap_or_else(|| panic!("no test feedback is listed: {answer}"));
        let markup = json!(feedback).to_string();
        ["1", "2", "3"]
            .into_iter()
            .filter(|part| markup.contains(&format!("Part {part} complete")))
            .collect()
    };
    let attempt = presented(test, planets(1)).await;
    assert_eq!(told(&attempt.item().await.json()), "");
    let second = attempt.move_from("I1", "end_test_part").await.json();
    assert_eq!((&second["item"], told(&second)), (&json!("I2"), "1".into()));
    assert_eq!(told(&attempt.item().await.json()), "1", "read again");
    assert_eq!(told(&attempt.submit("I2", 0).await.json()), "1");
    for (item, to) in [("I2", "next"), ("I3", "previous")] {
        let moved = attempt.move_from(item, to).await.json();
        assert_eq!(told(&moved), "", "{to} of {item}");
    }
    let third = attempt.move_from("I2", "end_test_part").await.json();
    assert_eq!((&third["item"], told(&third)), (&json!("I4"), "2".into()));
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    assert_eq!(told(&attempt.review().await), "123");
}

/// kernel/candidate-session#Item closed before it was answered
#[tokio::test]
async fn an_item_whose_time_is_up_unanswered_is_left_without_an_answer() {
    let test = linear(r#"allow-skipping="false""#).replacen(
        "</qti-branch-rule></qti-assessment-item-ref>",
        r#"</qti-branch-rule><qti-time-limits max-time="1"/></qti-assessment-item-ref>"#,
        1,
    );
    let attempt = presented(test, planets(0)).await;
    // A request would apply the limit itself: only the stored attempt shows
    // that the kernel moved on without one.
    let moved: (Option<i32>, String) = poll(
        async || {
            sqlx::query_as("SELECT position, position_change FROM attempts WHERE attempt_id = $1")
                .bind(attempt_uuid(&attempt.id))
                .fetch_one(&attempt.tenant.database())
                .await
                .expect("the attempt is read")
        },
        |(position, _): &(Option<i32>, String)| *position != Some(0),
    )
    .await;
    assert_eq!(moved, (Some(1), "time_limit_elapsed".to_owned()), "at I2");
}
