//! The types of what expressions give: a rule is rejected whose expression
//! gives no value that its variable holds, and so is an operator, a
//! condition, or a lookup that takes none of the values it is given.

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
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/><qti-response-declaration identifier="FIELDS" cardinality="record"/>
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
                "<qti-custom-operator class=\"org.example.Count\">\n<{operator}>{first}{second}</{operator}></qti-custom-operator>"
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

/// The diagnostics of an item that gives a custom operator, which takes
/// anything, the value of `expression`, on line 7; none when it reads.
fn given_to_any(expression: &str) -> Vec<String> {
    let given = format!(
        "<qti-custom-operator class=\"org.example.Count\">\n{expression}</qti-custom-operator>"
    );
    AssessmentItem::read(&item_setting("COUNT", &given))
        .map_or_else(support::located, |_| Vec::new())
}

fn value(base_type: &str, value: &str) -> String {
    format!(r#"<qti-base-value base-type="{base_type}">{value}</qti-base-value>"#)
}

/// The element `operator`, its attributes included, with `operands`.
fn applied(operator: &str, operands: &str) -> String {
    let name = operator.split(' ').next().unwrap_or(operator);
    format!("<{operator}>{operands}</{name}>")
}

/// An expression that gives a value of the type `given`.
fn of_type(given: &str) -> String {
    let variable = |identifier| format!(r#"<qti-variable identifier="{identifier}"/>"#);
    match given {
        "single boolean" => applied("qti-is-null", "<qti-null/>"),
        "single integer" => value("integer", "1"),
        "single float" => value("float", "1"),
        "single string" => value("string", "A"),
        "single duration" => value("duration", "1"),
        "single point" => value("point", "1 1"),
        "single identifier" => value("identifier", "A"),
        "multiple integer" => applied("qti-multiple", &value("integer", "1")),
        "multiple identifier" => variable("FEEDBACK"),
        "ordered identifier" => variable("ORDER"),
        "record" => variable("FIELDS"),
        _ => panic!("no expression of type {given}"),
    }
}

/// Each row: operators, how many operands each is given, all the same, the
/// types of the operands that they take, the types of some that they never
/// take, and what they take.
type Operators = (
    &'static [&'static str],
    usize,
    &'static [&'static str],
    &'static [&'static str],
    &'static str,
);

const OPERATORS: [Operators; 16] = [
    (
        &[
            "qti-and",
            "qti-or",
            "qti-not",
            r#"qti-any-n min="1" max="1""#,
        ],
        1,
        &["single boolean"],
        &["single integer", "single identifier", "multiple identifier"],
        "single and base type boolean",
    ),
    (
        &[
            "qti-divide",
            "qti-gt",
            "qti-gte",
            "qti-lt",
            "qti-lte",
            "qti-power",
            "qti-subtract",
            "qti-equal",
            r#"qti-equal-rounded figures="1""#,
        ],
        2,
        &["single integer", "single float"],
        &["single string", "single duration", "multiple integer"],
        "single and base type integer or float",
    ),
    (
        &[
            "qti-round",
            "qti-truncate",
            r#"qti-round-to rounding-mode="decimalPlaces" figures="1""#,
            r#"qti-math-operator name="sin""#,
        ],
        1,
        &["single integer", "single float"],
        &["single string", "multiple integer"],
        "single and base type integer or float",
    ),
    (
        &["qti-integer-divide", "qti-integer-modulus"],
        2,
        &["single integer"],
        &["single float", "multiple integer"],
        "single and base type integer",
    ),
    (
        &["qti-integer-to-float"],
        1,
        &["single integer"],
        &["single float", "multiple integer"],
        "single and base type integer",
    ),
    (
        &["qti-duration-gte", "qti-duration-lt"],
        2,
        &["single duration"],
        &["single integer", "single float"],
        "single and base type duration",
    ),
    (
        &[
            r#"qti-string-match case-sensitive="true""#,
            r#"qti-substring case-sensitive="true""#,
        ],
        2,
        &["single string"],
        &["single identifier", "multiple identifier"],
        "single and base type string",
    ),
    (
        &[r#"qti-pattern-match pattern="A""#],
        1,
        &["single string"],
        &["single identifier", "single integer"],
        "single and base type string",
    ),
    (
        &["qti-product", "qti-sum"],
        1,
        &["single integer", "single float", "multiple integer"],
        &["single string", "multiple identifier"],
        "single or multiple or ordered and base type integer or float",
    ),
    (
        &[r#"qti-inside shape="circle" coords="1,1,1""#],
        1,
        &["single point"],
        &["single identifier", "multiple identifier"],
        "single or multiple or ordered and base type point",
    ),
    (
        &["qti-multiple"],
        1,
        &["single identifier", "multiple identifier"],
        &["ordered identifier", "record"],
        "single or multiple",
    ),
    (
        &["qti-ordered", r#"qti-repeat number-repeats="2""#],
        1,
        &["single identifier", "ordered identifier"],
        &["multiple identifier", "record"],
        "single or ordered",
    ),
    (
        &["qti-random"],
        1,
        &["multiple identifier", "ordered identifier"],
        &["single identifier", "record"],
        "multiple or ordered",
    ),
    (
        &[r#"qti-index n="1""#],
        1,
        &["ordered identifier"],
        &["multiple identifier", "single identifier"],
        "ordered",
    ),
    (
        &[r#"qti-field-value field-identifier="name""#],
        1,
        &["record"],
        &["multiple identifier", "single identifier"],
        "record",
    ),
    // Each has a result for what it does not take: 0, or NULL.
    (
        &[
            "qti-container-size",
            "qti-gcd",
            "qti-lcm",
            "qti-max",
            "qti-min",
            r#"qti-stats-operator name="mean""#,
        ],
        1,
        &["single integer", "multiple integer", "single string"],
        &[],
        "",
    ),
];

/// qti/content-model#Sum of a string
/// qti/content-model#Maximum of a string
#[test]
fn an_operator_is_rejected_that_never_takes_its_operand() {
    for (operators, operands, taken, refused, takes) in OPERATORS {
        for operator in operators {
            for operand in taken {
                let expression = applied(operator, &of_type(operand).repeat(operands));
                let told = given_to_any(&expression);
                assert_eq!(told, Vec::<String>::new(), "{expression}");
            }
            let name = operator.split(' ').next().unwrap_or(operator);
            let takes = format!(": {name} takes a value of cardinality {takes}, and ");
            for given in refused {
                let expression = applied(operator, &of_type(given).repeat(operands));
                let told = given_to_any(&expression);
                assert_eq!(told.len(), operands, "{expression}: {told:?}");
                let gives = format!(" gives one of type {given}");
                assert!(
                    told.iter()
                        .all(|told| told.contains(&takes) && told.ends_with(&gives)),
                    "{expression}: {told:?}"
                );
                // At a variable it reads, or at the rule that holds it.
                assert!(
                    told.iter()
                        .all(|told| told.starts_with("6:5: ") || told.starts_with("7:")),
                    "{expression}: {told:?}"
                );
            }
        }
    }
}

/// qti/content-model#Container of two base types
#[test]
fn the_values_of_a_container_are_of_one_base_type() {
    let variable = r#"<qti-variable identifier="RESPONSE"/>"#;
    let (one, text) = (value("identifier", "A"), value("string", "A"));
    for operator in [
        "qti-multiple",
        "qti-ordered",
        r#"qti-repeat number-repeats="2""#,
    ] {
        for other in [&one, "<qti-null/>"] {
            let alike = applied(operator, &[variable, other].concat());
            assert_eq!(given_to_any(&alike), Vec::<String>::new(), "{alike}");
        }
        let name = operator.split(' ').next().unwrap_or(operator);
        assert_eq!(
            given_to_any(&applied(
                operator,
                &[variable, "<qti-null/>", &text].concat()
            )),
            [format!(
                "7:{}: {name} holds a value of base type identifier and one of base type string; all its values must be of one",
                operator.len() + 3
            )]
        );
    }
}

/// qti/content-model#Number as a condition
#[test]
fn a_condition_takes_a_single_boolean() {
    let number = r#"<qti-variable identifier="NUMBER"/>"#;
    let told = |line: usize| {
        format!(
            "{line}:1: a condition takes a value of cardinality single and base type boolean, and qti-variable gives one of type single float"
        )
    };
    let conditions = |kind: &str| {
        format!(
            "<qti-{kind}-condition><qti-{kind}-if>\n{number}</qti-{kind}-if><qti-{kind}-else-if>\n{number}</qti-{kind}-else-if></qti-{kind}-condition>"
        )
    };
    let declared = r#"identifier="NUMBER" cardinality="single" base-type="float"/>"#;
    let item = format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-template-declaration {declared}<qti-template-processing>{}<qti-template-constraint>
{number}</qti-template-constraint></qti-template-processing><qti-response-processing>{}</qti-response-processing></qti-assessment-item>"#,
        conditions("template"),
        conditions("response"),
    );
    assert_eq!(
        support::diagnostics(AssessmentItem::read(&item)),
        [2, 3, 4, 5, 6].map(told)
    );
    let test = format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t"><qti-outcome-declaration {declared}<qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual"><qti-pre-condition>
{number}</qti-pre-condition><qti-branch-rule target="EXIT_TEST">
{number}</qti-branch-rule><qti-assessment-section identifier="S" title="s" visible="true"/></qti-test-part><qti-outcome-processing>{}</qti-outcome-processing></qti-assessment-test>"#,
        conditions("outcome"),
    );
    assert_eq!(
        support::diagnostics(AssessmentTest::read(&test)),
        [2, 3, 4, 5].map(told)
    );
}

/// Each row: a lookup table, what it takes, the values it never takes, and
/// what it takes in words.
///
/// qti/content-model#Float looked up in a match table
#[test]
fn a_lookup_is_rejected_whose_table_never_takes_its_value() {
    let read = |table: &str, source: &str| {
        AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false"><qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="identifier">{table}</qti-outcome-declaration><qti-response-processing>
<qti-lookup-outcome-value identifier="GRADE">{source}</qti-lookup-outcome-value></qti-response-processing></qti-assessment-item>"#
        ))
    };
    let several = applied("qti-multiple", &value("integer", "1"));
    for (table, taken, refused, takes) in [
        (
            r#"<qti-match-table><qti-match-table-entry source-value="1" target-value="integer"/></qti-match-table>"#,
            vec![value("integer", "1")],
            vec![
                (value("float", "1"), "qti-base-value", "single float"),
                (several.clone(), "qti-multiple", "multiple integer"),
            ],
            "integer",
        ),
        (
            r#"<qti-interpolation-table><qti-interpolation-table-entry source-value="1" target-value="A"/></qti-interpolation-table>"#,
            vec![
                value("integer", "1"),
                value("float", "1"),
                value("duration", "1"),
            ],
            vec![
                (value("string", "1"), "qti-base-value", "single string"),
                (
                    value("identifier", "A"),
                    "qti-base-value",
                    "single identifier",
                ),
                (several, "qti-multiple", "multiple integer"),
            ],
            "integer or float or duration",
        ),
    ] {
        for source in taken.iter().map(String::as_str).chain(["<qti-null/>"]) {
            let read = read(table, source);
            assert!(read.is_ok(), "{source}: {:?}", read.err());
        }
        for (source, element, given) in refused {
            assert_eq!(
                support::diagnostics(read(table, &source)),
                [format!(
                    "2:1: the lookup table of GRADE takes a value of cardinality single and base type {takes}, and {element} gives one of type {given}"
                )]
            );
        }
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

/// The items are four: in the section `WHOLE` two that declare `POINTS` an
/// integer, one of them by a mapping of its `MARKS` that hides a `POINTS` of
/// its own, and in `BROKEN` one that declares it a float; in `BOTH` around them
/// a page that declares none.
///
/// qti/content-model#Sum of integers set to a float
/// qti/content-model#Items that declare a variable of two types
#[test]
fn the_type_of_what_a_test_collects_is_the_one_its_items_declare() {
    let item = |outcome: &str| {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{outcome}</qti-assessment-item>"#
        ));
        DeclaredVariables::of(&item.expect("the item reads"))
    };
    let points = |name: &str, base_type: &str| {
        format!(
            r#"<qti-outcome-declaration identifier="{name}" cardinality="single" base-type="{base_type}"/>"#
        )
    };
    let mapped = points("MARKS", "integer") + &points("POINTS", "float");
    let items = [
        ("page", item("")),
        ("whole", item(&points("POINTS", "integer"))),
        ("mapped", item(&mapped)),
        ("broken", item(&points("POINTS", "float"))),
    ];
    let told = |outcome: &str, collected: &str, given: &[&str]| {
        let test = provatia_qti::xml::parse(&format!(
            r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="t" title="t">
  <qti-outcome-declaration identifier="COUNT" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="TOTAL" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="BOTH" title="B" visible="true">
      <qti-assessment-item-ref identifier="I1" href="page"/>
      <qti-assessment-section identifier="WHOLE" title="W" visible="true">
        <qti-assessment-item-ref identifier="I2" href="whole"/>
        <qti-assessment-item-ref identifier="I3" href="mapped"><qti-variable-mapping source-identifier="MARKS" target-identifier="POINTS"/></qti-assessment-item-ref>
      </qti-assessment-section>
      <qti-assessment-section identifier="BROKEN" title="F" visible="true">
        <qti-assessment-item-ref identifier="I4" href="broken" category="essay"/>
      </qti-assessment-section>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="{outcome}"><qti-sum><qti-test-variables variable-identifier="POINTS" {collected}/></qti-sum></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#
        ))
        .expect("the document parses");
        let read = AssessmentTest::read_tree_with_documents(
            &test,
            |_, _| None,
            |_, href| {
                let mut known = items.iter().filter(|(name, _)| given.contains(name));
                Some(&known.find(|(name, _)| *name == href)?.1)
            },
        );
        read.map_or_else(
            |error| support::diagnostics::<AssessmentTest>(Err(error)),
            |_| Vec::new(),
        )
    };
    let all = ["page", "whole", "mapped", "broken"];
    let to_float = r#"17:5: qti-set-outcome-value gives TOTAL a value of type single integer, and TOTAL is of type single float; write it with base-type="float", or put qti-integer-to-float around it"#;
    let to_integer = r#"17:5: qti-set-outcome-value gives COUNT a value of type single float, and COUNT is of type single integer; write it with base-type="integer", or put qti-round or qti-truncate around it"#;
    for (outcome, collected, expected) in [
        ("TOTAL", r#"section-identifier="WHOLE""#, vec![to_float]),
        ("COUNT", r#"section-identifier="WHOLE""#, vec![]),
        ("COUNT", r#"section-identifier="BROKEN""#, vec![to_integer]),
        ("TOTAL", r#"section-identifier="BROKEN""#, vec![]),
        ("TOTAL", "", vec![]),
        ("COUNT", "", vec![]),
        ("TOTAL", r#"exclude-category="essay""#, vec![]),
        ("TOTAL", r#"base-type="float""#, vec![]),
        (
            "TOTAL",
            r#"section-identifier="WHOLE" base-type="float""#,
            vec![
                "17:56: qti-test-variables collects POINTS of base type float, and the items declare POINTS of base type integer; leave out its base-type",
            ],
        ),
        (
            "COUNT",
            r#"section-identifier="BROKEN" base-type="integer""#,
            vec![
                "17:56: qti-test-variables collects POINTS of base type integer, and the items declare POINTS of base type float; leave out its base-type",
            ],
        ),
        (
            "TOTAL",
            r#"section-identifier="WHOLE" weight-identifier="W""#,
            vec![],
        ),
        (
            "COUNT",
            r#"section-identifier="WHOLE" weight-identifier="W""#,
            vec![to_integer],
        ),
    ] {
        assert_eq!(
            told(outcome, collected, &all),
            expected,
            "{outcome} {collected}"
        );
    }
    let without_one = told("TOTAL", r#"section-identifier="WHOLE""#, &all[..3]);
    assert!(without_one.is_empty(), "{without_one:?}");
}
