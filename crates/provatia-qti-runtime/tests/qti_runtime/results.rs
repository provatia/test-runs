//! The results of the items of an adaptive section, in the JSON form CAT 1.0
//! prescribes.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, Single, VariableValue};
use provatia_qti_runtime::{Move, StageOutcomes, TestSession};

use serde_json::{Value as Json, json};

use crate::support::{
    adaptive_section, at, choice, identifiers, item_ref, key, points, test, test_part, test_with,
};

/// The JSON type of a field of an item result.
#[derive(Debug, Clone, Copy)]
enum Kind {
    String,
    Integer,
    Number,
    /// An array of strings.
    Strings,
    /// An object of the class of this table.
    Object(&'static [Field]),
    /// An array of objects of the class of this table.
    Objects(&'static [Field]),
}

/// A field of a class of the item results, as the CAT 1.0 implementation
/// guide, section 4.3.3, and the REST binding, sections 5.3.1 to 5.3.13,
/// tabulate it: its name, whether a result must hold it, and its type.
#[derive(Debug, Clone, Copy)]
struct Field {
    name: &'static str,
    required: bool,
    kind: Kind,
}

/// `name`, of `kind`, which a result must hold.
const fn required(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        required: true,
        kind,
    }
}

/// `name`, of `kind`, which a result may hold.
const fn optional(name: &'static str, kind: Kind) -> Field {
    Field {
        name,
        required: false,
        kind,
    }
}

/// `Value` (binding, table 5.3.13).
const VALUE: &[Field] = &[
    optional("fieldIdentifier", Kind::String),
    optional("baseType", Kind::String),
    required("value", Kind::String),
];

/// `CandidateResponse` and `CorrectResponse` (binding, tables 5.3.1 and
/// 5.3.3).
const RESPONSE_VALUE: &[Field] = &[
    optional("interpretation", Kind::String),
    optional("value", Kind::Objects(VALUE)),
];

/// `ResponseVariable` (binding, table 5.3.9): `candidateResponse` is
/// required, where the guide makes it conditionally required.
const RESPONSE_VARIABLE: &[Field] = &[
    required("identifier", Kind::String),
    required("cardinality", Kind::String),
    optional("baseType", Kind::String),
    optional("choiceSequence", Kind::Strings),
    optional("correctResponse", Kind::Object(RESPONSE_VALUE)),
    required("candidateResponse", Kind::Object(RESPONSE_VALUE)),
];

/// `TemplateVariable` (guide, section 4.3.3; binding, table 5.3.11).
const TEMPLATE_VARIABLE: &[Field] = &[
    required("identifier", Kind::String),
    required("cardinality", Kind::String),
    optional("baseType", Kind::String),
    optional("value", Kind::Objects(VALUE)),
];

/// `OutcomeVariable` (guide, section 4.3.3; binding, table 5.3.6).
const OUTCOME_VARIABLE: &[Field] = &[
    required("identifier", Kind::String),
    required("cardinality", Kind::String),
    optional("baseType", Kind::String),
    optional("view", Kind::Strings),
    optional("interpretation", Kind::String),
    optional("longInterpretation", Kind::String),
    optional("normalMaximum", Kind::Number),
    optional("normalMinimum", Kind::Number),
    optional("masteryValue", Kind::Number),
    optional("value", Kind::Objects(VALUE)),
];

/// `ItemResult` (binding, table 5.3.4, which the guide's table of section
/// 4.3.3 matches but for `candidateComment`, which only the binding has, and
/// `contextVariables`, which only the guide has; the binding decides, as
/// `conformance/README.md` states): `sequenceIndex` is required of an item
/// presented.
const ITEM_RESULT: &[Field] = &[
    required("identifier", Kind::String),
    required("sequenceIndex", Kind::Integer),
    required("datestamp", Kind::String),
    required("sessionStatus", Kind::String),
    optional("responseVariables", Kind::Objects(RESPONSE_VARIABLE)),
    optional("templateVariables", Kind::Objects(TEMPLATE_VARIABLE)),
    optional("outcomeVariables", Kind::Objects(OUTCOME_VARIABLE)),
    optional("candidateComment", Kind::String),
];

/// Checks `object`, at `path`, against the field table `fields`: it holds
/// every field required, no field the table lacks, and each of the type the
/// table gives.
fn check(object: &Json, fields: &[Field], path: &str) {
    let members = object
        .as_object()
        .unwrap_or_else(|| panic!("{path} is an object"));
    for name in members.keys() {
        assert!(
            fields.iter().any(|field| field.name == name),
            "{path} holds {name}, which its table lacks"
        );
    }
    for field in fields {
        let path = format!("{path}.{}", field.name);
        let Some(value) = members.get(field.name) else {
            assert!(!field.required, "{path} is required");
            continue;
        };
        match field.kind {
            Kind::String => assert!(value.is_string(), "{path} is a string"),
            Kind::Integer => assert!(value.is_u64(), "{path} is a non-negative integer"),
            Kind::Number => assert!(value.is_number(), "{path} is a number"),
            Kind::Strings => assert!(
                value
                    .as_array()
                    .is_some_and(|values| values.iter().all(Json::is_string)),
                "{path} is an array of strings"
            ),
            Kind::Object(class) => check(value, class, &path),
            Kind::Objects(class) => {
                let values = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path} is an array"));
                for (index, value) in values.iter().enumerate() {
                    check(value, class, &format!("{path}[{index}]"));
                }
            }
        }
    }
}

/// The identifiers of the variables `result` lists under `member`.
fn variables<'r>(result: &'r Json, member: &str) -> Vec<&'r str> {
    result[member]
        .as_array()
        .map_or_else(Vec::new, |variables| {
            variables
                .iter()
                .filter_map(|variable| variable["identifier"].as_str())
                .collect()
        })
}

/// qti/test-processing#Results of a two-item stage
/// qti/test-processing#Comment on an item of a stage
///
/// The test of interpretation INT-060 of the conformance suite.
#[test]
fn the_item_results_follow_the_field_tables_of_the_guide_and_the_binding() {
    let content = test_with("adaptive-section/two-stages", |test| {
        test.replace(
            r#"navigation-mode="linear" submission-mode="individual">"#,
            r#"navigation-mode="linear" submission-mode="individual">
                 <qti-item-session-control allow-comment="true"/>"#,
        )
    });
    let s1 = Identifier::from_static("S1");
    let mut session = TestSession::new(&content, at(0), 1);
    session
        .stage(
            &content,
            at(1_000),
            &s1,
            &identifiers(&["q3", "q5"]),
            StageOutcomes::default(),
        )
        .expect("q3 and q5 are in the pool");
    session.begin(&content, at(2_000)).expect("q3 begins");
    session
        .respond(&content, at(3_000), &key("q3"), choice("B"))
        .expect("q3 takes a response");
    session
        .comment(&content, at(3_500), &key("q3"), "Two answers look right.")
        .expect("q3 takes a comment");
    session
        .submit(&content, at(4_000), &key("q3"))
        .expect("q3 is submitted");
    session
        .navigate(&content, at(5_000), Move::Next)
        .expect("q5 follows");
    session.begin(&content, at(5_000)).expect("q5 begins");
    session
        .navigate(&content, at(6_000), Move::Next)
        .expect("q5 may be skipped");
    let request = session
        .stage_request(&content)
        .expect("the stage is exhausted");
    let results = session
        .item_results(&content, &request)
        .expect("the times are in range");
    let results = results.as_array().expect("the results are an array");
    assert_eq!(results.len(), 2, "a result for each item presented");
    for (index, result) in results.iter().enumerate() {
        check(result, ITEM_RESULT, &format!("itemResult[{index}]"));
    }
    let (answered, skipped) = (&results[0], &results[1]);
    assert_eq!(
        (
            &answered["identifier"],
            &answered["sequenceIndex"],
            &answered["sessionStatus"],
            &answered["datestamp"]
        ),
        (
            &json!("q3"),
            &json!(1),
            &json!("final"),
            &json!("2026-01-05T09:00:04Z")
        ),
        "the time of the submission ends its interaction"
    );
    assert_eq!(answered.get("candidateComment"), None);
    assert_eq!(variables(answered, "responseVariables"), ["RESPONSE"]);
    assert_eq!(
        variables(answered, "outcomeVariables"),
        ["numAttempts", "duration", "completionStatus", "SCORE"]
    );
    assert_eq!(
        answered["responseVariables"][0]["candidateResponse"],
        json!({ "value": [{ "value": "B" }] })
    );
    assert_eq!(
        answered["outcomeVariables"][3],
        json!({ "identifier": "SCORE", "cardinality": "single", "baseType": "float", "value": [{ "value": "1" }] })
    );
    assert_eq!(
        (
            &skipped["identifier"],
            &skipped["sequenceIndex"],
            &skipped["sessionStatus"],
            &skipped["datestamp"]
        ),
        (
            &json!("q5"),
            &json!(2),
            &json!("initial"),
            &json!("2026-01-05T09:00:06Z")
        ),
        "a skipped item reports the time it was skipped"
    );
    assert_eq!(variables(skipped, "responseVariables"), Vec::<&str>::new());
    assert_eq!(
        variables(skipped, "outcomeVariables"),
        ["numAttempts", "duration", "completionStatus"],
        "a skipped item reports no SCORE"
    );
}

#[test]
fn the_result_of_an_item_answered_holds_its_template_variables_order_and_correct_response() {
    let pool = adaptive_section("A", "", &item_ref("Q", ""));
    let content = points(&[test_part("P1", ["linear", "individual"], &pool)]);
    let mut session = TestSession::new(&content, at(0), 1);
    let (section, stage) = (Identifier::from_static("A"), identifiers(&["Q"]));
    session
        .stage(&content, at(0), &section, &stage, StageOutcomes::default())
        .expect("Q is in the pool");
    session.begin(&content, at(0)).expect("Q begins");
    session
        .respond(&content, at(0), &key("Q"), choice("A"))
        .expect("Q takes a response");
    session
        .navigate(&content, at(0), Move::Next)
        .expect("the stage is exhausted");
    let request = session.stage_request(&content).expect("A is awaited");
    let results = session
        .item_results(&content, &request)
        .expect("the times are in range");
    check(&results[0], ITEM_RESULT, "itemResult[0]");
    let response = &results[0]["responseVariables"][0];
    assert_eq!(
        response["correctResponse"],
        json!({ "value": [{ "value": "B" }] })
    );
    assert_eq!(response["choiceSequence"], json!(["A", "B"]));
    assert_eq!(
        results[0]["templateVariables"],
        json!([{ "identifier": "POINTS", "cardinality": "single", "baseType": "integer", "value": [{ "value": "1" }] }])
    );
}

/// The candidate answers each item `B`, for 1 point, and leaves it by the move
/// that asks for the next stage; where they can go back, they change the first
/// answer to `A`, for none.
///
/// qti/test-processing#Results of an item left open in nonlinear mode
#[test]
fn an_answer_left_by_a_move_is_reported_scored_in_every_part_and_may_change_in_a_nonlinear_one() {
    let pool = ["Q1", "Q2"].map(|item| item_ref(item, "")).concat();
    let section = Identifier::from_static("A");
    for navigation in ["linear", "nonlinear"] {
        for submission in ["individual", "simultaneous"] {
            let modes = [navigation, submission];
            let content = points(&[test_part("P1", modes, &adaptive_section("A", "", &pool))]);
            let mut session = TestSession::new(&content, at(0), 1);
            let answer = |session: &mut TestSession, stage: &'static str| {
                let items = identifiers(&[stage]);
                session
                    .stage(&content, at(0), &section, &items, StageOutcomes::default())
                    .expect("the item is in the pool");
                session.begin(&content, at(0)).expect("the item begins");
                session
                    .respond(&content, at(0), &key(stage), choice("B"))
                    .expect("the item takes a response");
            };
            // Leaves the last item presented, and gives what the engine is
            // told: each item, its status, and its points.
            let reported = |session: &mut TestSession| -> Vec<Json> {
                session
                    .navigate(&content, at(0), Move::Next)
                    .expect("the stage is exhausted");
                let request = session.stage_request(&content).expect("A is awaited");
                let results = session.item_results(&content, &request);
                let results = results.expect("the times are in range");
                let told = |result: &Json| {
                    let outcomes = result["outcomeVariables"].as_array();
                    let earned = outcomes
                        .into_iter()
                        .flatten()
                        .find(|outcome| outcome["identifier"] == "EARNED")
                        .map(|outcome| &outcome["value"][0]["value"]);
                    json!([result["identifier"], result["sessionStatus"], earned])
                };
                results.as_array().into_iter().flatten().map(told).collect()
            };
            answer(&mut session, "Q1");
            assert_eq!(
                reported(&mut session),
                [json!(["Q1", "final", "1"])],
                "{modes:?}"
            );

            answer(&mut session, "Q2");
            if navigation == "nonlinear" {
                session
                    .navigate(&content, at(0), Move::Previous)
                    .expect("Q1 is open still");
                session
                    .respond(&content, at(0), &key("Q1"), choice("A"))
                    .expect("Q1 takes another response");
                session
                    .navigate(&content, at(0), Move::Next)
                    .expect("Q2 follows");
            }
            let told = reported(&mut session);
            let expected = [json!(["Q1", "final", "0"]), json!(["Q2", "final", "1"])];
            let since = usize::from(navigation == "linear");
            assert_eq!(told, expected[since..], "{modes:?}");
        }
    }
}

/// qti/test-processing#Undeclared outcome in the results of an item
#[test]
fn the_result_of_an_answered_item_holds_the_outcome_an_engine_set_that_it_does_not_declare() {
    let content = test("adaptive-section/item-outcomes");
    let section = Identifier::from_static("A");
    let mut session = TestSession::new(&content, at(0), 1);
    let exposure = Identifier::from_static("EXPOSURE");
    let value = VariableValue::Single(Single::Float(0.2));
    let outcomes = StageOutcomes {
        items: BTreeMap::from([(
            Identifier::from_static("Q1"),
            BTreeMap::from([(exposure, value)]),
        )]),
        ..StageOutcomes::default()
    };
    session
        .stage(
            &content,
            at(1_000),
            &section,
            &identifiers(&["Q1"]),
            outcomes,
        )
        .expect("Q1 is in the pool");
    session.begin(&content, at(2_000)).expect("Q1 begins");
    session
        .respond(&content, at(3_000), &key("Q1"), choice("A"))
        .expect("Q1 takes the answer");
    session
        .submit(&content, at(4_000), &key("Q1"))
        .expect("Q1 is submitted");
    session
        .navigate(&content, at(5_000), Move::Next)
        .expect("the stage is exhausted");
    let request = session.stage_request(&content).expect("A is awaited");
    let results = session
        .item_results(&content, &request)
        .expect("the times are written");
    let reported = results[0]["outcomeVariables"]
        .as_array()
        .expect("an answered item reports its outcomes");
    let set: Vec<&Json> = reported
        .iter()
        .filter(|outcome| outcome["identifier"] == "EXPOSURE")
        .collect();
    assert_eq!(
        set,
        [&json!({
            "identifier": "EXPOSURE",
            "cardinality": "single",
            "baseType": "float",
            "value": [{ "value": "0.2" }],
        })]
    );
}
