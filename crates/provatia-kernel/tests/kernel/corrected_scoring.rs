//! Rescoring a delivery with the scoring of another version of its test, and
//! the list of what was corrected since the delivery was created.

use std::collections::BTreeSet;

use provatia_service_testing::content::revised;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::rescoring::{branching, essay_worth};
use crate::results::supply;
use crate::support::documents::{ITEM_TYPE, TEST_TYPE, item, package};
use crate::support::{CandidateAttempt, Checked, TenantClient, float};

/// A test of three choices, `I1` in "Listening" and `I2` and `I3` in
/// "Reading", whose table converts two points to 50, and which is passed
/// from 60.
const TEST: &str = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="SCALED" cardinality="single" base-type="float">
    <qti-interpolation-table>
      <qti-interpolation-table-entry source-value="3" target-value="70"/>
      <qti-interpolation-table-entry source-value="2" target-value="50"/>
      <qti-interpolation-table-entry source-value="0" target-value="31"/>
    </qti-interpolation-table>
  </qti-outcome-declaration>
  <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="LISTENING" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="L" title="Listening" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/one.xml"><qti-weight identifier="W" value="1"/></qti-assessment-item-ref>
    </qti-assessment-section>
    <qti-assessment-section identifier="R" title="Reading" visible="true">
      <qti-time-limits max-time="600"/>
      <qti-assessment-item-ref identifier="I2" href="items/two.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/three.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="LISTENING">
      <qti-sum><qti-test-variables variable-identifier="SCORE" section-identifier="L" weight-identifier="W"/></qti-sum>
    </qti-set-outcome-value>
    <qti-lookup-outcome-value identifier="SCALED">
      <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
    </qti-lookup-outcome-value>
    <qti-set-outcome-value identifier="PASSED">
      <qti-gte><qti-variable identifier="SCALED"/><qti-base-value base-type="float">60</qti-base-value></qti-gte>
    </qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>
"#;

/// What makes [`TEST`] convert two points to 57, and be passed from 55.
const CORRECTED: [(&str, &str); 2] = [
    (
        r#"source-value="2" target-value="50""#,
        r#"source-value="2" target-value="57""#,
    ),
    (">60<", ">55<"),
];

/// `text` with each of `edits` made, what is replaced and what stands in its
/// place.
fn edited(text: &str, edits: &[(&str, &str)]) -> String {
    edits.iter().fold(text.to_owned(), |text, (old, new)| {
        assert!(text.contains(old), "{old} is not in {text}");
        text.replace(old, new)
    })
}

/// The package of the test `test`, with `one` as its first item.
fn package_of(test: String, one: String) -> Vec<(String, Vec<u8>)> {
    let choice = |name: &str| {
        (
            ITEM_TYPE,
            format!("items/{name}.xml"),
            item(name, name, None),
        )
    };
    package(&[
        (TEST_TYPE, "test.xml".to_owned(), test),
        (ITEM_TYPE, "items/one.xml".to_owned(), one),
        choice("two"),
        choice("three"),
        choice("four"),
    ])
}

/// The first item, its answer `correct`.
fn one(correct: &str) -> String {
    let key = "<qti-value>ChoiceB</qti-value>";
    edited(
        &item("one", "one", None),
        &[(key, &format!("<qti-value>{correct}</qti-value>"))],
    )
}

/// An attempt of a delivery of [`TEST`] that answered two of three
/// questions right, the first of them included.
async fn answered() -> CandidateAttempt {
    let attempt =
        CandidateAttempt::start_of_package(&package_of(TEST.to_owned(), one("ChoiceB"))).await;
    answer(&attempt, ["ChoiceB", "ChoiceB", "ChoiceA"]).await;
    attempt
}

/// Answers the three questions of `attempt` with `answers`, the last of which
/// ends it.
async fn answer(attempt: &CandidateAttempt, answers: [&str; 3]) {
    for (key, answer) in ["I1", "I2", "I3"].into_iter().zip(answers) {
        submit(attempt, key, answer).await;
    }
}

/// Answers the question `key`, where `attempt` is, with `answer`, and goes on
/// to the next, if one follows.
async fn submit(attempt: &CandidateAttempt, key: &str, answer: &str) {
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    for taken in [
        attempt.save(key, &format!("save-{key}"), 0, answer).await,
        attempt.submit(key, 1).await,
    ] {
        assert_eq!(taken.status, StatusCode::OK, "{}", taken.text());
    }
    attempt.move_from(key, "next").await;
}

/// The client of the tenant of `attempt`, reading what the tests compare.
async fn reader(attempt: &CandidateAttempt) -> TenantClient {
    let scopes = ["deliveries:read", "events:read", "results:read"];
    attempt.tenant.client_with(&scopes).await
}

/// Imports the package of [`TEST`] with `edits`, its first item with the
/// answer `correct`; returns the test's version.
async fn import(attempt: &CandidateAttempt, edits: &[(&str, &str)], correct: &str) -> i64 {
    let files = package_of(edited(TEST, edits), one(correct));
    let import = attempt.tenant.client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let version = &import.json()["tests"][0]["version"];
    version.as_i64().expect("the test's version")
}

/// Asks to rescore the delivery of `attempt` with `body`.
async fn rescore(attempt: &CandidateAttempt, body: &Value) -> Checked {
    let path = format!("/v1/deliveries/{}/rescoring", attempt.delivery);
    attempt.tenant.client.post_json(&path, body, None).await
}

/// [`rescore`], which the kernel accepts, once the rescoring numbered `ended`
/// of the tenant's has ended.
async fn rescored(attempt: &CandidateAttempt, reader: &TenantClient, body: &Value, ended: usize) {
    let accepted = rescore(attempt, body).await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.text());
    let events = reader
        .events("delivery.rescored", |events| events.len() >= ended)
        .await;
    assert_eq!(events.len(), ended);
}

/// What `reader` reads at `path`.
async fn read(reader: &TenantClient, path: &str) -> Value {
    let response = reader.get(path).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.text());
    response.json()
}

async fn result(reader: &TenantClient, attempt: &CandidateAttempt) -> Value {
    read(reader, &format!("/v1/attempts/{}/result", attempt.id)).await
}

async fn delivery(reader: &TenantClient, attempt: &CandidateAttempt) -> Value {
    read(reader, &format!("/v1/deliveries/{}", attempt.delivery)).await
}

/// The corrected content of the delivery of `attempt`: of each, its kind,
/// title, version, scoring, and differences.
async fn corrected(reader: &TenantClient, attempt: &CandidateAttempt) -> Vec<Value> {
    let path = format!("/v1/deliveries/{}/corrected-content", attempt.delivery);
    let page = read(reader, &path).await;
    page["data"]
        .as_array()
        .expect("the page's data")
        .iter()
        .map(|corrected| {
            json!([
                corrected["kind"],
                corrected["title"],
                corrected["version"],
                corrected["scoring"],
                corrected["differences"],
            ])
        })
        .collect()
}

/// The scaled score, whether it passes, the revision, and the version of the
/// test that scored `result`.
fn scored(result: &Value) -> Value {
    json!([
        result["test_outcomes"]["SCALED"],
        result["test_outcomes"]["PASSED"],
        result["revision"],
        result["scored_test_version"],
    ])
}

fn boolean(value: bool) -> Value {
    json!({ "base": { "boolean": value } })
}

/// kernel/results#Wrong conversion table corrected
/// kernel/results#Result the correction does not change
/// kernel/results#Corrected scoring listed
#[tokio::test]
async fn a_corrected_table_scores_each_result_which_names_it() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let perfect = attempt.start_for("cand-58").await;
    answer(&perfect, ["ChoiceB"; 3]).await;
    let before = result(&reader, &attempt).await;
    assert_eq!(scored(&before), json!([float(50.0), boolean(false), 1, 1]));
    let unnamed = &[(r#"title="Planets""#, r#"title="Planets, corrected""#)];
    assert_eq!(import(&attempt, unnamed, "ChoiceB").await, 2);
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceB").await, 3);

    rescored(&attempt, &reader, &json!({ "test_version": 3 }), 1).await;
    let after = result(&reader, &attempt).await;
    assert_eq!(scored(&after), json!([float(57.0), boolean(true), 2, 3]));
    assert_eq!(after["reason"], "rescored");
    let taken_in = json!([{ "number": 1, "replacements": [], "test_version": 3 }]);
    let change = json!({ "kind": "rescoring", "rescorings": taken_in });
    assert_eq!(after["change"], change);
    assert_eq!(
        after["items"], before["items"],
        "the items stay as they are"
    );
    let unchanged = result(&reader, &perfect).await;
    assert_eq!(
        scored(&unchanged),
        json!([float(70.0), boolean(true), 2, 3])
    );
    let delivered = delivery(&reader, &attempt).await;
    assert_eq!(
        [
            &delivered["test_version"],
            &delivered["scored_test_version"],
            &delivered["replacements"],
            &delivered["accepted_rescorings"],
        ],
        [
            &json!(1),
            &json!(3),
            &json!([]),
            &json!([{ "test_version": 3 }])
        ]
    );
}

/// kernel/results#Corrected test that pins later items
/// kernel/results#Package imported again
/// kernel/results#Correction that a rescoring took
#[tokio::test]
async fn a_corrected_test_scores_with_the_corrected_items_it_pins() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    assert_eq!(corrected(&reader, &attempt).await, Vec::<Value>::new());
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceA").await, 2);
    let test = json!(["test", "Planets", 2, ["conversion_table", "pass_mark"], []]);
    let question = json!(["item", "one", 2, null, []]);
    let mut listed = corrected(&reader, &attempt).await;
    listed.sort_by_key(|corrected| corrected[0] == "item");
    assert_eq!(
        listed,
        [test, question.clone()],
        "of four items one was corrected"
    );
    let path = format!("/v1/deliveries/{}/corrected-content", attempt.delivery);
    let item = result(&reader, &attempt).await["items"][0]["item"].clone();
    let brought = json!([{ "item": item, "version": 2 }]);
    let listed = read(&reader, &path).await;
    let listed = listed["data"].as_array().expect("the page's data");
    let named = json!([{
        "item": item, "version": 2, "title": "one", "changes": ["key"],
    }]);
    assert!(listed.iter().any(|corrected| corrected["items"] == named));

    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 1).await;
    let after = result(&reader, &attempt).await;
    // One point reaches the entry of none.
    assert_eq!(scored(&after), json!([float(31.0), boolean(false), 2, 2]));
    let taken_in = json!([{ "number": 1, "replacements": brought, "test_version": 2 }]);
    let change = json!({ "kind": "rescoring", "rescorings": taken_in });
    assert_eq!(after["change"], change);
    let delivered = delivery(&reader, &attempt).await;
    assert_eq!(delivered["replacements"], brought);
    assert_eq!(
        delivered["accepted_rescorings"],
        json!([{ "test_version": 2 }]),
        "one rescoring was asked for"
    );
    assert_eq!(corrected(&reader, &attempt).await, Vec::<Value>::new());
}

/// kernel/results#Item and test corrected
/// kernel/results#Answers lost of both kinds
#[tokio::test]
async fn a_corrected_test_and_then_a_corrected_item_score_an_attempt_together() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    assert_eq!(corrected(&reader, &attempt).await, Vec::<Value>::new());
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceB").await, 2);
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceA").await, 3);
    let question = json!(["item", "one", 2, null, []]);

    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 1).await;
    let by_table = result(&reader, &attempt).await;
    assert_eq!(scored(&by_table), json!([float(57.0), boolean(true), 2, 2]));
    assert_eq!(by_table["items"][0]["scored_version"], 1);
    assert_eq!(by_table["items"][0]["outcomes"]["SCORE"], float(1.0));
    assert_eq!(corrected(&reader, &attempt).await, [question]);

    let item = by_table["items"][0]["item"].clone();
    let replacement = json!({ "item": item, "version": 2 });
    rescored(&attempt, &reader, &replacement, 2).await;
    let by_both = result(&reader, &attempt).await;
    // One point reaches the entry of none.
    assert_eq!(scored(&by_both), json!([float(31.0), boolean(false), 3, 2]));
    let taken_in = json!([{ "number": 2, "replacements": [replacement] }]);
    let change = json!({ "kind": "rescoring", "rescorings": taken_in });
    assert_eq!(by_both["change"], change);
    let accepted = &delivery(&reader, &attempt).await["accepted_rescorings"];
    assert_eq!(accepted, &json!([{ "test_version": 2 }, replacement]));
    assert_eq!(corrected(&reader, &attempt).await, Vec::<Value>::new());
}

/// kernel/results#Correction that another took back
#[tokio::test]
async fn each_revision_names_the_rescoring_whose_version_of_a_question_it_holds() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let item = result(&reader, &attempt).await["items"][0]["item"].clone();
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceA").await, 2);
    assert_eq!(import(&attempt, &CORRECTED, "ChoiceB").await, 3);
    let question = |version| json!({ "item": item, "version": version });

    let steps = [json!({ "test_version": 2 }), question(3), question(2)];
    for (step, ended) in steps.iter().zip(1..) {
        rescored(&attempt, &reader, step, ended).await;
    }

    let taken_in = [
        json!([{ "number": 1, "replacements": [question(2)], "test_version": 2 }]),
        json!([{ "number": 2, "replacements": [question(3)] }]),
        json!([{ "number": 3, "replacements": [question(2)] }]),
    ];
    for (revision, taken_in) in (2..).zip(taken_in) {
        let path = format!("/v1/attempts/{}/result/revisions/{revision}", attempt.id);
        let revised = read(&reader, &path).await;
        assert_eq!(revised["change"]["rescorings"], taken_in, "{revision}");
    }
}

/// The candidate answers `I1` right, and so passes over `I2`.
///
/// kernel/results#Corrected test of which a candidate passed over a question
#[tokio::test]
async fn a_revision_names_no_version_of_a_question_that_the_candidate_was_not_given() {
    let attempt = CandidateAttempt::start_of_package(&branching()).await;
    let reader = reader(&attempt).await;
    submit(&attempt, "I1", "ChoiceB").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let import = attempt.tenant.client.import(&revised(branching())).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());

    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 1).await;

    let revised = result(&reader, &attempt).await;
    let taken_in = &revised["change"]["rescorings"];
    assert_eq!(taken_in[0]["test_version"], 2, "{taken_in}");
    let items = |of: &Value| -> BTreeSet<String> {
        let items = of.as_array().expect("items").iter();
        items.map(|of| of["item"].to_string()).collect()
    };
    let named = items(&taken_in[0]["replacements"]);
    assert_eq!(named.len(), 2, "{taken_in}");
    assert_eq!(named, items(&revised["items"]));
}

/// A choice, `ChoiceB` right for `points`, the most it gives.
fn worth(name: &str, points: &str) -> String {
    let rule = format!(
        r#"<qti-response-processing><qti-response-condition><qti-response-if><qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match><qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">{points}</qti-base-value></qti-set-outcome-value></qti-response-if></qti-response-condition></qti-response-processing>"#
    );
    edited(
        &item(name, name, None),
        &[
            (
                r#"identifier="SCORE" cardinality="single" base-type="float""#,
                &format!(
                    r#"identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{points}""#
                ),
            ),
            (
                r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#,
                &rule,
            ),
        ],
    )
}

/// The first question was answered wrong and annulled. The corrected test pins
/// a version of it that is worth 2 points, which the candidate has, and also
/// one who ends only then.
///
/// kernel/results#Annulled item that a corrected test pins
#[tokio::test]
async fn a_corrected_test_leaves_an_annulled_question_annulled() {
    let files = package_of(TEST.to_owned(), worth("one", "1"));
    let attempt = CandidateAttempt::start_of_package(&files).await;
    let reader = reader(&attempt).await;
    let open = attempt.start_for("open").await;
    answer(&attempt, ["ChoiceA", "ChoiceB", "ChoiceA"]).await;
    let item = result(&reader, &attempt).await["items"][0]["item"].clone();
    let annulment = json!({ "item": item, "annulled": true });
    rescored(&attempt, &reader, &annulment, 1).await;
    let annulled = result(&reader, &attempt).await;
    assert_eq!(
        scored(&annulled),
        json!([float(50.0), boolean(false), 2, 1])
    );
    let of_no_points = worth("one", "2").replace(r#" normal-maximum="2""#, "");
    for corrected in [worth("one", "2"), of_no_points] {
        let files = package_of(edited(TEST, &CORRECTED), corrected);
        let import = attempt.tenant.client.import(&files).await;
        assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    }

    let refused = rescore(&attempt, &json!({ "test_version": 3 })).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    let detail = &refused.json()["errors"][0]["detail"];
    assert_eq!(
        detail,
        "pins a version of the item one that cannot be annulled, as the item is: \
         the item does not say how many points the outcome SCORE gives at most"
    );
    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 2).await;
    answer(&open, ["ChoiceA", "ChoiceB", "ChoiceA"]).await;
    let by_the_first = json!([{ "item": item, "rescoring": 1 }]);
    for (attempt, revision) in [(&attempt, 3), (&open, 1)] {
        let by_test = result(&reader, attempt).await;
        let expected = json!([float(70.0), boolean(true), revision, 2]);
        assert_eq!(scored(&by_test), expected);
        assert_eq!(by_test["annulled_items"], by_the_first);
    }
    let version_2 = json!({ "item": item, "version": 2 });
    rescored(&attempt, &reader, &version_2, 3).await;
    let by_item = result(&reader, &attempt).await;
    assert_eq!(scored(&by_item), json!([float(31.0), boolean(false), 4, 2]));
    assert_eq!(by_item["annulled_items"], json!([]));
    assert_eq!(
        delivery(&reader, &attempt).await["accepted_rescorings"],
        json!([annulment, { "test_version": 2 }, version_2])
    );
}

/// A test out of 100 whose first question turns out to be worth 1 point and
/// not 3: who has every answer right keeps 100, and who has it wrong has two
/// of three points, no longer two of five. Its section declares the points it
/// gives at most, so the question goes with the test that counts them anew.
///
/// kernel/results#Question worth other points
/// kernel/results#Corrected test that counts other points
#[tokio::test]
async fn a_question_worth_other_points_goes_with_the_test_that_counts_them() {
    let files = |points: &str| {
        let most = format!(r#"base-type="float" normal-maximum="{points}"/>"#);
        let share = r#"<qti-set-outcome-value identifier="SCALED"><qti-divide><qti-product><qti-base-value base-type="float">100</qti-base-value><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-product><qti-sum><qti-outcome-maximum outcome-identifier="SCORE"/></qti-sum></qti-divide></qti-set-outcome-value>"#;
        let edits = [
            (
                r#"identifier="LISTENING" cardinality="single" base-type="float"/>"#,
                &*format!(r#"identifier="LISTENING" cardinality="single" {most}"#),
            ),
            (
                r#"<qti-lookup-outcome-value identifier="SCALED">
      <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
    </qti-lookup-outcome-value>"#,
                share,
            ),
        ];
        package(&[
            (TEST_TYPE, "test.xml".to_owned(), edited(TEST, &edits)),
            (ITEM_TYPE, "items/one.xml".to_owned(), worth("one", points)),
            (ITEM_TYPE, "items/two.xml".to_owned(), worth("two", "1")),
            (ITEM_TYPE, "items/three.xml".to_owned(), worth("three", "1")),
        ])
    };
    let all_right = CandidateAttempt::start_of_package(&files("3")).await;
    let reader = reader(&all_right).await;
    answer(&all_right, ["ChoiceB"; 3]).await;
    let one_wrong = all_right.start_for("cand-58").await;
    answer(&one_wrong, ["ChoiceA", "ChoiceB", "ChoiceB"]).await;
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        json!([
            result["test_outcomes"]["SCALED"]["base"]["float"],
            result["test_outcomes"]["LISTENING"]["base"]["float"],
            result["revision"],
            result["items"][0]["scored_version"],
        ])
    };
    assert_eq!(read(&all_right).await, json!([100.0, 3.0, 1, 1]));
    assert_eq!(read(&one_wrong).await, json!([40.0, 0.0, 1, 1]));

    let import = all_right.tenant.client.import(&files("1")).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let mut listed = corrected(&reader, &all_right).await;
    listed.sort_by_key(|corrected| corrected[0] == "item");
    let points = json!([{ "kind": "points" }]);
    assert_eq!(
        listed,
        [
            json!(["test", "Planets", 2, [], []]),
            json!(["item", "one", 2, null, points])
        ]
    );
    let item = &result(&reader, &all_right).await["items"][0]["item"];
    let refused = rescore(&all_right, &json!({ "item": item, "version": 2 })).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json()["errors"][0]["field"], "/version");

    rescored(&all_right, &reader, &json!({ "test_version": 2 }), 1).await;
    assert_eq!(read(&all_right).await, json!([100.0, 1.0, 2, 2]));
    assert_eq!(read(&one_wrong).await, json!([200.0 / 3.0, 0.0, 2, 2]));

    let earlier = rescore(&all_right, &json!({ "test_version": 1 })).await;
    assert_eq!(earlier.status, StatusCode::UNPROCESSABLE_ENTITY);
    let errors = &earlier.json()["errors"];
    assert_eq!(errors[0]["field"], "/test_version", "{errors}");
    let detail = errors[0]["detail"].as_str().expect("the detail");
    assert!(detail.contains("the item one"), "{detail}");
}

/// A test of 22 points, an essay of 10, a question of 2, and one of 5 that
/// counts twice, whose essay is corrected to be worth 8, so that it has 20.
///
/// kernel/results#Total of a test whose essay is worth less
#[tokio::test]
async fn a_total_counts_no_mark_given_out_of_other_points_than_the_corrected_test_gives() {
    let files = |essay: &str, total: &str| {
        let test = format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{total}"/>
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/essay.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/two.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/three.xml"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-sum><qti-test-variables variable-identifier="SCORE" weight-identifier="W"/></qti-sum>
    </qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>
"#
        );
        package(&[
            (TEST_TYPE, "test.xml".to_owned(), test),
            (ITEM_TYPE, "items/essay.xml".to_owned(), essay_worth(essay)),
            (ITEM_TYPE, "items/two.xml".to_owned(), worth("two", "2")),
            (ITEM_TYPE, "items/three.xml".to_owned(), worth("three", "5")),
        ])
    };
    let all_right = CandidateAttempt::start_of_package(&files("10", "22")).await;
    let reader = reader(&all_right).await;
    let scorer = all_right.tenant.client_with(&["results:score"]).await;
    let one_wrong = all_right.start_for("cand-58").await;
    let written = json!({ "RESPONSE": { "base": { "string": "Iron oxide covers it." } } });
    for (attempt, second, mark) in [(&all_right, "ChoiceB", 10.0), (&one_wrong, "ChoiceA", 8.0)] {
        assert_eq!(attempt.item().await.status, StatusCode::OK);
        for taken in [
            attempt.save_responses("I1", "save-I1", 0, &written).await,
            attempt.submit("I1", 1).await,
        ] {
            assert_eq!(taken.status, StatusCode::OK, "{}", taken.text());
        }
        attempt.move_from("I1", "next").await;
        submit(attempt, "I2", second).await;
        submit(attempt, "I3", "ChoiceB").await;
        let supplied = supply(&scorer, attempt, "SCORE", float(mark)).await;
        assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    }
    let read = async |attempt: &CandidateAttempt| {
        let result = result(&reader, attempt).await;
        json!([
            result["status"],
            result["test_outcomes"]["SCORE"]["base"]["float"],
            result["unsettled_outcomes"],
        ])
    };
    assert_eq!(read(&all_right).await, json!(["final", 22.0, []]));
    assert_eq!(read(&one_wrong).await, json!(["final", 18.0, []]));

    let import = all_right.tenant.client.import(&files("8", "20")).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    rescored(&all_right, &reader, &json!({ "test_version": 2 }), 1).await;

    for (attempt, mark, without, total) in
        [(&all_right, 8.0, 12.0, 20.0), (&one_wrong, 6.0, 10.0, 16.0)]
    {
        let awaits = json!(["pending_external_scoring", without, ["SCORE"]]);
        assert_eq!(read(attempt).await, awaits);
        let marked = supply(&scorer, attempt, "SCORE", float(mark)).await;
        assert_eq!(marked.status, StatusCode::OK, "{}", marked.text());
        assert_eq!(read(attempt).await, json!(["final", total, []]));
    }
}

/// kernel/results#Question a candidate never reached
#[tokio::test]
async fn a_result_without_the_corrected_question_gains_no_revision() {
    let short =
        CandidateAttempt::start_of_package(&package_of(TEST.to_owned(), one("ChoiceB"))).await;
    let reader = reader(&short).await;
    submit(&short, "I1", "ChoiceB").await;
    assert_eq!(short.end().await.status, StatusCode::OK);
    let whole = short.start_for("cand-58").await;
    answer(&whole, ["ChoiceB"; 3]).await;
    let client = &short.tenant.client;
    let three = result(&reader, &whole).await["items"][2]["item"].clone();
    let root = client
        .import(&package_of(TEST.to_owned(), one("ChoiceB")))
        .await
        .json()["root"]
        .clone();
    let corrected = item("three", "three, corrected", None);
    let [id, root] = [&three, &root].map(|id| id.as_str().expect("an identifier"));
    let path = "items/three.xml";
    let stored = client
        .create_version(id, root, path, &corrected, None)
        .await;
    assert_eq!(stored.status, StatusCode::CREATED, "{}", stored.text());
    let replacement = json!({ "item": three, "version": stored.json()["version"] });

    rescored(&short, &reader, &replacement, 1).await;

    assert_eq!(result(&reader, &whole).await["revision"], 2);
    assert_eq!(result(&reader, &short).await["revision"], 1);
}

/// The test counts the right answers, which no outcome of an item holds: the
/// scoring of its later version counts them by the key corrected before it.
#[tokio::test]
async fn a_corrected_scoring_counts_the_right_answers_by_the_key_corrected_before() {
    let counting = (
        r#"<qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>"#,
        "<qti-number-correct/>",
    );
    let files = package_of(edited(TEST, &[counting]), one("ChoiceB"));
    let attempt = CandidateAttempt::start_of_package(&files).await;
    answer(&attempt, ["ChoiceA", "ChoiceB", "ChoiceA"]).await;
    let reader = reader(&attempt).await;
    let [table, mark] = CORRECTED;
    assert_eq!(
        import(&attempt, &[counting, table, mark], "ChoiceA").await,
        2
    );
    let before = result(&reader, &attempt).await;
    assert_eq!(before["test_outcomes"]["SCALED"], float(31.0), "one right");

    let item = &before["items"][0]["item"];
    let replacement = json!({ "item": item, "version": 2 });
    rescored(&attempt, &reader, &replacement, 1).await;
    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 2).await;

    let after = result(&reader, &attempt).await;
    assert_eq!(after["test_outcomes"]["SCALED"], float(57.0), "two right");
}

/// kernel/results#Corrected test with other questions
/// kernel/results#Outcome gone
#[tokio::test]
async fn a_test_that_differs_in_more_than_its_scoring_scores_nothing() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let [table, mark] = CORRECTED;
    let other = [
        table,
        mark,
        (r#"href="items/one.xml""#, r#"href="items/four.xml""#),
        (r#"max-time="600""#, r#"max-time="900""#),
    ];
    assert_eq!(import(&attempt, &other, "ChoiceB").await, 2);
    let refused = rescore(&attempt, &json!({ "test_version": 2 })).await;
    let error = |detail: &str| json!({ "field": "/test_version", "detail": detail });
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.code(), "invalid_request");
    assert_eq!(
        refused.json()["errors"],
        json!([
            error("changes the questions of Listening"),
            error("changes the time limit of Reading"),
        ])
    );
    let differences = json!([
        { "kind": "questions", "place": "Listening" },
        { "kind": "time_limit", "place": "Reading" },
    ]);
    let listed = json!([
        "test",
        "Planets",
        2,
        ["conversion_table", "pass_mark"],
        differences
    ]);
    assert_eq!(corrected(&reader, &attempt).await, [listed]);

    let renamed = [("LISTENING", "HEARING")];
    assert_eq!(import(&attempt, &renamed, "ChoiceB").await, 3);
    let refused = rescore(&attempt, &json!({ "test_version": 3 })).await;
    let missing = error("does not declare the outcome LISTENING");
    assert_eq!(refused.json()["errors"], json!([missing]));

    for (version, detail) in [
        (
            1,
            "is the version of the test whose scoring the delivery has",
        ),
        (4, "has no version 4"),
    ] {
        let refused = rescore(&attempt, &json!({ "test_version": version })).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(refused.text().contains(detail), "{}", refused.text());
    }
    let both = json!({ "test_version": 2, "item": "itm_1", "version": 2 });
    assert_eq!(rescore(&attempt, &both).await.code(), "invalid_request");
    let kept = result(&reader, &attempt).await;
    assert_eq!(scored(&kept), json!([float(50.0), boolean(false), 1, 1]));
}

/// kernel/results#Test with other questions and the same scoring
/// kernel/results#Question with another response
/// kernel/results#Question without its score
#[tokio::test]
async fn a_correction_is_listed_with_what_a_rescoring_would_be_refused_for() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let exchanged = [(r#"href="items/one.xml""#, r#"href="items/four.xml""#)];
    let declared = "<qti-response-declaration ";
    let further = r#"<qti-response-declaration identifier="NOTE" cardinality="single" base-type="string"/><qti-response-declaration "#;
    let another = edited(&one("ChoiceB"), &[(declared, further)]);
    let files = package_of(edited(TEST, &exchanged), another);
    let import = attempt.tenant.client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let differences = json!([{ "kind": "responses" }]);
    let question = json!(["item", "one", 2, null, differences]);
    assert_eq!(corrected(&reader, &attempt).await, [question]);
    let item = &result(&reader, &attempt).await["items"][0]["item"];
    let refused = rescore(&attempt, &json!({ "item": item, "version": 2 })).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json()["errors"][0]["field"], "/version");

    let by_match = r#"<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>"#;
    let edits = [(r#""SCORE""#, r#""POINTS""#), (by_match, "")];
    let renamed = edited(&one("ChoiceB"), &edits);
    let files = package_of(edited(TEST, &exchanged), renamed);
    let import = attempt.tenant.client.import(&files).await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    let differences = json!([{ "kind": "outcome_missing", "place": "SCORE" }]);
    let question = json!(["item", "one", 3, null, differences]);
    assert_eq!(corrected(&reader, &attempt).await, [question]);
}

#[tokio::test]
async fn a_corrected_item_that_the_test_pins_in_two_versions_is_listed_once() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let client = &attempt.tenant.client;
    let id = result(&reader, &attempt).await["items"][0]["item"].clone();
    let id = id.as_str().expect("the item's identifier");
    let package = package_of(TEST.to_owned(), one("ChoiceB"));
    let root = client.import(&package).await.json()["root"].clone();
    let root = root.as_str().expect("the import names its root");
    let revise = async |path: &str, document: &str| {
        let revised = client.create_version(id, root, path, document, None).await;
        assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    };
    revise("items/later.xml", &one("ChoiceA")).await;
    let twice = [
        (r#"identifier="planets""#, r#"identifier="twice""#),
        ("items/two.xml", "items/later.xml"),
    ];
    let test = client
        .create_content(root, "twice.xml", &edited(TEST, &twice), None)
        .await
        .created_id();
    let delivery = client.deliver_test(&test).await;
    let declared = "<qti-response-declaration ";
    let further = r#"<qti-response-declaration identifier="NOTE" cardinality="single" base-type="string"/><qti-response-declaration "#;
    revise(
        "items/latest.xml",
        &edited(&one("ChoiceA"), &[(declared, further)]),
    )
    .await;
    let path = format!("/v1/deliveries/{delivery}/corrected-content");
    let listed = read(&reader, &path).await["data"].take();
    assert_eq!(listed.as_array().map(Vec::len), Some(1), "{listed}");
    assert_eq!(
        (&listed[0]["version"], &listed[0]["differences"]),
        (&json!(3), &json!([{ "kind": "responses" }]))
    );
}

/// The corrected content of a delivery reaches its reader page after page,
/// the latest stored first, and none of it twice, though the item at the end
/// of a page gains a version before the next is read.
///
/// kernel/results#Item corrected again between two pages
#[tokio::test]
async fn corrected_content_is_listed_by_pages_the_latest_first() {
    let attempt = answered().await;
    let reader = reader(&attempt).await;
    let client = &attempt.tenant.client;
    let items = result(&reader, &attempt).await["items"].clone();
    let root = client
        .import(&package_of(TEST.to_owned(), one("ChoiceB")))
        .await
        .json()["root"]
        .clone();
    let root = root.as_str().expect("the import names its root");
    let correct = async |place: usize, name: &str, title: &str| {
        let id = items[place]["item"]
            .as_str()
            .expect("the item's identifier");
        let path = format!("items/{name}.xml");
        let corrected = item(name, title, None);
        let revised = client
            .create_version(id, root, &path, &corrected, None)
            .await;
        assert_eq!(revised.status, StatusCode::CREATED, "{}", revised.text());
    };
    let mut stored = Vec::new();
    for (place, name) in ["one", "two", "three"].into_iter().enumerate() {
        let title = format!("{name}, corrected");
        correct(place, name, &title).await;
        stored.insert(0, title);
    }
    let path = format!(
        "/v1/deliveries/{}/corrected-content?limit=2",
        attempt.delivery
    );
    let first = read(&reader, &path).await;
    let cursor = first["next_cursor"].as_str().expect("another page follows");
    correct(1, "two", "two, corrected again").await;
    let second = read(&reader, &format!("{path}&cursor={cursor}")).await;
    assert_eq!(second["next_cursor"], Value::Null);
    let titles: Vec<&str> = [&first, &second]
        .into_iter()
        .flat_map(|page| page["data"].as_array().expect("the page's data"))
        .map(|corrected| corrected["title"].as_str().expect("a title"))
        .collect();
    assert_eq!(titles, stored);
}

/// kernel/results#Attempt open while the test is corrected
#[tokio::test]
async fn an_open_attempt_is_scored_by_the_corrected_table_once_it_completes() {
    let open =
        CandidateAttempt::start_of_package(&package_of(TEST.to_owned(), one("ChoiceB"))).await;
    let reader = reader(&open).await;
    let edits = [
        CORRECTED[0],
        CORRECTED[1],
        (r#"title="Planets""#, r#"title="Planets, corrected""#),
    ];
    assert_eq!(import(&open, &edits, "ChoiceB").await, 2);
    rescored(&open, &reader, &json!({ "test_version": 2 }), 1).await;
    let later = open.start_for("cand-58").await;
    let shown = [open.item().await.json(), later.item().await.json()];
    assert_eq!(shown[0]["test_title"], shown[1]["test_title"]);
    for attempt in [&open, &later] {
        answer(attempt, ["ChoiceB", "ChoiceB", "ChoiceA"]).await;
        let result = result(&reader, attempt).await;
        assert_eq!(scored(&result), json!([float(57.0), boolean(true), 1, 2]));
        assert_eq!(result["items"][0]["delivered_version"], 1);
    }
}

/// kernel/results#Route of a corrected test
#[tokio::test]
async fn a_corrected_weight_changes_the_score_and_not_the_route_taken() {
    let branch = r#"<qti-branch-rule target="I3"><qti-lt><qti-variable identifier="I1.SCORE" weight-identifier="W"/><qti-base-value base-type="float">2</qti-base-value></qti-lt></qti-branch-rule><qti-weight identifier="W" value="1"/>"#;
    let weight = r#"<qti-weight identifier="W" value="1"/>"#;
    let staged = edited(TEST, &[(weight, branch)]);
    let heavier = edited(
        &staged,
        &[(weight, r#"<qti-weight identifier="W" value="2"/>"#)],
    );
    let attempt = CandidateAttempt::start_of_package(&package_of(staged, one("ChoiceB"))).await;
    let reader = reader(&attempt).await;
    submit(&attempt, "I1", "ChoiceB").await;
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let route = |result: &Value| -> Vec<Value> {
        let items = result["items"].as_array().expect("the result's items");
        items.iter().map(|item| item["key"].clone()).collect()
    };
    let before = result(&reader, &attempt).await;
    assert_eq!(before["test_outcomes"]["LISTENING"], float(1.0));
    assert_eq!(route(&before), [json!("I1"), json!("I3")]);
    let import = attempt
        .tenant
        .client
        .import(&package_of(heavier, one("ChoiceB")))
        .await;
    assert_eq!(import.status, StatusCode::CREATED, "{}", import.text());
    assert_eq!(corrected(&reader, &attempt).await[0][3], json!(["weight"]));

    rescored(&attempt, &reader, &json!({ "test_version": 2 }), 1).await;
    let after = result(&reader, &attempt).await;
    assert_eq!(after["test_outcomes"]["LISTENING"], float(2.0));
    assert_eq!(route(&after), route(&before));
}

/// kernel/results#Weight taken out, and given again with another outcome
#[tokio::test]
async fn a_weight_and_an_outcome_are_taken_out_and_added_by_a_corrected_scoring() {
    let weight = r#"<qti-weight identifier="W" value="1"/>"#;
    let twice = (weight, r#"<qti-weight identifier="W" value="2"/>"#);
    let files = package_of(edited(TEST, &[twice]), one("ChoiceB"));
    let attempt = CandidateAttempt::start_of_package(&files).await;
    answer(&attempt, ["ChoiceB", "ChoiceB", "ChoiceA"]).await;
    let reader = reader(&attempt).await;
    let outcomes = async || {
        let result = result(&reader, &attempt).await;
        ["LISTENING", "LEVEL"].map(|outcome| result["test_outcomes"][outcome].clone())
    };
    assert_eq!(outcomes().await, [float(2.0), json!(null)]);

    let passed = r#"<qti-outcome-declaration identifier="PASSED""#;
    let level = format!(
        r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="float"><qti-default-value><qti-value>3</qti-value></qti-default-value></qti-outcome-declaration>{passed}"#
    );
    let with_level = (passed, level.as_str());
    let versions = [
        (vec![(weight, "")], [float(1.0), json!(null)]),
        (vec![twice, with_level], [float(2.0), float(3.0)]),
        (vec![(weight, ""), with_level], [float(1.0), float(3.0)]),
        (vec![twice], [float(2.0), json!(null)]),
    ];
    for (rescorings, (edits, expected)) in versions.into_iter().enumerate() {
        let version = import(&attempt, &edits, "ChoiceB").await;
        let listed = corrected(&reader, &attempt).await;
        let row = json!(["test", "Planets", version, ["weight"], []]);
        assert_eq!(listed, [row], "{edits:?}");
        let body = json!({ "test_version": version });
        rescored(&attempt, &reader, &body, rescorings + 1).await;
        assert_eq!(outcomes().await, expected, "{edits:?}");
    }
}

/// kernel/results#Category or mapping of a question taken out, given again, and changed
#[tokio::test]
async fn a_category_and_a_mapping_are_taken_out_given_again_and_changed_by_a_corrected_scoring() {
    let counted = r#"variable-identifier="SCORE" section-identifier="L" weight-identifier="W""#;
    let plain = r#"identifier="I1" href="items/one.xml">"#;
    let cases = [
        (
            r#"variable-identifier="SCORE" include-category="ears""#,
            r#"identifier="I1" category="ears" href="items/one.xml">"#,
            r#"identifier="I1" category="eyes" href="items/one.xml">"#,
        ),
        (
            r#"variable-identifier="POINTS""#,
            r#"identifier="I1" href="items/one.xml"><qti-variable-mapping source-identifier="SCORE" target-identifier="POINTS"/>"#,
            r#"identifier="I1" href="items/one.xml"><qti-variable-mapping source-identifier="SCORE" target-identifier="MARKS"/>"#,
        ),
    ];
    for (counts, named, other) in cases {
        let edits = |reference| [(counted, counts), (plain, reference)];
        let files = package_of(edited(TEST, &edits(named)), one("ChoiceB"));
        let attempt = CandidateAttempt::start_of_package(&files).await;
        answer(&attempt, ["ChoiceB", "ChoiceB", "ChoiceA"]).await;
        let reader = reader(&attempt).await;
        let counted =
            async || result(&reader, &attempt).await["test_outcomes"]["LISTENING"].clone();
        assert_eq!(counted().await, float(1.0), "{counts}");
        let nothing = json!({ "base": null });
        let later = [
            (1, plain, &nothing),
            (2, other, &nothing),
            (3, named, &float(1.0)),
            (4, other, &nothing),
        ];
        for (ended, reference, expected) in later {
            let version = import(&attempt, &edits(reference), "ChoiceB").await;
            let listed = corrected(&reader, &attempt).await;
            assert_eq!(listed, [json!(["test", "Planets", version, [], []])]);
            let body = json!({ "test_version": version });
            rescored(&attempt, &reader, &body, ended).await;
            assert_eq!(counted().await, *expected, "{reference}");
        }
    }
}

/// A score an external scorer gave the test stays when its scoring is
/// corrected.
#[tokio::test]
async fn a_score_given_for_the_test_survives_its_corrected_scoring() {
    let given = [(
        "  <qti-test-part ",
        r#"  <qti-outcome-declaration identifier="GIVEN" cardinality="single" base-type="float" external-scored="human"/>
  <qti-test-part "#,
    )];
    let files = package_of(edited(TEST, &given), one("ChoiceB"));
    let attempt = CandidateAttempt::start_of_package_delivered_with(&files, &json!({})).await;
    let reader = reader(&attempt).await;
    answer(&attempt, ["ChoiceB", "ChoiceB", "ChoiceA"]).await;
    let scores = json!({
        "scorer": "rater-7",
        "scores": [{ "outcome": "GIVEN", "value": float(3.0) }],
    });
    let path = format!("/v1/attempts/{}/result/scores", attempt.id);
    let supplied = attempt.tenant.client.post_json(&path, &scores, None).await;
    assert_eq!(supplied.status, StatusCode::OK, "{}", supplied.text());
    let edits = [CORRECTED[0], CORRECTED[1], given[0]];
    let version = import(&attempt, &edits, "ChoiceB").await;
    rescored(&attempt, &reader, &json!({ "test_version": version }), 1).await;
    let result = result(&reader, &attempt).await;
    assert_eq!(scored(&result), json!([float(57.0), boolean(true), 3, 2]));
    assert_eq!(result["test_outcomes"]["GIVEN"], float(3.0));
    assert_eq!(result["status"], "final");
}
