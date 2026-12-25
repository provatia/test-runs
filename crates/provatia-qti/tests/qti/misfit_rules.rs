//! The rules whose expression gives no value their variable holds.

use provatia_qti::{AssessmentItem, AssessmentTest, MisfitRule};

use crate::support::corpus::{self, Kind};

/// Each of `rules` as `variable: declared <- given at line:column`.
fn written(rules: &[MisfitRule]) -> Vec<String> {
    rules
        .iter()
        .map(|rule| {
            let position = rule.location.position().expect("the document was read");
            format!(
                "{}: {} <- {} at {position}",
                rule.variable, rule.declared, rule.given
            )
        })
        .collect()
}

/// What each of `expressions` gives when a rule sets the string `TEXT` to
/// it, and `None` where no rule is reported. No expression but one that may
/// give a single string goes unreported.
fn given(expressions: &[&str]) -> Vec<Option<String>> {
    expressions
        .iter()
        .map(|expression| {
            let item = AssessmentItem::read(&format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="true">
  <qti-response-declaration identifier="PLANETS" cardinality="ordered" base-type="identifier"><qti-mapping default-value="0"><qti-map-entry map-key="A" mapped-value="1"/></qti-mapping></qti-response-declaration>
  <qti-response-declaration identifier="FIELDS" cardinality="record"/>
  <qti-outcome-declaration identifier="TEXT" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="WHOLE" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="REAL" cardinality="single" base-type="float"/>
  <qti-response-processing><qti-set-outcome-value identifier="TEXT">{expression}</qti-set-outcome-value></qti-response-processing>
</qti-assessment-item>"#
            ))
            .unwrap_or_else(|error| panic!("{expression}: {error}"));
            item.misfit_rules().first().map(|rule| rule.given.to_string())
        })
        .collect()
}

/// qti/content-inspection#Integer set to a float
#[test]
fn the_type_of_an_expression_follows_its_operator_and_operands() {
    let cases = [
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
    ];
    let (expressions, types): (Vec<&str>, Vec<&str>) = cases.into_iter().unzip();
    let types: Vec<Option<String>> = types
        .into_iter()
        .map(|given| Some(given.to_owned()))
        .collect();
    assert_eq!(given(&expressions), types);
}

/// qti/content-inspection#Number of a custom operator
#[test]
fn a_rule_whose_expression_may_give_a_value_of_the_variable_is_not_reported() {
    let expressions = [
        r#"<qti-base-value base-type="string">Mars</qti-base-value>"#,
        "<qti-null/>",
        r#"<qti-custom-operator class="org.example.Name"/>"#,
        r#"<qti-field-value field-identifier="name"><qti-variable identifier="FIELDS"/></qti-field-value>"#,
    ];
    assert_eq!(given(&expressions), vec![None; expressions.len()]);
    let item = AssessmentItem::read(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-sum><qti-base-value base-type="integer">1</qti-base-value><qti-custom-operator class="org.example.Bonus"/></qti-sum></qti-set-outcome-value></qti-response-processing>
</qti-assessment-item>"#,
    )
    .expect("the item reads");
    assert_eq!(written(&item.misfit_rules()), Vec::<String>::new());
}

/// A count is an integer, which a float does not take, and the type of an
/// item's variable is its item's to tell.
#[test]
fn the_rules_of_a_test_are_checked_against_its_own_outcomes() {
    let test = AssessmentTest::read(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
  <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="S" visible="true"><qti-assessment-item-ref identifier="I" href="i.xml"/></qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="TOTAL"><qti-variable identifier="I.SCORE"/></qti-set-outcome-value>
    <qti-set-outcome-value identifier="TOTAL"><qti-number-correct/></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#,
    )
    .expect("the test reads");
    assert_eq!(
        written(&test.misfit_rules()),
        ["TOTAL: single float <- single integer at 8:5"]
    );
}

/// Both rules are wrong as written: one sets a multiple `FEEDBACK` to a
/// single response, the other a float to a quotient of integers.
#[test]
fn two_rules_of_the_examples_of_1edtech_are_reported_and_no_other() {
    let mut reported = Vec::new();
    for (path, text, kind) in corpus::documents() {
        let rules = match kind {
            Kind::Item => AssessmentItem::read(&text).map(|item| item.misfit_rules()),
            Kind::Test => AssessmentTest::read(&text).map(|test| test.misfit_rules()),
            _ => continue,
        };
        for rule in written(&rules.unwrap_or_default()) {
            reported.push(format!("{path}: {rule}"));
        }
    }
    reported.sort();
    assert_eq!(
        reported,
        [
            "qtiv3-examples/packaging/items/feedback_adaptive.xml: FEEDBACK: multiple identifier <- single identifier at 84:5",
            "qtiv3-examples/packaging/items/template.xml: RESPONSE: single float <- single integer at 63:3",
        ]
    );
}
