//! The checks of an item's processing: its rules name what the item declares
//! and no expression of a test alone, and the variables its standard template
//! reads and sets are there.

use super::ItemVariables;
use crate::expression::Expression;
use crate::item::AssessmentItem;
use crate::processing::{ResponseProcessing, Rule, StandardTemplate, each_rule};
use crate::simple_types::Identifier;
use crate::validate::expressions::{self, Resolution, Scope};
use crate::validate::{AreaMappingTable, Report, VariableKind};

/// Checks response processing: the expressions `RULE GENERAL 1a` excludes
/// from it, the variables its rules name, and those its standard template
/// reads and sets.
pub(super) fn response_processing(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    item: &AssessmentItem,
    processing: &ResponseProcessing,
) {
    excluded_expressions(report, "response processing", &processing.rules);
    expressions::rules(variables, report, &processing.rules);
    if let Some(template) = processing.standard_template() {
        standard_template(report, variables, item, processing, template);
    }
}

/// Reports each expression of `rules`, those of an item's `processing`, and
/// of the rules they hold, that an item's processing must not use.
pub(super) fn excluded_expressions<R: Rule>(
    report: &mut Report<'_>,
    processing: &str,
    rules: &[R],
) {
    each_rule(rules, &mut |rule| {
        for expression in rule.expressions() {
            excluded_expression(report, processing, expression);
        }
    });
}

/// Reports `expression`, and each expression it holds, that an item's
/// `processing` must not use: those of the item subset, which section
/// 2.11.2 of the QTI 3.0.1 information model, "Expressions Used only in
/// Outcomes Processing", gives to a test, each "can only be used in
/// outcomes processing"; in response processing, the diagnostic of the
/// three that `RULE GENERAL 1a` excludes names its assertion. A test's
/// pre-conditions, branch rules, and template defaults are checked as
/// `processing` too.
pub(in crate::validate) fn excluded_expression(
    report: &mut Report<'_>,
    processing: &str,
    expression: &Expression,
) {
    let excluded = match expression {
        Expression::NumberCorrect(items) => Some(("2.11.2.1", None, &items.location)),
        Expression::NumberIncorrect(items) => Some(("2.11.2.2", None, &items.location)),
        Expression::NumberPresented(items) => Some(("2.11.2.3", None, &items.location)),
        Expression::NumberResponded(items) => Some(("2.11.2.4", None, &items.location)),
        Expression::NumberSelected(items) => Some(("2.11.2.5", None, &items.location)),
        Expression::OutcomeMinimum(bound) => Some(("2.11.2.6", Some(1), &bound.items.location)),
        Expression::OutcomeMaximum(bound) => Some(("2.11.2.7", Some(2), &bound.items.location)),
        Expression::TestVariables(variables) => {
            Some(("2.11.2.8", Some(3), &variables.items.location))
        }
        _ => None,
    };
    if let Some((section, assertion, location)) = excluded {
        let cited = match assertion {
            Some(assertion) if processing == "response processing" => {
                format!("RULE GENERAL 1a: Assertion {assertion}")
            }
            _ => format!("QTI 3.0.1 information model, section {section}"),
        };
        report.at(
            location,
            format!(
                "{} must not be used in {processing}, only in a test's outcome processing \
                 ({cited})",
                expression.name()
            ),
        );
    }
    for operand in expression.operands() {
        excluded_expression(report, processing, operand);
    }
}

/// Checks the variables the standard `template`, which `processing` names,
/// reads and sets.
fn standard_template(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    item: &AssessmentItem,
    processing: &ResponseProcessing,
    template: StandardTemplate,
) {
    let at = &processing.location;
    let response = Identifier::from_static("RESPONSE");
    match variables.resolve(&response) {
        Resolution::Declared(variable) if variable.kind == VariableKind::Response => {
            let has_correct_response = item.gives_correct_response(&response);
            match template {
                StandardTemplate::MatchCorrect | StandardTemplate::MatchBasic
                    if !has_correct_response =>
                {
                    report.at(
                        at,
                        format!(
                            "the {template} template compares RESPONSE with its correct \
                             response, which neither its declaration nor template processing gives"
                        ),
                    );
                }
                StandardTemplate::MapResponse | StandardTemplate::MapResponseFeedback
                    if !variable.tables.mapping =>
                {
                    report.at(
                        at,
                        format!(
                            "the {template} template maps RESPONSE through its qti-mapping, \
                             which its declaration does not have"
                        ),
                    );
                }
                StandardTemplate::MapResponsePoint
                    if variable.tables.area_mapping == AreaMappingTable::Absent =>
                {
                    report.at(
                        at,
                        "the map_response_point template maps RESPONSE through its \
                     qti-area-mapping, which its declaration does not have",
                    );
                }
                StandardTemplate::MapResponsePoint
                    if variable.tables.area_mapping == AreaMappingTable::InPercentages
                        && !variables.anchored(&response) =>
                {
                    report.at(
                        at,
                        format!(
                            "the map_response_point template maps RESPONSE, whose area mapping \
                             holds an area in percentages, {}",
                            expressions::UNANCHORED
                        ),
                    );
                }
                _ => {}
            }
        }
        _ => report.at(
            at,
            format!(
                "the {template} template reads the response variable RESPONSE, which is not \
                 declared"
            ),
        ),
    }
    let outcomes: &[(&str, &'static str)] = match template {
        StandardTemplate::MatchCorrect
        | StandardTemplate::MapResponse
        | StandardTemplate::MapResponsePoint => &[("sets", "SCORE")],
        StandardTemplate::MatchBasic => &[
            ("sets", "SCORE"),
            ("reads", "MAXSCORE"),
            ("sets", "FEEDBACKBASIC"),
        ],
        StandardTemplate::MapResponseFeedback => &[
            ("sets", "SCORE"),
            ("reads", "MAXSCORE"),
            ("sets", "FEEDBACK"),
        ],
    };
    for &(uses, name) in outcomes {
        match variables.resolve(&Identifier::from_static(name)) {
            // Whether SCORE is a single float is checked with its declaration.
            Resolution::Declared(variable) if variable.kind == VariableKind::Outcome => {}
            _ => report.at(
                at,
                format!(
                    "the {template} template {uses} the outcome variable {name}, which is not \
                     declared"
                ),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;
    use crate::validate::tests::{RESPONSE, item_document};

    const SCORE: &str = "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>";

    const EMPTY: &str = "  <qti-outcome-declaration identifier=\"EMPTY\" cardinality=\"single\" base-type=\"boolean\"/>";

    const MATCH_CORRECT: &str = "  <qti-response-processing template=\"https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct\"/>";

    /// An item that declares `RESPONSE` and `SCORE` on lines 3 and 4, and
    /// `declarations`, with no body, and whose response processing, which
    /// starts on the line after the declarations end, holds `rules`.
    fn processing(declarations: &str, rules: &str) -> String {
        item_document(
            &format!("{RESPONSE}\n{SCORE}\n{declarations}"),
            "",
            &format!("  <qti-response-processing>\n{rules}\n  </qti-response-processing>"),
        )
    }

    /// qti/content-model#Undeclared variable in an expression
    #[test]
    fn an_undeclared_variable_in_an_expression_is_located() {
        let rules = "    <qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-variable identifier=\"BONUS\"/><qti-variable identifier=\"numAttempts\"/></qti-sum></qti-set-outcome-value>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing("", rules)),
            ["10:56: qti-variable names BONUS, which the item does not declare"]
        );
    }

    /// qti/content-model#Expression not allowed in response processing
    #[test]
    fn an_outcome_minimum_in_response_processing_names_its_assertion() {
        let rules = "    <qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-outcome-minimum outcome-identifier=\"SCORE\"/></qti-sum></qti-set-outcome-value>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing("", rules)),
            [
                "10:56: qti-outcome-minimum must not be used in response processing, only in a test's outcome processing (RULE GENERAL 1a: Assertion 1)"
            ]
        );
    }

    /// An expression of the item subset, which only a test's outcome
    /// processing uses, is reported in an item's response and template
    /// processing, as `duration` read by an item that is not
    /// time-dependent is.
    #[test]
    fn item_processing_reads_no_item_subset_and_no_duration_it_must_not_use() {
        for (element, attributes, cited) in [
            (
                "qti-number-correct",
                "",
                "QTI 3.0.1 information model, section 2.11.2.1",
            ),
            (
                "qti-number-incorrect",
                "",
                "QTI 3.0.1 information model, section 2.11.2.2",
            ),
            (
                "qti-number-presented",
                "",
                "QTI 3.0.1 information model, section 2.11.2.3",
            ),
            (
                "qti-number-responded",
                "",
                "QTI 3.0.1 information model, section 2.11.2.4",
            ),
            (
                "qti-number-selected",
                "",
                "QTI 3.0.1 information model, section 2.11.2.5",
            ),
            (
                "qti-outcome-minimum",
                " outcome-identifier=\"SCORE\"",
                "RULE GENERAL 1a: Assertion 1",
            ),
            (
                "qti-outcome-maximum",
                " outcome-identifier=\"SCORE\"",
                "RULE GENERAL 1a: Assertion 2",
            ),
            (
                "qti-test-variables",
                " variable-identifier=\"SCORE\"",
                "RULE GENERAL 1a: Assertion 3",
            ),
        ] {
            let rules = format!(
                "    <qti-set-outcome-value identifier=\"SCORE\"><qti-sum><{element}{attributes}/><qti-base-value base-type=\"float\">0</qti-base-value></qti-sum></qti-set-outcome-value>"
            );
            assert_eq!(
                diagnostics(AssessmentItem::read, &processing("", &rules)),
                [format!(
                    "10:56: {element} must not be used in response processing, only in a test's outcome processing ({cited})"
                )]
            );
        }
        let rules = "    <qti-set-outcome-value identifier=\"SCORE\"><qti-variable identifier=\"duration\"/></qti-set-outcome-value>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing("", rules)),
            [
                "10:47: qti-variable names duration, which an item that is not time-dependent must not use (QTI 3.0.1 information model, section 2.2.2.2)"
            ]
        );
    }

    #[test]
    fn a_time_dependent_item_reads_its_duration_and_template_processing_no_item_subset() {
        let rules = "    <qti-set-outcome-value identifier=\"SPENT\"><qti-variable identifier=\"duration\"/></qti-set-outcome-value>";
        let spent = "  <qti-outcome-declaration identifier=\"SPENT\" cardinality=\"single\" base-type=\"duration\"/>";
        let text = processing(spent, rules);
        AssessmentItem::read(&text.replace("time-dependent=\"false\"", "time-dependent=\"true\""))
            .expect("the item is time-dependent");
        let declarations = "  <qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-template-processing><qti-set-template-value identifier=\"T\"><qti-number-selected/></qti-set-template-value></qti-template-processing>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(declarations, "", "")),
            [
                "4:67: qti-number-selected must not be used in template processing, only in a test's outcome processing (QTI 3.0.1 information model, section 2.11.2.5)"
            ]
        );
    }

    /// Each attribute and element of an expression that names a variable is
    /// checked against those of the item.
    #[test]
    fn every_reference_of_an_expression_is_checked() {
        let cases = [
            "<qti-default identifier=\"NONE\"/>",
            "<qti-random-integer min=\"NONE\" max=\"9\"/>",
            "<qti-random-integer max=\"NONE\"/>",
            "<qti-random-integer max=\"9\" step=\"NONE\"/>",
            "<qti-random-float min=\"NONE\" max=\"9\"/>",
            "<qti-random-float max=\"NONE\"/>",
            "<qti-any-n min=\"NONE\" max=\"2\"><qti-null/></qti-any-n>",
            "<qti-any-n min=\"1\" max=\"NONE\"><qti-null/></qti-any-n>",
            "<qti-equal-rounded figures=\"NONE\"><qti-null/><qti-null/></qti-equal-rounded>",
            "<qti-round-to rounding-mode=\"decimalPlaces\" figures=\"NONE\"><qti-null/></qti-round-to>",
            "<qti-index n=\"NONE\"><qti-null/></qti-index>",
            "<qti-repeat number-repeats=\"NONE\"><qti-null/></qti-repeat>",
        ];
        for expression in cases {
            let name = expression[1..].split(' ').next().expect("it has a name");
            let rules = format!(
                "    <qti-set-outcome-value identifier=\"EMPTY\"><qti-is-null>{expression}</qti-is-null></qti-set-outcome-value>"
            );
            assert_eq!(
                diagnostics(AssessmentItem::read, &processing(EMPTY, &rules)),
                [format!(
                    "10:60: {name} names NONE, which the item does not declare"
                )]
            );
        }
    }

    /// qti/content-model#Mapping that a response variable lacks
    #[test]
    fn mapping_a_response_needs_the_mapping_its_declaration_gives() {
        let rules = "    <qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-map-response identifier=\"RESPONSE\"/><qti-map-response-point identifier=\"RESPONSE\"/></qti-sum></qti-set-outcome-value>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing("", rules)),
            [
                "10:56: qti-map-response names RESPONSE, a response variable without a mapping; it must name a response variable with a mapping",
                "10:97: qti-map-response-point names RESPONSE, a response variable without an area mapping; it must name a response variable with an area mapping",
            ]
        );
        let template = |name: &str| {
            format!(
                "  <qti-response-processing template=\"https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{name}\"/>"
            )
        };
        let declarations = format!("{RESPONSE}\n{SCORE}");
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, "", &template("map_response"))
            ),
            [
                "8:3: the map_response template maps RESPONSE through its qti-mapping, which its declaration does not have"
            ]
        );
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, "", &template("map_response_point"))
            ),
            [
                "8:3: the map_response_point template maps RESPONSE through its qti-area-mapping, which its declaration does not have"
            ]
        );
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, "", &template("CC2_map_response"))
            ),
            [
                "8:3: the CC2_map_response template maps RESPONSE through its qti-mapping, which its declaration does not have",
                "8:3: the CC2_map_response template reads the outcome variable MAXSCORE, which is not declared",
                "8:3: the CC2_map_response template sets the outcome variable FEEDBACK, which is not declared",
            ]
        );
    }

    #[test]
    fn rules_set_declared_variables_of_the_kinds_they_set() {
        let declarations = "  <qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"integer\"/>";
        let template = "  <qti-template-processing>\n    <qti-set-template-value identifier=\"SCORE\"><qti-null/></qti-set-template-value>\n    <qti-set-correct-response identifier=\"T\"><qti-null/></qti-set-correct-response>\n    <qti-set-default-value identifier=\"T\"><qti-random-integer max=\"MAXIMUM\"/></qti-set-default-value>\n  </qti-template-processing>";
        let rules = "    <qti-lookup-outcome-value identifier=\"SCORE\"><qti-correct identifier=\"T\"/></qti-lookup-outcome-value>";
        let text = processing(&format!("{declarations}\n{template}"), rules);
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "7:5: qti-set-template-value names SCORE, an outcome variable; it must name a template variable",
                "8:5: qti-set-correct-response names T, a template variable; it must name a response variable",
                "9:5: qti-set-default-value names T, a template variable; it must name a response or an outcome variable",
                "9:43: qti-random-integer names MAXIMUM, which the item does not declare",
                "15:5: qti-lookup-outcome-value names SCORE, an outcome variable without a lookup table; it must name an outcome variable with a lookup table",
                "15:50: qti-correct names T, a template variable; it must name a response variable",
            ]
        );
    }

    /// qti/content-model#Pattern that names an outcome variable
    #[test]
    fn a_pattern_is_a_regular_expression_of_xml_schema_or_names_a_template_variable() {
        let declarations = format!(
            "{EMPTY}<qti-template-declaration identifier=\"MASK\" cardinality=\"single\" base-type=\"string\"/>"
        );
        let pattern_match = |pattern: &str| {
            format!("<qti-pattern-match pattern=\"{pattern}\"><qti-null/></qti-pattern-match>")
        };
        let rules = format!(
            "    <qti-set-outcome-value identifier=\"EMPTY\"><qti-and>{}{}</qti-and></qti-set-outcome-value>\n    <qti-set-outcome-value identifier=\"EMPTY\"><qti-and>{}{}{}</qti-and></qti-set-outcome-value>",
            pattern_match("[0-9]{4}"),
            pattern_match("{MASK}"),
            pattern_match("a{3,2}"),
            pattern_match("{SCORE}"),
            pattern_match("{NAME}"),
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing(&declarations, &rules)),
            [
                "11:56: qti-pattern-match has the pattern \"a{3,2}\": the pattern breaks the syntax of XML Schema regular expressions at character offset 1",
                "11:123: qti-pattern-match names SCORE, an outcome variable; it must name a template variable",
                "11:191: qti-pattern-match names NAME, which the item does not declare",
            ]
        );
    }

    /// qti/content-model#Tolerance of an absolute comparison
    #[test]
    fn the_tolerance_of_a_comparison_within_a_range_is_one_or_two_positive_numbers_or_variables() {
        let declarations = format!(
            "{EMPTY}<qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"float\"/>"
        );
        let equal = |attributes: &str| {
            format!("<qti-equal {attributes}><qti-null/><qti-null/></qti-equal>")
        };
        let rules = format!(
            "    <qti-set-outcome-value identifier=\"EMPTY\"><qti-and>{}{}{}</qti-and></qti-set-outcome-value>\n    <qti-set-outcome-value identifier=\"EMPTY\"><qti-and>{}{}{}{}</qti-and></qti-set-outcome-value>",
            equal(r#"tolerance-mode="absolute" tolerance="0.5 T""#),
            equal(r#"tolerance-mode="relative" tolerance="10""#),
            equal(r#"tolerance="NOPE""#),
            equal(r#"tolerance-mode="absolute""#),
            equal(r#"tolerance-mode="absolute" tolerance="0.1 0.2 0.3""#),
            equal(r#"tolerance-mode="relative" tolerance="0 RESPONSE""#),
            equal(r#"tolerance-mode="absolute" tolerance="NOPE""#),
        );
        let neither = equal(r#"tolerance-mode="absolute" tolerance="5%""#);
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &processing(
                    EMPTY,
                    &format!(
                        "    <qti-set-outcome-value identifier=\"EMPTY\">{neither}</qti-set-outcome-value>"
                    )
                )
            ),
            [
                "10:47: qti-equal has the tolerance 5%, which is neither a number nor a variable identifier"
            ]
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &processing(&declarations, &rules)),
            [
                "11:56: qti-equal in the absolute mode needs a tolerance of one or two values",
                "11:127: qti-equal in the absolute mode needs a tolerance of one or two values",
                "11:222: qti-equal has the tolerance 0; a tolerance is a positive number",
                "11:222: qti-equal names RESPONSE, a response variable; it must name a template or an outcome variable",
                "11:316: qti-equal names NOPE, which the item does not declare",
            ]
        );
    }

    // qti/content-model#Correct response that the match_correct template lacks
    #[test]
    fn match_correct_needs_a_correct_response_and_score() {
        let text = item_document(RESPONSE, "", MATCH_CORRECT);
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "7:3: the match_correct template compares RESPONSE with its correct response, which neither its declaration nor template processing gives",
                "7:3: the match_correct template sets the outcome variable SCORE, which is not declared",
            ]
        );
        // A template reads and sets variables of these names alone, whatever
        // the item's interaction is bound to.
        let swapped = "  <qti-response-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>\n  <qti-outcome-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>";
        let named = RESPONSE.replace("RESPONSE", "ANSWER");
        for (declarations, line) in [(swapped, 8), (named.as_str(), 7)] {
            assert_eq!(
                diagnostics(
                    AssessmentItem::read,
                    &item_document(declarations, "", MATCH_CORRECT)
                ),
                [
                    format!(
                        "{line}:3: the match_correct template reads the response variable RESPONSE, which is not declared"
                    ),
                    format!(
                        "{line}:3: the match_correct template sets the outcome variable SCORE, which is not declared"
                    ),
                ]
            );
        }
    }

    #[test]
    fn template_processing_may_give_the_correct_response_match_correct_reads() {
        let declarations = [
            RESPONSE,
            SCORE,
            "  <qti-template-processing><qti-template-condition><qti-template-if><qti-null/></qti-template-if><qti-template-else>",
            "    <qti-set-correct-response identifier=\"RESPONSE\"><qti-base-value base-type=\"identifier\">A</qti-base-value></qti-set-correct-response>",
            "  </qti-template-else></qti-template-condition></qti-template-processing>",
        ];
        let text = item_document(&declarations.join("\n"), "", MATCH_CORRECT);
        let item = AssessmentItem::read(&text)
            .expect("template processing gives RESPONSE the correct response it compares");
        assert!(item.template_processing.is_some());
    }

    /// qti/content-model#Area in percentages of no graphic interaction
    /// The test of interpretation INT-091 of the conformance suite.
    #[test]
    fn an_area_in_percentages_is_of_the_image_of_its_variables_graphic_interaction() {
        let point = |identifier: &str| {
            format!(
                "  <qti-response-declaration identifier=\"{identifier}\" cardinality=\"single\" base-type=\"point\"><qti-area-mapping default-value=\"0\"><qti-area-map-entry shape=\"circle\" coords=\"50%,50%,10\" mapped-value=\"1\"/></qti-area-mapping></qti-response-declaration>"
            )
        };
        let declarations = format!("{}\n{}\n{SCORE}", point("RESPONSE"), point("LOOSE"));
        let body = "    <qti-select-point-interaction response-identifier=\"RESPONSE\" max-choices=\"1\"><img src=\"mars.png\" alt=\"Mars\" width=\"200\" height=\"100\"/></qti-select-point-interaction>";
        let rules = "  <qti-response-processing>\n    <qti-response-condition><qti-response-if><qti-inside shape=\"rect\" coords=\"0,0,50%,50%\"><qti-variable identifier=\"RESPONSE\"/></qti-inside><qti-set-outcome-value identifier=\"SCORE\"><qti-map-response-point identifier=\"RESPONSE\"/></qti-set-outcome-value></qti-response-if></qti-response-condition>\n    <qti-response-condition><qti-response-if><qti-inside shape=\"rect\" coords=\"0,0,50%,50%\"><qti-variable identifier=\"LOOSE\"/></qti-inside><qti-set-outcome-value identifier=\"SCORE\"><qti-map-response-point identifier=\"LOOSE\"/></qti-set-outcome-value></qti-response-if></qti-response-condition>\n  </qti-response-processing>";
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, body, rules)
            ),
            [
                "11:46: qti-inside has the coordinates 0,0,50%,50% in percentages, which no image \
                 anchors: a percentage is of the image of the graphic interaction the area's \
                 variable is bound to (interpretation INT-091)",
                "11:181: qti-map-response-point maps LOOSE, whose area mapping holds an area in \
                 percentages, which no image anchors: a percentage is of the image of the \
                 graphic interaction the area's variable is bound to (interpretation INT-091)",
            ]
        );
        let template = "  <qti-response-processing template=\"https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response_point\"/>";
        let declarations = format!("{}\n{SCORE}", point("RESPONSE"));
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, "", template)
            ),
            [
                "8:3: the map_response_point template maps RESPONSE, whose area mapping holds an \
                 area in percentages, which no image anchors: a percentage is of the image of the \
                 graphic interaction the area's variable is bound to (interpretation INT-091)"
            ]
        );
        AssessmentItem::read(&item_document(&declarations, body, template))
            .expect("the image of the select point interaction anchors the percentages");
    }

    /// The test of interpretation INT-091 of the conformance suite.
    #[test]
    fn the_image_of_each_graphic_interaction_anchors_percentages() {
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        let choice = "<qti-hotspot-choice identifier=\"H\" shape=\"circle\" coords=\"1,1,1\"/>";
        let associable = "<qti-associable-hotspot identifier=\"H\" shape=\"circle\" coords=\"1,1,1\" match-max=\"1\"/>";
        let gap = "<qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text>";
        let cases = [
            ("single", "identifier", "hotspot", choice.to_owned()),
            ("ordered", "identifier", "graphic-order", choice.to_owned()),
            ("single", "pair", "graphic-associate", associable.to_owned()),
            (
                "multiple",
                "directedPair",
                "graphic-gap-match",
                format!("{gap}{associable}"),
            ),
            ("multiple", "point", "select-point", String::new()),
            ("single", "point", "position-object", image.to_owned()),
        ];
        for (cardinality, base_type, kind, content) in cases {
            let name = format!("qti-{kind}-interaction");
            let body = if kind == "position-object" {
                format!(
                    "<qti-position-object-stage>{image}<{name} response-identifier=\"R\">{content}</{name}></qti-position-object-stage>"
                )
            } else {
                format!("<{name} response-identifier=\"R\">{image}{content}</{name}>")
            };
            let declarations = format!(
                "  <qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\" base-type=\"{base_type}\"/>"
            );
            let rules = "  <qti-response-processing><qti-response-condition><qti-response-if><qti-inside shape=\"rect\" coords=\"0,0,50%,50%\"><qti-variable identifier=\"R\"/></qti-inside><qti-exit-response/></qti-response-if></qti-response-condition></qti-response-processing>";
            AssessmentItem::read(&item_document(&declarations, &body, rules))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }

    /// qti/content-model#Rounding to no significant figure
    #[test]
    fn a_number_is_rounded_to_figures_its_mode_has() {
        let rounded = |attributes: &str| {
            format!(
                "<qti-round-to {attributes}><qti-base-value base-type=\"float\">1</qti-base-value></qti-round-to>\n"
            )
        };
        let equal = |attributes: &str| {
            format!(
                "<qti-equal-rounded {attributes}><qti-base-value base-type=\"float\">1</qti-base-value><qti-base-value base-type=\"float\">1</qti-base-value></qti-equal-rounded>\n"
            )
        };
        let processing = format!(
            "<qti-response-processing><qti-set-outcome-value identifier=\"ANY\"><qti-multiple>\n{}</qti-multiple></qti-set-outcome-value></qti-response-processing>",
            [
                rounded("rounding-mode=\"significantFigures\" figures=\"1\""),
                rounded("rounding-mode=\"significantFigures\" figures=\"0\""),
                rounded("rounding-mode=\"decimalPlaces\" figures=\"0\""),
                rounded("rounding-mode=\"decimalPlaces\" figures=\"-1\""),
                equal("figures=\"0\""),
                equal("rounding-mode=\"decimalPlaces\" figures=\"0\""),
            ]
            .concat()
        );
        let declarations = "<qti-outcome-declaration identifier=\"ANY\" cardinality=\"multiple\" base-type=\"float\"/>";
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(declarations, "", &processing)
            ),
            [
                "9:1: qti-round-to rounds to 0 figures; in the significantFigures mode it must be at least 1",
                "11:1: qti-round-to rounds to -1 figures; in the decimalPlaces mode it must be at least 0",
                "12:1: qti-equal-rounded rounds to 0 figures; in the significantFigures mode it must be at least 1",
            ]
        );
    }
}
