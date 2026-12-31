//! What an entry tells its candidate of the cost of a wrong answer, and of a
//! question left unanswered, beside what the kernel gives the attempt.

use provatia_kernel_testing::send_as_candidate;
use provatia_platform::access::Role;
use reqwest::Method;
use serde_json::{Value, json};

use crate::pass_marks::{scored_package, take, values};
use crate::rescoring::rescore_with;
use crate::support::{Published, end, numbered_package, taken_attempt, with_test, with_test_parts};

/// `files`, a wrong answer to whose first question takes a point away.
pub(crate) fn with_a_cost(mut files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let question = files.iter_mut().find(|(path, _)| path == "items/q1.xml");
    let (_, question) = question.expect("the first question");
    let costing = String::from_utf8(question.clone())
        .expect("the question is UTF-8")
        .replace(
            r#"base-type="identifier"/>"#,
            r#"base-type="identifier"><qti-mapping default-value="-1"><qti-map-entry map-key="A" mapped-value="4"/></qti-mapping></qti-response-declaration>"#,
        )
        .replace(
            "</qti-item-body>",
            r#"</qti-item-body><qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>"#,
        );
    *question = costing.into_bytes();
    files
}

/// A package of `sections` of one part, "Verbal", each a title and whether
/// candidates see it, of one question each: a wrong answer takes a point of the
/// first by its mapping, of the second by a rule that is not read, and none of
/// the third.
fn verbal(sections: &[(&str, bool, u32)]) -> Vec<(String, Vec<u8>)> {
    let sections = sections.iter().map(|(title, visible, item)| {
        format!(
            r#"<qti-assessment-section identifier="S{item}" title="{title}" visible="{visible}"><qti-assessment-item-ref identifier="I{item}" href="items/q{item}.xml"/></qti-assessment-section>"#
        )
    });
    let part = format!(
        r#"<qti-test-part identifier="verbal" title="Verbal" navigation-mode="nonlinear" submission-mode="individual">{}</qti-test-part>"#,
        sections.collect::<String>()
    );
    let mut files = with_a_cost(with_test_parts(&numbered_package("verbal", 1..=3), &part));
    let question = files.iter_mut().find(|(path, _)| path == "items/q2.xml");
    let (_, question) = question.expect("the second question");
    let subtracting = String::from_utf8(question.clone())
        .expect("the question is UTF-8")
        .replace(
            "</qti-item-body>",
            r#"</qti-item-body><qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-subtract><qti-variable identifier="SCORE"/><qti-base-value base-type="float">1</qti-base-value></qti-subtract></qti-set-outcome-value></qti-response-processing>"#,
        );
    *question = subtracting.into_bytes();
    files
}

/// platform/admission#Points that may be taken in another section
/// platform/admission#Points taken in a section that candidates are not to see
#[tokio::test]
async fn a_candidate_reads_no_place_that_is_not_known_or_not_for_them() {
    for (sections, penalty) in [
        (
            [("Words", true, 1), ("Passages", true, 2)],
            json!({ "wrong_answer": "not_shown", "sections": [], "no_answer": "not_shown" }),
        ),
        (
            [("Words", true, 3), ("On trial", false, 1)],
            json!({ "wrong_answer": "points", "sections": ["Verbal"], "no_answer": "nothing" }),
        ),
    ] {
        let published = Published::of_package(&verbal(&sections), 1).await;
        let (read, _) = published.entered(published.entry()).await;
        assert_eq!(read["penalty"], penalty, "{sections:?}");
    }
}

/// A package of two questions of a point each, right by `A`, whose test gives
/// their points, less what `taken` is, an expression.
fn totalled(taken: &str) -> Vec<(String, Vec<u8>)> {
    with_test(&scored_package(&[(1, "A"), (1, "A")]), |test| {
        let declared = r#"<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-test-part"#;
        let processing = format!(
            r#"</qti-test-part><qti-outcome-processing><qti-set-outcome-value identifier="SCORE"><qti-subtract><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>{taken}</qti-subtract></qti-set-outcome-value></qti-outcome-processing>"#
        );
        test.replacen("<qti-test-part", declared, 1)
            .replacen("</qti-test-part>", &processing, 1)
    })
}

/// A quarter of a point for each wrong answer.
const QUARTERS: &str = r#"<qti-product><qti-base-value base-type="float">0.25</qti-base-value><qti-number-incorrect/></qti-product>"#;

/// What an entry reads of a test that takes [`QUARTERS`].
fn of_quarters() -> Value {
    json!({ "wrong_answer": "not_shown", "sections": [], "no_answer": "points" })
}

/// platform/admission#Points that the test itself takes
#[tokio::test]
async fn a_question_opened_and_left_unanswered_costs_what_the_entry_says_it_can() {
    let published = Published::of_package(&totalled(QUARTERS), 1).await;
    let entry = published.entry();
    let (read, _) = published.entered(entry).await;
    let (token, attempt) = taken_attempt(&published, &published.started(entry).await).await;
    let shown = ["v1", "attempts", &attempt, "item"];
    let first = send_as_candidate(&token, Method::GET, &shown, None).await;
    let on = json!({ "save": "on", "from": first["item"], "move": "next" });
    let moves = ["v1", "attempts", &attempt, "moves"];
    send_as_candidate(&token, Method::POST, &moves, Some(on)).await;
    send_as_candidate(&token, Method::GET, &shown, None).await;
    end(&token, &attempt).await;
    published.completed(1).await;

    assert_eq!(read["penalty"], of_quarters());
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let score = values(&published.instance, &administrator, &attempt, &["SCORE"]).await;
    assert_eq!(score, [json!(-0.5)]);
}

/// platform/admission#Cost corrected before another candidate enters
#[tokio::test]
async fn whoever_enters_after_a_rescoring_reads_the_cost_of_the_version_it_scored_by() {
    let nothing = r#"<qti-base-value base-type="float">0</qti-base-value>"#;
    let published = Published::of_package(&totalled(nothing), 2).await;
    let [first, second] = [0, 1].map(|place| published.codes[place].0);
    let told = async |entry| published.entered(entry).await.0.get("penalty").cloned();
    assert_eq!(told(second).await, None);
    let (token, attempt) = taken_attempt(&published, &published.started(first).await).await;
    take(&token, &attempt, &["A", "B"], None).await;
    published.completed(1).await;
    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;

    rescore_with(&published, &administrator, &totalled(QUARTERS), "points").await;

    let score = values(&published.instance, &administrator, &attempt, &["SCORE"]).await;
    assert_eq!(score, [json!(0.75)]);
    assert_eq!(told(second).await, Some(of_quarters()));
}
