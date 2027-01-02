//! The answers of an examination exported as comma-separated values.

use provatia_platform::access::Role;
use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;
use serde_json::{Value, json};

use crate::rescoring::rescore_with;
use crate::support::{Published, end, open_window, package_of, respond, taken_attempt};

/// An item `identifier` whose response of `cardinality` and `base_type` is
/// right as `right`, and which asks for it by `interaction`.
fn item(
    identifier: &str,
    (cardinality, base_type, right): (&str, &str, &str),
    interaction: &str,
) -> (String, String) {
    (
        format!("items/{identifier}.xml"),
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="{identifier}" title="{identifier}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="{base_type}"><qti-correct-response>{right}</qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="1"/>
  <qti-item-body><div>{interaction}</div></qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        ),
    )
}

/// A choice between Mars, Venus, and Saturn, with `attributes`.
fn planets(attributes: &str) -> String {
    let options = [("X1", "Mars"), ("X2", "Venus"), ("X3", "Saturn")].map(|(id, text)| {
        format!(r#"<qti-simple-choice identifier="{id}">{text}</qti-simple-choice>"#)
    });
    let options = options.concat();
    format!(
        r#"<qti-choice-interaction response-identifier="RESPONSE" {attributes}><qti-prompt>Which?</qti-prompt>{options}</qti-choice-interaction>"#
    )
}

/// A choice with labels, one of several options that are shuffled, a word to
/// type, and a last question.
fn four_questions() -> Vec<(String, Vec<u8>)> {
    let right = |value: &str| format!("<qti-value>{value}</qti-value>");
    let typed =
        r#"<p>The red one: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#;
    package_of(
        "planets",
        &[
            item(
                "labelled",
                ("single", "identifier", &right("X2")),
                &planets(r#"class="qti-labels-upper-alpha" max-choices="1""#),
            ),
            item(
                "shuffled",
                (
                    "multiple",
                    "identifier",
                    &[right("X3"), right("X1")].concat(),
                ),
                &planets(r#"class="qti-labels-upper-alpha" shuffle="true" max-choices="0""#),
            ),
            item("typed", ("single", "string", &right("Mars")), typed),
            item(
                "last",
                ("single", "identifier", &right("X1")),
                &planets(r#"max-choices="1""#),
            ),
        ],
    )
}

/// platform/results#Answer that reads as a formula or as a value
#[tokio::test]
async fn what_a_candidate_typed_is_told_from_a_value() {
    let long = "Mars ".repeat(2_000);
    let answers = [r#"{"base":{"string":"#, "=1+1", long.as_str()];
    let right = "<qti-value>Mars</qti-value>";
    let field = r#"<p>Which? <qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#;
    let items = ["one", "two", "three"].map(|name| item(name, ("single", "string", right), field));
    let published =
        Published::by_administrator((&package_of("typed", &items), 1), &open_window()).await;
    let entry_token = published.started(published.codes[0].0).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    for (key, typed) in ["I1", "I2", "I3"].into_iter().zip(answers) {
        provatia_kernel_testing::move_to_item(&token, &attempt, key).await;
        let response = json!({ "base": { "string": typed } });
        respond(&token, &attempt, key, &response).await;
    }
    end(&token, &attempt).await;
    published.final_results(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let path = format!("/v1/examinations/{}/results/answers", published.examination);
    let exported = published.instance.get(&path, &published.session).await;

    // As the staff interface reads them.
    let written = exported.columns(["answer"]).into_iter().map(|[cell]| {
        if !cell.starts_with('{') {
            return cell;
        }
        let value: Value = serde_json::from_str(&cell).expect("a value in JSON");
        value["base"]["string"].as_str().expect("a text").to_owned()
    });
    assert_eq!(written.collect::<Vec<_>>(), answers);
}

/// platform/results#Option that holds a table
#[tokio::test]
async fn an_option_is_named_by_its_label_whatever_it_holds() {
    let table = "<table><tbody><tr><td>Mars</td><td>687 days</td></tr></tbody></table>";
    let options = planets(r#"class="qti-labels-upper-alpha" max-choices="1""#);
    let options = options.replace(">Mars<", &format!(">{table}<"));
    let right = "<qti-value>X2</qti-value>";
    let items = [item("orbits", ("single", "identifier", right), &options)];
    let published =
        Published::by_administrator((&package_of("orbits", &items), 1), &open_window()).await;
    let entry_token = published.started(published.codes[0].0).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    let response = json!({ "base": { "identifier": "X1" } });
    respond(&token, &attempt, "I1", &response).await;
    end(&token, &attempt).await;
    published.final_results(1).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);

    let path = format!("/v1/examinations/{}/results/answers", published.examination);
    let exported = published.instance.get(&path, &published.session).await;

    assert_eq!(exported.columns(["answer", "right_answer"]), [["A", "B"]]);
}

/// platform/results#Correction of a question that shuffled its options
#[tokio::test]
async fn options_that_were_shuffled_keep_their_words_once_a_correction_orders_them() {
    let files = |attributes: &str, venus: &str| {
        let options = planets(&format!(
            r#"class="qti-labels-upper-alpha" max-choices="1" {attributes}"#
        ));
        let options = options.replace("Venus", venus);
        let right = "<qti-value>X2</qti-value>";
        package_of(
            "planets",
            &[item("second", ("single", "identifier", right), &options)],
        )
    };
    let shuffled = files(r#"shuffle="true""#, "Venus");
    let published = Published::by_administrator((&shuffled, 1), &open_window()).await;
    let entry_token = published.started(published.codes[0].0).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    let response = json!({ "base": { "identifier": "X2" } });
    respond(&token, &attempt, "I1", &response).await;
    end(&token, &attempt).await;
    published.final_results(1).await;
    let ordered = files("", "Venus, the second planet");
    rescore_with(&published, &published.session, &ordered, "second").await;

    let path = format!("/v1/examinations/{}/results/answers", published.examination);
    let exported = published.instance.get(&path, &published.session).await;

    assert_eq!(
        exported.columns(["answer", "right_answer"]),
        [["Venus", "Venus, the second planet"]]
    );
}

/// platform/results#Answers of a candidate
/// platform/results#Answers before the close, and after it
/// platform/results#Answers of a withdrawn entry
#[tokio::test]
async fn the_answers_have_a_row_for_each_question_and_show_content_to_who_may_read_it() {
    let published = Published::by_administrator((&four_questions(), 2), &open_window()).await;
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        for (key, response) in [
            ("I1", json!({ "base": { "identifier": "X2" } })),
            ("I2", json!({ "list": { "identifier": ["X2", "X1"] } })),
            ("I3", json!({ "base": { "string": "=1+1" } })),
        ] {
            provatia_kernel_testing::move_to_item(&token, &attempt, key).await;
            respond(&token, &attempt, key, &response).await;
        }
        end(&token, &attempt).await;
    }
    published.final_results(2).await;
    let instance = &published.instance;
    let examination = format!("/v1/examinations/{}", published.examination);
    let withdrawal = format!("{examination}/entries/{}/withdrawal", published.codes[1].0);
    let session = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    let export = async || {
        let path = format!("{examination}/results/answers");
        let exported = instance.get(&path, &session).await;
        assert_eq!(exported.status(), StatusCode::OK, "{}", exported.text());
        exported
    };
    let contents = ["title", "answer", "right_answer"];

    let before = export().await;
    assert_eq!(before.columns(["reference"]).len(), 2 * 4);
    assert_eq!(before.columns(contents), vec![[""; 3]; 2 * 4]);
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let withdrawn = instance
        .post(
            &withdrawal,
            &session,
            &json!({ "reason": "Another person" }),
        )
        .await;
    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());

    let after = export().await;

    assert_eq!(
        after.headers()[CONTENT_TYPE],
        "text/csv; charset=utf-8; header=present"
    );
    assert_eq!(
        after.columns(contents),
        [
            ["labelled", "B", "B"],
            ["shuffled", "Mars, Venus", "Mars, Saturn"],
            ["typed", r#"{"base":{"string":"=1+1"}}"#, "Mars"],
            ["last", "", ""],
        ]
    );
    let judged = [
        "reference",
        "attempt",
        "question",
        "opened",
        "correct",
        "score",
        "maximum",
    ];
    assert_eq!(
        after.columns(judged),
        [
            ["2027-0001", "1", "1", "true", "true", "1", "1"],
            ["2027-0001", "1", "2", "true", "false", "0", "1"],
            ["2027-0001", "1", "3", "true", "false", "0", "1"],
            ["2027-0001", "1", "4", "false", "false", "0", "1"],
        ]
    );
    let trail = async |action: &str| {
        let path = format!("/v1/audit-records?action={action}");
        let records: Value = instance.read(&path, &published.session).await;
        records["data"].as_array().expect("the records").len()
    };
    assert_eq!(trail("examination.export_results").await, 2);
    assert_eq!(trail("content.read").await, 1, "after the close alone");
}
