//! The review of a completed attempt: what its review policy, its own or
//! its delivery's, shows, bounded by each item's session control, and the
//! end-of-test feedback; and the explanation of each question, which no
//! response during the attempt carries.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::annulment::{annulled, item_at};
use crate::rescoring::reader;
use crate::results::supply;
use crate::support::documents::{
    ESSAY, ITEM_TYPE, QTI, TEST_TYPE, first_asking_nothing, item_of, item_ref, notes, package,
    processed_item_of, test,
};
use crate::support::{CandidateAttempt, Checked, attempt_uuid, choice, float};

/// The text of the feedback block shown for a right response.
const RIGHT: &str = "Mars is the red planet.";
/// The text of the feedback block shown for a wrong response.
const WRONG: &str = "Think of the colour of rust.";
/// The text of the test feedback shown at the end of the test.
const DONE: &str = "You have finished the test.";

/// A choice item of Venus and Mars, `ChoiceA` and `ChoiceB`, whose correct
/// response is Mars: response processing scores it 1 and sets `FEEDBACK`
/// to `right` for Mars, and to `wrong` otherwise, which feedback blocks
/// show. An adaptive item is completed by the right response only.
fn planets(adaptive: bool) -> String {
    let completed = if adaptive {
        r#"<qti-set-outcome-value identifier="completionStatus"><qti-base-value base-type="identifier">completed</qti-base-value></qti-set-outcome-value>"#
    } else {
        ""
    };
    item_of(
        "planets",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceB</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#,
        &format!(
            r#"
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is known as the red planet?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="right" show-hide="show">
      <qti-content-body><p>{RIGHT}</p></qti-content-body>
    </qti-feedback-block>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="wrong" show-hide="show">
      <qti-content-body><p>{WRONG}</p></qti-content-body>
    </qti-feedback-block>"#
        ),
    )
    .replace(
        "</qti-assessment-item>",
        &format!(
            r#"<qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>
        <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">1</qti-base-value></qti-set-outcome-value>
        <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">right</qti-base-value></qti-set-outcome-value>
        {completed}
      </qti-response-if>
      <qti-response-else>
        <qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">wrong</qti-base-value></qti-set-outcome-value>
      </qti-response-else>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>"#
        ),
    )
    .replace(
        r#"title="Planets""#,
        if adaptive {
            r#"title="Planets" adaptive="true""#
        } else {
            r#"title="Planets""#
        },
    )
}

/// A test of the item references `I1` and `I2` to `item`, whose test part
/// declares the item session control whose attributes are `control`, which
/// the items inherit, I2's own control setting `allow-review` to false,
/// with test feedback shown at its end.
fn reviewed_test(control: &str) -> String {
    test(
        "planets",
        &format!(
            r#"{}<qti-assessment-item-ref identifier="I2" href="items/planets.xml"><qti-item-session-control allow-review="false"/></qti-assessment-item-ref>"#,
            item_ref("I1", "items/planets.xml")
        ),
    )
    .replace(
        "<qti-test-part ",
        r#"<qti-outcome-declaration identifier="DONE" cardinality="single" base-type="identifier"/>
  <qti-test-part "#,
    )
    .replace(
        "<qti-assessment-section ",
        &format!("<qti-item-session-control {control}/><qti-assessment-section "),
    )
    .replace(
        "</qti-assessment-test>",
        &format!(
            r#"<qti-outcome-processing>
    <qti-set-outcome-value identifier="DONE"><qti-base-value base-type="identifier">done</qti-base-value></qti-set-outcome-value>
  </qti-outcome-processing>
  <qti-test-feedback access="atEnd" outcome-identifier="DONE" show-hide="show" identifier="done">
    <qti-content-body><p>{DONE}</p></qti-content-body>
  </qti-test-feedback>
</qti-assessment-test>"#
        ),
    )
}

/// An attempt of [`reviewed_test`] under `control`, of [`planets`],
/// adaptive or not, in which the candidate submits `answers` to I1 in turn
/// and ends the test, in a delivery whose review policy is then set to
/// `policy`.
async fn completed(
    control: &str,
    adaptive: bool,
    answers: &[&str],
    policy: &str,
) -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), reviewed_test(control)),
        (ITEM_TYPE, "items/planets.xml".to_owned(), planets(adaptive)),
    ]))
    .await;
    answer_and_end(&attempt, answers).await;
    attempt.set_review_policy(policy).await;
    attempt
}

/// Answers `answers` to I1 of `attempt`, of [`reviewed_test`], submitting
/// each, and ends the attempt.
async fn answer_and_end(attempt: &CandidateAttempt, answers: &[&str]) {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let mut revision = 0;
    for (number, answer) in answers.iter().enumerate() {
        let saved = attempt
            .save("I1", &format!("save-{number}"), revision, answer)
            .await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        let submitted = attempt.submit("I1", revision + 1).await;
        assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
        revision += 2;
    }
    assert_eq!(attempt.move_from("I1", "next").await.status, StatusCode::OK);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
}

/// The review's items.
pub(crate) fn items(review: &Value) -> &[Value] {
    review["items"]
        .as_array()
        .expect("a review lists its items")
}

/// The markup of a reviewed item.
pub(crate) fn markup(item: &Value) -> &str {
    item["markup"].as_str().expect("a reviewed item has markup")
}

/// kernel/review#Review policy none
#[tokio::test]
async fn a_review_under_policy_none_holds_the_end_of_test_feedback_and_no_items() {
    let attempt = completed(r#"show-solution="true""#, false, &["ChoiceB"], "none").await;
    let review = attempt.review().await;
    assert_eq!(
        (&review["result_status"], &review["items"]),
        (&json!("final"), &json!([]))
    );
    let feedback = review["test_feedback"]
        .as_array()
        .expect("a review lists its test feedback");
    assert_eq!(feedback.len(), 1, "{review}");
    assert!(feedback[0].as_str().expect("markup").contains(DONE));
}

/// kernel/review#Review with solutions
/// kernel/review#Solutions declared
/// kernel/review#Review not allowed for an item
#[tokio::test]
async fn a_review_with_solutions_shows_the_correct_response_and_score_where_show_solution_is_true()
{
    let attempt = completed(
        r#"show-solution="true""#,
        false,
        &["ChoiceA"],
        "responses_and_solutions",
    )
    .await;
    let review = attempt.review().await;
    let items = items(&review);
    assert_eq!(items.len(), 1, "I2 does not allow review: {review}");
    let item = &items[0];
    assert_eq!(
        (
            &item["item"],
            &item["responses"],
            &item["correct_responses"]
        ),
        (&json!("I1"), &choice("ChoiceA"), &choice("ChoiceB"))
    );
    assert_eq!(
        item["outcomes"]["SCORE"],
        json!({ "base": { "float": 0.0 } })
    );
}

/// kernel/review#Pair made from its other end
#[tokio::test]
async fn a_review_says_whether_the_answer_is_right_where_it_shows_the_right_one() {
    let characters = ["Antonio", "Prospero", "Romeo"].map(|name| {
        format!(
            r#"<qti-simple-associable-choice identifier="{name}" match-max="1">{name}</qti-simple-associable-choice>"#
        )
    });
    let brothers = item_of(
        "brothers",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="pair"><qti-correct-response><qti-value>Antonio Prospero</qti-value></qti-correct-response></qti-response-declaration>"#,
        &format!(
            r#"<qti-associate-interaction response-identifier="RESPONSE" max-associations="1">{}</qti-associate-interaction>"#,
            characters.concat()
        ),
    );
    let first = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            reviewed_test(r#"show-solution="true""#).replace("items/planets.xml", "brothers.xml"),
        ),
        (ITEM_TYPE, "brothers.xml".to_owned(), brothers),
    ]))
    .await;
    let second = first.start_for("another").await;
    for (attempt, pair, is_right) in [
        (first, ["Prospero", "Antonio"], true),
        (second, ["Romeo", "Antonio"], false),
    ] {
        attempt.view().await;
        let pair = json!({ "RESPONSE": { "base": { "pair": pair } } });
        let saved = attempt.save_responses("I1", "save", 0, &pair).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.text());
        assert_eq!(attempt.end().await.status, StatusCode::OK);
        attempt.set_review_policy("responses").await;
        let review = attempt.review().await;
        assert_eq!(items(&review)[0].get("correct"), None, "{review}");
        attempt.set_review_policy("responses_and_solutions").await;
        let review = attempt.review().await;
        assert_eq!(items(&review)[0]["correct"], is_right, "{review}");
    }
}

/// kernel/review#Annulled question
/// kernel/review#Wrong answer beside its greatest score
#[tokio::test]
async fn a_review_names_an_annulled_item_without_its_correct_response_or_feedback() {
    let planets = planets(false)
        .replace(
            r#"base-type="float"/>"#,
            r#"base-type="float" normal-maximum="1"/>"#,
        )
        .replace(
            "</qti-assessment-item>",
            &format!(
                r#"<qti-modal-feedback outcome-identifier="FEEDBACK" identifier="right" show-hide="hide">
    <qti-content-body><p>{WRONG}</p></qti-content-body>
  </qti-modal-feedback></qti-assessment-item>"#
            ),
        );
    let control = r#"show-solution="true" show-feedback="true""#;
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), reviewed_test(control)),
        (ITEM_TYPE, "items/planets.xml".to_owned(), planets),
    ]))
    .await;
    answer_and_end(&attempt, &["ChoiceA"]).await;
    attempt.set_review_policy("responses_and_solutions").await;
    let review = attempt.review().await;
    let item = &items(&review)[0];
    assert_eq!(item["annulled"], false, "{item}");
    assert_eq!(
        (&item["outcomes"]["SCORE"], &item["maximum_score"]),
        (&float(0.0), &json!(1.0))
    );
    assert!(markup(item).contains(WRONG), "{item}");
    let reader = reader(&attempt).await;
    let item = item_at(&attempt, &reader, "I1").await;
    annulled(&attempt, &reader, &item, 1).await;

    let review = attempt.review().await;
    let item = &items(&review)[0];
    assert_eq!(item["annulled"], true, "{item}");
    assert_eq!(
        (
            &item["responses"],
            &item["outcomes"]["SCORE"],
            &item["maximum_score"]
        ),
        (&choice("ChoiceA"), &float(1.0), &json!(1.0))
    );
    assert_eq!(item.get("correct_responses"), None, "{item}");
    assert!(!markup(item).contains(WRONG), "{item}");
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let item = &items(&review)[0];
    assert_eq!(item.get("annulled").or(item.get("maximum_score")), None);
}

/// kernel/review#Review of responses only
#[tokio::test]
async fn a_review_of_responses_shows_no_correct_response_or_score() {
    let attempt = completed(
        r#"show-solution="true" show-feedback="true""#,
        false,
        &["ChoiceB"],
        "responses",
    )
    .await;
    let review = attempt.review().await;
    let item = &items(&review)[0];
    assert_eq!(item["responses"], choice("ChoiceB"));
    assert!(item.get("correct_responses").is_none() && item.get("outcomes").is_none());
    assert!(!markup(item).contains(RIGHT), "no feedback under responses");
}

/// kernel/review#Review before an essay is scored
#[tokio::test]
async fn a_review_gives_an_essay_no_score_until_a_person_has_scored_it() {
    let test = test("essay", &item_ref("I1", "essay.xml")).replace(
        "<qti-assessment-section ",
        r#"<qti-item-session-control show-solution="true"/><qti-assessment-section "#,
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (ITEM_TYPE, "essay.xml".to_owned(), ESSAY.to_owned()),
    ]))
    .await;
    attempt.write_essays(&[20]).await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses_and_solutions").await;
    let read = async || {
        let review = attempt.review().await;
        let essay = &items(&review)[0];
        json!([
            review["result_status"],
            essay["outcomes"],
            essay["unsettled_outcomes"]
        ])
    };
    assert_eq!(
        read().await,
        json!(["pending_external_scoring", {}, ["SCORE"]])
    );

    let scorer = attempt.tenant.client_with(&["results:score"]).await;
    let supplied = supply(&scorer, &attempt, "SCORE", float(4.0)).await;
    assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    assert_eq!(read().await, json!(["final", { "SCORE": float(4.0) }, []]));
}

/// kernel/review#Review before marks are added to a score
#[tokio::test]
async fn a_score_and_its_feedback_are_shown_once_the_marks_it_adds_are_given() {
    let test = test("essay", &item_ref("I1", "essay.xml")).replace(
        "<qti-assessment-section ",
        r#"<qti-item-session-control show-solution="true" show-feedback="true"/><qti-assessment-section "#,
    );
    // Its score is a point for writing and the marks a person gives.
    let essay = processed_item_of(
        "reasons",
        r#"
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="MARKS" cardinality="single" base-type="float" external-scored="human"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>"#,
        r#"
    <qti-extended-text-interaction response-identifier="RESPONSE"/>
    <qti-feedback-block outcome-identifier="LEVEL" identifier="low" show-hide="show">
      <qti-content-body><p>Name more causes.</p></qti-content-body>
    </qti-feedback-block>"#,
        r#"
    <qti-set-outcome-value identifier="SCORE">
      <qti-sum><qti-base-value base-type="float">1</qti-base-value><qti-variable identifier="MARKS"/></qti-sum>
    </qti-set-outcome-value>
    <qti-response-condition><qti-response-if>
      <qti-lt><qti-variable identifier="SCORE"/><qti-base-value base-type="float">3</qti-base-value></qti-lt>
      <qti-set-outcome-value identifier="LEVEL"><qti-base-value base-type="identifier">low</qti-base-value></qti-set-outcome-value>
    </qti-response-if></qti-response-condition>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (ITEM_TYPE, "essay.xml".to_owned(), essay),
    ]))
    .await;
    let is_told = |item: &Value| markup(item).contains("Name more causes.");
    attempt.write_essays(&[20]).await;
    let submitted = attempt.submit("I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert!(!is_told(&submitted.json()), "{}", submitted.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses_and_solutions").await;
    let review = attempt.review().await;
    let essay = &items(&review)[0];
    assert_eq!(essay["outcomes"], json!({}));
    assert_eq!(
        essay["unsettled_outcomes"],
        json!(["LEVEL", "MARKS", "SCORE"])
    );
    assert!(!is_told(essay), "{review}");

    let scorer = attempt.tenant.client_with(&["results:score"]).await;
    let supplied = supply(&scorer, &attempt, "MARKS", float(1.0)).await;
    assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    let review = attempt.review().await;
    let low = json!({ "base": { "identifier": "low" } });
    let outcomes = json!({ "MARKS": float(1.0), "SCORE": float(2.0), "LEVEL": low });
    assert_eq!(items(&review)[0]["outcomes"], outcomes);
    assert!(is_told(&items(&review)[0]), "{review}");
}

/// kernel/review#Solutions not declared
/// kernel/review#Feedback in review
#[tokio::test]
async fn a_review_with_solutions_of_a_test_declaring_none_shows_the_response_alone() {
    let attempt = completed(
        r#"max-attempts="1""#,
        false,
        &["ChoiceB"],
        "responses_and_solutions",
    )
    .await;
    let review = attempt.review().await;
    let item = &items(&review)[0];
    assert_eq!(item["responses"], choice("ChoiceB"));
    assert!(item.get("correct_responses").is_none(), "{item}");
    // The score would tell whether the response is correct.
    assert!(item.get("outcomes").is_none(), "{item}");
    assert!(!markup(item).contains(RIGHT), "{item}");
}

/// kernel/review#Feedback permitted in review
#[tokio::test]
async fn a_review_with_solutions_shows_the_feedback_of_the_final_outcomes_where_show_feedback_is_true()
 {
    let attempt = completed(
        r#"show-feedback="true""#,
        false,
        &["ChoiceB"],
        "responses_and_solutions",
    )
    .await;
    let review = attempt.review().await;
    let shown = markup(&items(&review)[0]);
    assert!(shown.contains(RIGHT) && !shown.contains(WRONG), "{shown}");
}

/// kernel/review#Adaptive item without show-feedback
#[tokio::test]
async fn an_adaptive_item_without_show_feedback_shows_the_feedback_of_its_last_attempt_only() {
    let attempt = completed("", true, &["ChoiceA", "ChoiceB"], "responses_and_solutions").await;
    let review = attempt.review().await;
    let shown = markup(&items(&review)[0]);
    assert!(shown.contains(RIGHT), "{shown}");
    assert!(
        !shown.contains(WRONG),
        "none shown after the first attempt: {shown}"
    );
}

/// kernel/review#Adaptive item with show-feedback
#[tokio::test]
async fn an_adaptive_item_with_show_feedback_shows_the_feedback_of_its_last_attempt_only() {
    let attempt = completed(
        r#"show-feedback="true""#,
        true,
        &["ChoiceA", "ChoiceB"],
        "responses_and_solutions",
    )
    .await;
    let review = attempt.review().await;
    let shown = markup(&items(&review)[0]);
    assert!(shown.contains(RIGHT), "{shown}");
    assert!(
        !shown.contains(WRONG),
        "none shown after the first attempt: {shown}"
    );
}

/// kernel/review#Solutions released after the examination
#[tokio::test]
async fn solutions_released_after_the_examination_reach_earlier_attempts() {
    let attempt = completed(r#"show-solution="true""#, false, &["ChoiceA"], "none").await;
    assert_eq!(attempt.review().await["items"], json!([]));
    attempt.set_review_policy("responses_and_solutions").await;
    let review = attempt.review().await;
    assert_eq!(items(&review)[0]["correct_responses"], choice("ChoiceB"));
}

/// kernel/review#Item passed over
#[tokio::test]
async fn a_review_numbers_the_items_and_names_those_the_candidate_passed_over() {
    let members = format!(
        r#"{}{}<qti-assessment-item-ref identifier="I3" href="items/planets.xml"><qti-item-session-control allow-review="false"/></qti-assessment-item-ref>{}"#,
        item_ref("I1", "items/planets.xml"),
        item_ref("I2", "items/planets.xml"),
        item_ref("I4", "items/planets.xml"),
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (TEST_TYPE, "test.xml".to_owned(), test("planets", &members)),
        (ITEM_TYPE, "items/planets.xml".to_owned(), planets(false)),
    ]))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let moved = attempt.move_to("I1", "I4").await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.text());
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let under_none = attempt.review().await;
    assert_eq!(
        (&under_none["not_presented"], &under_none["not_reviewable"]),
        (&json!([]), &json!([]))
    );
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let reviewed: Vec<_> = items(&review)
        .iter()
        .map(|item| (&item["item"], &item["number"]))
        .collect();
    assert_eq!(
        reviewed,
        [(&json!("I1"), &json!(1)), (&json!("I4"), &json!(4))],
        "{review}"
    );
    assert_eq!(
        review["not_presented"],
        json!([2]),
        "I3 does not allow review: {review}"
    );
    assert_eq!(review["not_reviewable"], json!([3]), "{review}");
}

/// kernel/candidate-session#Test part passed over
/// kernel/candidate-session#Test part ended at its first question
/// kernel/review#Test part passed over
/// kernel/review#Linear part left early
#[tokio::test]
async fn a_review_says_nothing_of_what_a_pre_condition_passed_over() {
    let never = r#"<qti-pre-condition><qti-base-value base-type="boolean">false</qti-base-value></qti-pre-condition>"#;
    let part = |identifier: &str, mode: &str, held: &str, members: &str| {
        format!(
            r#"<qti-test-part identifier="{identifier}" navigation-mode="{mode}" submission-mode="individual">{held}<qti-assessment-section identifier="S-{identifier}" title="Planets" visible="true">{members}</qti-assessment-section></qti-test-part>"#
        )
    };
    let refs = |references: &[&str]| -> String {
        let references = references.iter();
        references
            .map(|reference| item_ref(reference, "items/planets.xml"))
            .collect()
    };
    let of_parts = |parts: &str| {
        let test = format!(
            r#"<qti-assessment-test xmlns="{QTI}" identifier="planets" title="Planets">{parts}</qti-assessment-test>"#
        );
        package(&[
            (TEST_TYPE, "test.xml".to_owned(), test),
            (ITEM_TYPE, "items/planets.xml".to_owned(), planets(false)),
        ])
    };
    let told = |review: &Value| {
        let reviewed: Vec<(Value, Value)> = items(review)
            .iter()
            .map(|item| (item["item"].clone(), item["number"].clone()))
            .collect();
        (reviewed, review["not_presented"].clone())
    };

    let three_parts = [
        part("P1", "nonlinear", "", &refs(&["I1"])),
        part("P2", "nonlinear", never, &refs(&["I2", "I3"])),
        part("P3", "nonlinear", "", &refs(&["I4", "I5"])),
    ];
    let attempt = CandidateAttempt::start_of_package(&of_parts(&three_parts.concat())).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let third = attempt.move_from("I1", "end_test_part").await.json();
    assert_eq!(
        (
            &third["item"],
            &third["number"],
            &third["test_part_last_number"],
            &third["moves"]["first_number"]
        ),
        (&json!("I4"), &json!(2), &json!(3), &json!(2))
    );
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    assert_eq!(
        told(&attempt.review().await),
        (
            vec![(json!("I1"), json!(1)), (json!("I4"), json!(2))],
            json!([3])
        )
    );

    let two_parts = [
        part("P1", "linear", "", &refs(&["I1", "I2", "I3"])),
        part("P2", "nonlinear", "", &refs(&["I4"])),
    ];
    let attempt = CandidateAttempt::start_of_package(&of_parts(&two_parts.concat())).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let next = attempt.move_from("I1", "end_test_part").await.json();
    assert_eq!((&next["item"], &next["number"]), (&json!("I4"), &json!(4)));

    let skipped = format!(
        r#"<qti-assessment-item-ref identifier="I3" href="items/planets.xml">{never}</qti-assessment-item-ref>"#
    );
    let members = [refs(&["I1", "I2"]), skipped, refs(&["I4"])].concat();
    let left_early = of_parts(&part("P1", "linear", "", &members));
    let attempt = CandidateAttempt::start_of_package(&left_early).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    assert_eq!(
        told(&attempt.review().await),
        (vec![(json!("I1"), json!(1))], json!([2, 3]))
    );
}

/// kernel/review#Item of several questions
#[tokio::test]
async fn a_review_numbers_the_questions_of_an_item_that_states_several() {
    let attempt = CandidateAttempt::start_of_package(&notes()).await;
    attempt.item().await;
    attempt.move_to("I1", "I2").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let numbers: Vec<_> = items(&review)
        .iter()
        .map(|item| (&item["number"], &item["last_number"]))
        .collect();
    assert_eq!(
        numbers,
        [(&json!(1), &Value::Null), (&json!(2), &json!(11))],
        "{review}"
    );
    assert_eq!(review["not_presented"], json!([12]), "{review}");
}

/// kernel/review#Page that asks nothing left out
#[tokio::test]
async fn a_review_leaves_out_an_item_that_stands_for_no_question() {
    let attempt = CandidateAttempt::start_of_package(&first_asking_nothing()).await;
    attempt.item().await;
    attempt.move_to("I1", "I2").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    attempt.set_review_policy("responses").await;
    let review = attempt.review().await;
    let numbers: Vec<_> = items(&review).iter().map(|item| &item["number"]).collect();
    assert_eq!(
        (numbers, &review["not_presented"]),
        (vec![&json!(1)], &json!([2])),
        "{review}"
    );
}

/// A scorer or a rescoring holding the record of a completed attempt
/// leaves its review to be read meanwhile.
#[tokio::test]
async fn the_review_of_a_completed_attempt_is_read_while_its_record_is_locked() {
    let attempt = CandidateAttempt::start().await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let mut holder = attempt
        .tenant
        .database()
        .begin()
        .await
        .expect("a transaction begins");
    sqlx::query("SELECT 1 FROM attempts WHERE attempt_id = $1 FOR UPDATE")
        .bind(attempt_uuid(&attempt.id))
        .execute(&mut *holder)
        .await
        .expect("the record is locked");
    attempt.review().await;
    holder.rollback().await.expect("the lock is released");
}

/// The review of an attempt is refused until the attempt is completed.
#[tokio::test]
async fn an_attempt_in_progress_has_no_review() {
    let attempt = CandidateAttempt::start().await;
    let refused = attempt
        .get(
            &format!("/v1/attempts/{}/review", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_completed"))
    );
}

/// kernel/review#Solutions for one attempt
#[tokio::test]
async fn an_attempt_given_solutions_shows_them_and_another_of_its_delivery_does_not() {
    let given = completed(r#"show-solution="true""#, false, &["ChoiceA"], "responses").await;
    let other =
        CandidateAttempt::start_through(given.tenant.clone(), &given.delivery, "candidate-2").await;
    answer_and_end(&other, &["ChoiceA"]).await;
    let set = given.give_review_policy("responses_and_solutions").await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.text());
    let review = given.review().await;
    assert_eq!(review["review_policy"], json!("responses_and_solutions"));
    assert_eq!(items(&review)[0]["correct_responses"], choice("ChoiceB"));
    let review = other.review().await;
    assert_eq!(review["review_policy"], json!("responses"));
    assert!(
        items(&review)[0].get("correct_responses").is_none(),
        "{review}"
    );
}

/// kernel/review#Attempt in progress
#[tokio::test]
async fn an_attempt_in_progress_is_given_no_review_policy() {
    let attempt = CandidateAttempt::start().await;
    let refused = attempt.give_review_policy("responses_and_solutions").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("attempt_not_completed"))
    );
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    assert_eq!(attempt.review().await["review_policy"], json!("none"));
}

/// kernel/access#Review policy of an attempt
#[tokio::test]
async fn a_credential_without_deliveries_write_gives_no_attempt_a_review_policy() {
    let attempt = completed(r#"show-solution="true""#, false, &["ChoiceA"], "responses").await;
    let client = attempt.tenant.client_with(&["attempts:write"]).await;
    let refused = client
        .send(
            client
                .request(
                    reqwest::Method::PUT,
                    &format!("/v1/attempts/{}/review-policy", attempt.id),
                )
                .json(&json!({ "review_policy": "responses_and_solutions" })),
        )
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text());
    assert!(
        refused.text().contains("deliveries:write"),
        "{}",
        refused.text()
    );
    let review = attempt.review().await;
    assert_eq!(review["review_policy"], json!("responses"));
    assert!(
        items(&review)[0].get("correct_responses").is_none(),
        "{review}"
    );
}

/// The text of the explanation of each question of [`explained`].
pub(crate) const EXPLANATION: &str = "Mars has two moons.";

/// A choice item of Venus and Mars whose response processing sets `FEEDBACK`
/// to `EXPLANATION` whatever the response, which shows the feedback block of
/// [`EXPLANATION`].
pub(crate) fn explained() -> String {
    processed_item_of(
        "explained",
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>"#,
        &format!(
            r#"
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is known as the red planet?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="FEEDBACK" identifier="EXPLANATION" show-hide="show">
      <qti-content-body><p>{EXPLANATION}</p></qti-content-body>
    </qti-feedback-block>"#
        ),
        r#"<qti-set-outcome-value identifier="FEEDBACK"><qti-base-value base-type="identifier">EXPLANATION</qti-base-value></qti-set-outcome-value>"#,
    )
}

/// A test of `parts` nonlinear test parts, each submitting as `submission`
/// under the item session control whose attributes are `control`, and
/// holding the references `P<n>I1` and `P<n>I2` to [`explained`], from the
/// part `P1`.
fn explained_test(parts: usize, submission: &str, control: &str) -> String {
    let parts: Vec<String> = (1..=parts)
        .map(|part| {
            format!(
                r#"
  <qti-test-part identifier="P{part}" navigation-mode="nonlinear" submission-mode="{submission}">
    <qti-item-session-control {control}/>
    <qti-assessment-section identifier="S{part}" title="Planets" visible="true">
      {}{}
    </qti-assessment-section>
  </qti-test-part>"#,
                item_ref(&format!("P{part}I1"), "items/explained.xml"),
                item_ref(&format!("P{part}I2"), "items/explained.xml"),
            )
        })
        .collect();
    let parts = parts.concat();
    format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="explained" title="Planets">{parts}
</qti-assessment-test>
"#
    )
}

/// An attempt of [`explained_test`] of `parts`, `submission`, and
/// `control`.
pub(crate) async fn explained_attempt(
    parts: usize,
    submission: &str,
    control: &str,
) -> CandidateAttempt {
    CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            explained_test(parts, submission, control),
        ),
        (ITEM_TYPE, "items/explained.xml".to_owned(), explained()),
    ]))
    .await
}

/// Each of `answered`, which carries no explanation.
fn without_explanation(answered: &[Checked]) {
    for answer in answered {
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
        assert!(!answer.text().contains(EXPLANATION), "{}", answer.text());
    }
}

/// An attempt of [`explained_test`] of one part, submitting together and
/// showing feedback where `show_feedback`, in which the candidate answers
/// `P1I1`, opens `P1I2`, and ends the attempt, no answer to them carrying
/// the explanation, in a delivery whose review policy is then `policy`.
pub(crate) async fn explained_and_ended(show_feedback: bool, policy: &str) -> CandidateAttempt {
    let attempt = explained_attempt(
        1,
        "simultaneous",
        &format!(r#"show-feedback="{show_feedback}""#),
    )
    .await;
    without_explanation(&[
        attempt.item().await,
        attempt.save("P1I1", "save-1", 0, "ChoiceB").await,
        attempt.move_to("P1I1", "P1I2").await,
        attempt.item().await,
        attempt.end().await,
    ]);
    attempt.set_review_policy(policy).await;
    attempt
}

/// kernel/review#Explanation after the test
/// The test of interpretation INT-097 of the conformance suite.
#[tokio::test]
async fn the_review_explains_each_question_presented_and_no_answer_during_the_attempt_did() {
    let attempt = explained_and_ended(true, "responses_and_solutions").await;
    let review = attempt.review().await;
    let reviewed: Vec<(&Value, bool)> = items(&review)
        .iter()
        .map(|item| (&item["item"], markup(item).contains(EXPLANATION)))
        .collect();
    assert_eq!(
        reviewed,
        [(&json!("P1I1"), true), (&json!("P1I2"), true)],
        "{review}"
    );
}

/// kernel/review#Explanation of an item submitted on its own
#[tokio::test]
async fn an_item_submitted_on_its_own_is_explained_in_the_answer_to_its_submission() {
    let attempt =
        explained_attempt(1, "individual", r#"max-attempts="1" show-feedback="true""#).await;
    without_explanation(&[
        attempt.item().await,
        attempt.save("P1I1", "save-1", 0, "ChoiceB").await,
    ]);
    let submitted = attempt.submit("P1I1", 1).await;
    assert_eq!(submitted.status, StatusCode::OK, "{}", submitted.text());
    assert!(
        submitted.text().contains(EXPLANATION),
        "{}",
        submitted.text()
    );
}

/// kernel/review#Explanation withheld by the review policy
#[tokio::test]
async fn a_review_of_responses_alone_explains_no_question() {
    let attempt = explained_and_ended(true, "responses").await;
    let review = attempt.review().await;
    assert_eq!(items(&review).len(), 2, "{review}");
    assert!(!review.to_string().contains(EXPLANATION), "{review}");
}

/// kernel/review#Explanation withheld by the test
#[tokio::test]
async fn a_test_that_shows_no_feedback_explains_no_question_in_its_review() {
    let attempt = explained_and_ended(false, "responses_and_solutions").await;
    let review = attempt.review().await;
    assert_eq!(items(&review).len(), 2, "{review}");
    assert!(!review.to_string().contains(EXPLANATION), "{review}");
}

/// kernel/review#Part ended before another
/// The test of interpretation INT-097 of the conformance suite.
#[tokio::test]
async fn a_part_that_submits_simultaneously_shows_nothing_of_itself_once_it_has_ended() {
    let attempt = explained_attempt(2, "simultaneous", r#"show-feedback="true""#).await;
    without_explanation(&[
        attempt.item().await,
        attempt.save("P1I1", "save-1", 0, "ChoiceB").await,
        attempt.move_from("P1I1", "end_test_part").await,
        attempt.item().await,
        attempt.save("P2I1", "save-2", 0, "ChoiceB").await,
        attempt.move_to("P2I1", "P2I2").await,
    ]);
    let refused = attempt.move_to("P2I2", "P1I1").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, json!("move_not_available")),
        "{}",
        refused.text()
    );
    assert!(!refused.text().contains(EXPLANATION), "{}", refused.text());
}
