//! The types of what expressions give: a rule is rejected whose expression
//! gives no value that its variable holds, and a comparison whose operands
//! give no two values that it compares.

use provatia_qti::{AssessmentItem, AssessmentTest, DeclaredVariables};

use crate::support;

/// An item whose response processing sets the string `TEXT` to `expression`.
fn text_set_to(expression: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="true">
  <qti-response-declaration identifier="PLANETS" cardinality="ordered" base-type="identifier"><qti-mapping default-value="0"><qti-map-entry map-key="A" mapped-value="1"/></qti-mapping></qti-response-declaration>
  <qti-response-declaration identifier="FIELDS" cardinality="record"/>
  <qti-outcome-declaration identifier="TEXT" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="WHOLE" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="REAL" cardinality="single" base-type="float"/>
  <qti-response-processing><qti-set-outcome-value identifier="TEXT">{expression}</qti-set-outcome-value></qti-response-processing>
</qti-assessment-item>"#
    )
}

/// An item that declares outcomes of several types and whose rule, on line
/// 6, sets `identifier` to `expression`.
fn item_setting(identifier: &str, expression: &str) -> String {
    format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/><qti-outcome-declaration identifier="COUNT" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="multiple" base-type="identifier"/><qti-outcome-declaration identifier="ORDER" cardinality="ordered" base-type="identifier"/><qti-outcome-declaration identifier="NAME" cardinality="single" base-type="string"/>
  <qti-response-processing>
    <qti-set-outcome-value identifier="{identifier}">{expression}</qti-set-outcome-value>
  </qti-response-processing>
</qti-assessment-item>"#
    )
}

/// The diagnostics of [`item_setting`].
fn diagnostics(identifier: &str, expression: &str) -> Vec<String> {
    support::diagnostics(AssessmentItem::read(&item_setting(identifier, expression)))
}

/// The test of interpretation INT-109 of the conformance suite.
/// qti/content-model#Integer set to a float
#[test]
fn a_rule_that_gives_its_variable_no_value_is_rejected_with_what_to_write() {
    let integer = r#"<qti-base-value base-type="integer">1</qti-base-value>"#;
    let float = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
    let response = r#"<qti-variable identifier="RESPONSE"/>"#;
    for (identifier, expression, told) in [
        (
            "SCORE",
            integer,
            r#"6:5: qti-set-outcome-value gives SCORE a value of type single integer, and SCORE is of type single float; write it with base-type="float", or put qti-integer-to-float around it"#,
        ),
        (
            "COUNT",
            float,
            r#"6:5: qti-set-outcome-value gives COUNT a value of type single float, and COUNT is of type single integer; write it with base-type="integer", or put qti-round or qti-truncate around it"#,
        ),
        (
            "FEEDBACK",
            response,
            "6:5: qti-set-outcome-value gives FEEDBACK a value of type single identifier, and FEEDBACK is of type multiple identifier; put qti-multiple around it",
        ),
        (
            "ORDER",
            response,
            "6:5: qti-set-outcome-value gives ORDER a value of type single identifier, and ORDER is of type ordered identifier; put qti-ordered around it",
        ),
        (
            "NAME",
            response,
            "6:5: qti-set-outcome-value gives NAME a value of type single identifier, and NAME is of type single string; the two must be the same",
        ),
    ] {
        assert_eq!(diagnostics(identifier, expression), [told]);
    }
}

/// Each expression that gives no single string, with the type it gives.
#[test]
fn the_type_of_an_expression_follows_its_operator_and_operands() {
    for (expression, given) in [
        (
            r#"<qti-variable identifier="PLANETS"/>"#,
            "ordered identifier",
        ),
        (
            r#"<qti-correct identifier="PLANETS"/>"#,
            "ordered identifier",
        ),
        (r#"<qti-variable identifier="FIELDS"/>"#, "record"),
        (
            r#"<qti-variable identifier="numAttempts"/>"#,
            "single integer",
        ),
        (
            r#"<qti-map-response identifier="PLANETS"/>"#,
            "single float",
        ),
        (
            r#"<qti-container-size><qti-variable identifier="PLANETS"/></qti-container-size>"#,
            "single integer",
        ),
        (
            r#"<qti-index n="1"><qti-variable identifier="PLANETS"/></qti-index>"#,
            "single identifier",
        ),
        (
            r#"<qti-delete><qti-base-value base-type="identifier">A</qti-base-value><qti-variable identifier="PLANETS"/></qti-delete>"#,
            "ordered identifier",
        ),
        (
            r#"<qti-multiple><qti-variable identifier="WHOLE"/></qti-multiple>"#,
            "multiple integer",
        ),
        (
            r#"<qti-sum><qti-variable identifier="WHOLE"/><qti-variable identifier="numAttempts"/></qti-sum>"#,
            "single integer",
        ),
        (
            r#"<qti-sum><qti-variable identifier="WHOLE"/><qti-variable identifier="REAL"/></qti-sum>"#,
            "single float",
        ),
        (
            r#"<qti-divide><qti-variable identifier="WHOLE"/><qti-variable identifier="WHOLE"/></qti-divide>"#,
            "single float",
        ),
        (
            r#"<qti-math-operator name="floor"><qti-variable identifier="REAL"/></qti-math-operator>"#,
            "single integer",
        ),
        (
            r#"<qti-is-null><qti-variable identifier="REAL"/></qti-is-null>"#,
            "single boolean",
        ),
    ] {
        let told = support::diagnostics(AssessmentItem::read(&text_set_to(expression)));
        let [told] = &told[..] else {
            panic!("{expression}: {told:?}")
        };
        assert!(
            told.contains(&format!("a value of type {given}, and")),
            "{expression}: {told}"
        );
    }
}

/// The test of interpretation INT-109 of the conformance suite.
/// qti/content-model#Number of a custom operator
#[test]
fn a_rule_is_admitted_whose_type_the_document_does_not_tell() {
    for expression in [
        r#"<qti-base-value base-type="string">Mars</qti-base-value>"#,
        "<qti-null/>",
        r#"<qti-custom-operator class="org.example.Name"/>"#,
        r#"<qti-field-value field-identifier="name"><qti-variable identifier="FIELDS"/></qti-field-value>"#,
        r#"<qti-max><qti-base-value base-type="integer">1</qti-base-value><qti-custom-operator class="org.example.Bonus"/></qti-max>"#,
    ] {
        let read = AssessmentItem::read(&text_set_to(expression));
        assert!(read.is_ok(), "{expression}: {:?}", read.err());
    }
}

/// qti/content-model#Several answers matched with one
#[test]
fn a_comparison_of_values_of_two_types_is_rejected_with_the_types_it_takes() {
    let one = (
        r#"<qti-base-value base-type="identifier">A</qti-base-value>"#,
        "single identifier",
    );
    let text = (
        r#"<qti-base-value base-type="string">A</qti-base-value>"#,
        "single string",
    );
    let several = (
        r#"<qti-variable identifier="FEEDBACK"/>"#,
        "multiple identifier",
    );
    let in_order = (
        r#"<qti-variable identifier="ORDER"/>"#,
        "ordered identifier",
    );
    let read = |operator: &str, first: &str, second: &str| {
        AssessmentItem::read(&item_setting(
            "COUNT",
            &format!(
                "<qti-container-size><qti-multiple>\n<{operator}>{first}{second}</{operator}></qti-multiple></qti-container-size>"
            ),
        ))
    };
    let types = "both must be of one type";
    let containers = "both must be multiple, or both ordered, and of one base type";
    let member =
        "the first must be single, the second multiple or ordered, and both of one base type";
    for (operator, (first, first_type), (second, second_type), wanted) in [
        ("qti-match", several, one, types),
        ("qti-match", one, text, types),
        ("qti-contains", several, in_order, containers),
        ("qti-contains", one, one, containers),
        ("qti-member", text, several, member),
        ("qti-member", several, several, member),
        ("qti-delete", one, one, member),
    ] {
        assert_eq!(
            support::diagnostics(read(operator, first, second)),
            [format!(
                "7:1: {operator} compares a value of type {first_type} with one of type {second_type}; {wanted}"
            )]
        );
    }
    for (operator, (first, _), (second, _)) in [
        ("qti-match", several, several),
        ("qti-contains", several, several),
        ("qti-contains", in_order, in_order),
        ("qti-member", one, several),
        ("qti-delete", one, in_order),
    ] {
        let read = read(operator, first, second);
        assert!(read.is_ok(), "{operator}: {:?}", read.err());
    }
}

/// qti/content-model#Comparison with a field of a record
#[test]
fn a_comparison_is_admitted_whose_types_the_document_does_not_tell() {
    let text = r#"<qti-base-value base-type="string">A</qti-base-value>"#;
    let field = r#"<qti-field-value field-identifier="name"><qti-variable identifier="FIELDS"/></qti-field-value>"#;
    let custom = r#"<qti-custom-operator class="org.example.Names"/>"#;
    for (operator, operand) in [
        ("qti-match", field),
        ("qti-match", custom),
        ("qti-member", custom),
        ("qti-contains", "<qti-null/>"),
    ] {
        let read = AssessmentItem::read(&text_set_to(&format!(
            r#"<qti-custom-operator class="org.example.Name"><{operator}>{text}{operand}</{operator}></qti-custom-operator>"#
        )));
        assert!(read.is_ok(), "{operator} {operand}: {:?}", read.err());
    }
}

/// qti/content-model#Item's variable of another type
#[test]
fn the_rules_of_a_test_are_checked_against_the_items_it_is_read_with() {
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="ERRORS" cardinality="single" base-type="integer"/>
</qti-assessment-item>"#,
    )
    .expect("the item reads");
    let variables = DeclaredVariables::of(&item);
    let test = provatia_qti::xml::parse(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
  <qti-outcome-declaration identifier="COUNT" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="S" visible="true"><qti-assessment-item-ref identifier="I" href="i.xml"><qti-weight identifier="W" value="2"/></qti-assessment-item-ref></qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="COUNT"><qti-variable identifier="I.SCORE"/></qti-set-outcome-value>
    <qti-set-outcome-value identifier="TOTAL"><qti-variable identifier="I.ERRORS" weight-identifier="W"/></qti-set-outcome-value>
    <qti-set-outcome-value identifier="TOTAL"><qti-sum><qti-test-variables variable-identifier="ERRORS" base-type="integer" weight-identifier="W"/></qti-sum></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#,
    )
    .expect("the document parses");
    let told = support::diagnostics(AssessmentTest::read_tree_with_documents(
        &test,
        |_, _| None,
        |_, _| Some(&variables),
    ));
    assert_eq!(
        told,
        [
            r#"8:5: qti-set-outcome-value gives COUNT a value of type single float, and COUNT is of type single integer; write it with base-type="integer", or put qti-round or qti-truncate around it"#
        ],
        "a weight makes a float of an integer"
    );
    let alone = AssessmentTest::read_tree_with_documents(&test, |_, _| None, |_, _| None);
    assert!(alone.is_ok(), "{:?}", alone.err());
}
