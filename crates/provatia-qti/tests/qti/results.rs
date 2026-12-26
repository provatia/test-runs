//! Documents of Results Reporting 3.0, each checked against its XSD.

use std::iter;

use provatia_qti::results::{
    AssessmentResult, ItemResult, OutcomeVariable, SessionIdentifier, SessionStatus, TestResult,
    Variable,
};
use provatia_qti::{
    BaseType, Cardinality, File, Identifier, Pair, Point, Single, VariableValue, View, Views, xml,
};

use crate::support;

const RESULTS_XSD: &str = "imsqti_resultv3p0_v1p0.xsd";
const DATESTAMP: &str = "2026-12-05T09:02:11.903Z";

/// Two values of `base_type`, and the text of each.
fn values_of(base_type: BaseType) -> [(Single, &'static str); 2] {
    let identifier = Identifier::from_static;
    let pair = |first, second| Pair {
        first: identifier(first),
        second: identifier(second),
    };
    let file = |reference: &str| {
        Single::File(File {
            reference: reference.to_owned(),
            media_type: "audio/webm".parse().expect("a media type"),
            name: Some("answer.webm".to_owned()),
        })
    };
    match base_type {
        BaseType::Boolean => [
            (Single::Boolean(true), "true"),
            (Single::Boolean(false), "false"),
        ],
        BaseType::DirectedPair => [
            (Single::DirectedPair(pair("A", "G1")), "A G1"),
            (Single::DirectedPair(pair("B", "G2")), "B G2"),
        ],
        BaseType::Duration => [
            (Single::Duration(60.0), "60"),
            (Single::Duration(0.25), "0.25"),
        ],
        BaseType::File => [
            (file("/v1/files/1"), "/v1/files/1"),
            (file("/v1/files/2"), "/v1/files/2"),
        ],
        BaseType::Float => [
            (Single::Float(-2.5), "-2.5"),
            (Single::Float(f64::INFINITY), "INF"),
        ],
        BaseType::Identifier => [
            (Single::Identifier(identifier("A")), "A"),
            (Single::Identifier(identifier("choice-2.b")), "choice-2.b"),
        ],
        BaseType::Integer => [
            (Single::Integer(i64::MIN), "-9223372036854775808"),
            (Single::Integer(0), "0"),
        ],
        BaseType::Pair => [
            (Single::Pair(pair("A", "B")), "A B"),
            (Single::Pair(pair("C", "D")), "C D"),
        ],
        BaseType::Point => [
            (Single::Point(Point { x: 10, y: -4 }), "10 -4"),
            (Single::Point(Point { x: 0, y: 0 }), "0 0"),
        ],
        BaseType::String => [
            (
                Single::String("3 < 4 & \"five\"\u{B}".to_owned()),
                "3 < 4 & \"five\"\u{FFFD}",
            ),
            (Single::String("火星".to_owned()), "火星"),
        ],
        BaseType::Uri => [
            (
                Single::Uri("https://example.org/a?b=1&c=2".to_owned()),
                "https://example.org/a?b=1&c=2",
            ),
            (Single::Uri("mars.svg".to_owned()), "mars.svg"),
        ],
    }
}

/// A variable of each base type and cardinality, one more of each
/// cardinality that is NULL, and the texts its values are written as.
fn variables() -> Vec<(Variable, Vec<&'static str>)> {
    let mut variables = Vec::new();
    let mut add = |cardinality: Cardinality, base_type: Option<BaseType>, value, texts| {
        let name = format!("V{}", variables.len());
        let identifier = name.parse().expect("the name is an identifier");
        let variable = Variable {
            identifier,
            cardinality,
            base_type,
            value,
        };
        variables.push((variable, texts));
    };
    for &base_type in BaseType::ALL {
        let [(first, one), (second, two)] = values_of(base_type);
        let both = vec![first.clone(), second.clone()];
        let fields = vec![
            (Identifier::from_static("first"), first.clone()),
            (Identifier::from_static("second"), second),
        ];
        let of = Some(base_type);
        add(
            Cardinality::Single,
            of,
            VariableValue::Single(first),
            vec![one],
        );
        add(
            Cardinality::Multiple,
            of,
            VariableValue::Multiple(both.clone()),
            vec![one, two],
        );
        add(
            Cardinality::Ordered,
            of,
            VariableValue::Ordered(both),
            vec![one, two],
        );
        add(
            Cardinality::Record,
            None,
            VariableValue::Record(fields),
            vec![one, two],
        );
        add(Cardinality::Single, of, VariableValue::Null, vec![]);
    }
    variables
}

/// The value of the attribute `name` of `element`.
fn attribute<'e>(element: &'e xml::Element, name: &str) -> Option<&'e str> {
    let attribute = element.attribute(None, name)?;
    Some(attribute.value.as_str())
}

/// The text `element` holds.
fn text(element: &xml::Element) -> String {
    let texts = element.content.iter().filter_map(|node| match node {
        xml::Node::Text { text, .. } => Some(text.as_str()),
        xml::Node::Element(_) => None,
    });
    texts.collect()
}

fn outcome(variable: Variable) -> OutcomeVariable {
    OutcomeVariable {
        variable,
        views: Some(Views(vec![View::Author, View::TestConstructor])),
        interpretation: Some("Of 60 \"points\"".to_owned()),
        normal_maximum: Some(60.0),
    }
}

/// The result of an item for each session status, whose variables of each
/// kind are `variables`, and of the test.
fn result(variables: &[Variable]) -> AssessmentResult {
    let outcomes: Vec<OutcomeVariable> = variables.iter().cloned().map(outcome).collect();
    AssessmentResult {
        sourced_id: Some(Identifier::from_static("cnd_01m92q11dze3f9qng39zqa6e48")),
        sessions: vec![SessionIdentifier {
            source_id: "https://assessment.example.org".to_owned(),
            identifier: Identifier::from_static("att_01m92q11dze3f9qng39zqa6e48"),
        }],
        test: Some(TestResult {
            identifier: Identifier::from_static("algebra-1"),
            datestamp: DATESTAMP.to_owned(),
            outcomes: outcomes.clone(),
        }),
        items: SessionStatus::ALL
            .iter()
            .zip(1..)
            .map(|(&session_status, index)| ItemResult {
                identifier: Identifier::from_static("I2.1"),
                sequence_index: Some(index),
                datestamp: DATESTAMP.to_owned(),
                session_status,
                responses: variables.to_vec(),
                templates: variables.to_vec(),
                outcomes: outcomes.clone(),
            })
            .collect(),
    }
}

#[test]
fn a_result_of_every_base_type_and_cardinality_is_valid_and_holds_each_value() {
    let (variables, texts): (Vec<Variable>, Vec<Vec<&str>>) = variables().into_iter().unzip();
    let document = result(&variables).to_xml();
    support::validate_against(RESULTS_XSD, &[("the result", document.clone())]);

    let root = xml::parse(&document).expect("the document reads");
    let results: Vec<_> = root
        .elements()
        .filter(|held| held.name.local.ends_with("Result"))
        .collect();
    let statuses: Vec<_> = results
        .iter()
        .map(|result| attribute(result, "sessionStatus"))
        .collect();
    let of_items = SessionStatus::ALL.iter().map(|status| Some(status.token()));
    assert_eq!(
        statuses,
        iter::once(None).chain(of_items).collect::<Vec<_>>()
    );
    for held in results {
        for kind in ["responseVariable", "templateVariable", "outcomeVariable"] {
            let of_kind: Vec<_> = held
                .elements()
                .filter(|element| element.name.local == kind)
                .collect();
            if held.name.local == "testResult" && kind != "outcomeVariable" {
                assert!(of_kind.is_empty(), "a test has no {kind} here");
                continue;
            }
            assert_eq!(of_kind.len(), variables.len(), "{kind}");
            for ((element, variable), texts) in of_kind.into_iter().zip(&variables).zip(&texts) {
                assert_eq!(
                    ["identifier", "cardinality", "baseType"].map(|name| attribute(element, name)),
                    [
                        Some(variable.identifier.as_str()),
                        Some(variable.cardinality.token()),
                        variable.base_type.map(BaseType::token),
                    ],
                    "{kind}"
                );
                let declared = if kind == "outcomeVariable" {
                    ["author testConstructor", "Of 60 \"points\"", "60"].map(Some)
                } else {
                    [None; 3]
                };
                assert_eq!(
                    ["view", "interpretation", "normalMaximum"]
                        .map(|name| attribute(element, name)),
                    declared,
                    "{kind}"
                );
                let holder = element
                    .elements()
                    .find(|child| child.name.local == "candidateResponse")
                    .unwrap_or(element);
                let written: Vec<String> = holder.elements().map(text).collect();
                assert_eq!(&written, texts, "{kind} {variable:?}");
                let fields: Vec<_> = holder
                    .elements()
                    .map(|value| ["fieldIdentifier", "baseType"].map(|name| attribute(value, name)))
                    .collect();
                let expected: Vec<_> = variable
                    .value
                    .entries()
                    .map(|(field, value)| match field {
                        Some(field) => [field.as_str(), value.base_type().token()].map(Some),
                        None => [None; 2],
                    })
                    .collect();
                assert_eq!(fields, expected, "{kind} {variable:?}");
            }
        }
    }
}

#[test]
fn a_result_of_a_test_alone_and_one_of_nothing_are_valid() {
    let mut test_alone = result(&[]);
    test_alone.items.clear();
    let nothing = AssessmentResult {
        sourced_id: None,
        sessions: Vec::new(),
        test: None,
        items: Vec::new(),
    };
    support::validate_against(
        RESULTS_XSD,
        &[
            ("the result of a test alone", test_alone.to_xml()),
            ("the result of nothing", nothing.to_xml()),
        ],
    );
}
