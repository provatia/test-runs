//! Template processing: how an item's template variables are given their
//! values, before the candidate sees the item.

use super::{
    Condition, Rule, SetElement, SetValue, branch_expressions, branch_rules, read_condition,
    read_rules,
};
use crate::expression::Expression;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-template-processing`: the rules that give an item's template
/// variables their values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateProcessing {
    /// The rules, at least one, in the order they run.
    pub rules: Vec<TemplateRule>,
}

impl TemplateProcessing {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let rules = read_rules(reporter, element)?;
        if rules.is_empty() {
            return reporter.reject(
                element.position,
                "qti-template-processing needs at least one rule",
            );
        }
        Ok(Self { rules })
    }
}

impl WriteXml for TemplateProcessing {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-template-processing",
            WrittenAttributes::new(),
            |writer| write::each(writer, &self.rules),
        );
    }
}

/// A rule of template processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateRule {
    /// `qti-template-condition`.
    TemplateCondition(Condition<TemplateRule>),
    /// `qti-set-template-value`.
    SetTemplateValue(SetValue),
    /// `qti-set-correct-response`: sets the correct response of a response
    /// variable.
    SetCorrectResponse(SetValue),
    /// `qti-set-default-value`: sets the default value of a response or
    /// outcome variable.
    SetDefaultValue(SetValue),
    /// `qti-exit-template`: ends template processing.
    ExitTemplate,
    /// `qti-template-constraint`: when its expression is not true, the
    /// template variables return to their defaults and template processing
    /// starts again, up to a finite number of times that the QTI 3.0.1
    /// information model assumes to be 100.
    TemplateConstraint(Expression),
}

impl Rule for TemplateRule {
    const CONDITION: [&'static str; 4] = [
        "qti-template-condition",
        "qti-template-if",
        "qti-template-else-if",
        "qti-template-else",
    ];

    fn read(reporter: &mut Reporter, element: &Element, parent: &Element) -> Read<Self> {
        match read::qti_local(&element.name) {
            Some("qti-template-condition") => {
                read_condition(reporter, element).map(TemplateRule::TemplateCondition)
            }
            Some("qti-set-template-value") => {
                SetValue::read(reporter, element).map(TemplateRule::SetTemplateValue)
            }
            Some("qti-set-correct-response") => {
                SetValue::read(reporter, element).map(TemplateRule::SetCorrectResponse)
            }
            Some("qti-set-default-value") => {
                SetValue::read(reporter, element).map(TemplateRule::SetDefaultValue)
            }
            Some("qti-exit-template") => {
                Attributes::new(element).finish(reporter);
                Children::new(reporter, element).finish(reporter);
                Ok(TemplateRule::ExitTemplate)
            }
            Some("qti-template-constraint") => {
                Attributes::new(element).finish(reporter);
                Expression::read_content_of(reporter, element).map(TemplateRule::TemplateConstraint)
            }
            _ => read::not_allowed(reporter, element, parent),
        }
    }

    fn set(&self) -> Option<(SetElement, &SetValue)> {
        match self {
            TemplateRule::SetTemplateValue(set) => Some((SetElement::TemplateValue, set)),
            TemplateRule::SetCorrectResponse(set) => Some((SetElement::CorrectResponse, set)),
            TemplateRule::SetDefaultValue(set) => Some((SetElement::DefaultValue, set)),
            TemplateRule::TemplateCondition(_)
            | TemplateRule::ExitTemplate
            | TemplateRule::TemplateConstraint(_) => None,
        }
    }

    fn held(&self) -> Vec<&Self> {
        match self {
            TemplateRule::TemplateCondition(condition) => branch_rules(condition).collect(),
            _ => Vec::new(),
        }
    }

    fn expressions(&self) -> Vec<&Expression> {
        match self {
            TemplateRule::TemplateCondition(condition) => branch_expressions(condition).collect(),
            TemplateRule::TemplateConstraint(constraint) => vec![constraint],
            _ => self
                .set()
                .map(|(_, set)| &set.expression)
                .into_iter()
                .collect(),
        }
    }
}

impl WriteXml for TemplateRule {
    fn write(&self, writer: &mut Writer) {
        match self {
            TemplateRule::TemplateCondition(condition) => condition.write(writer),
            TemplateRule::SetTemplateValue(set) => set.write_as(writer, SetElement::TemplateValue),
            TemplateRule::SetCorrectResponse(set) => {
                set.write_as(writer, SetElement::CorrectResponse);
            }
            TemplateRule::SetDefaultValue(set) => set.write_as(writer, SetElement::DefaultValue),
            TemplateRule::ExitTemplate => {
                writer.empty("qti-exit-template", WrittenAttributes::new());
            }
            TemplateRule::TemplateConstraint(expression) => {
                writer.elements(
                    "qti-template-constraint",
                    WrittenAttributes::new(),
                    |writer| expression.write(writer),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentItem;
    use crate::expression::RandomInteger;
    use crate::test_support::messages;

    /// An item that declares the response variable `RESPONSE`, the outcome
    /// variable `SCORE`, and the template variables `A` and `n`, and whose
    /// template processing holds `rules`, which start on line 3.
    fn item(rules: &str) -> Result<AssessmentItem, Vec<String>> {
        AssessmentItem::read(&format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\"><qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/><qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/><qti-template-declaration identifier=\"A\" cardinality=\"single\" base-type=\"integer\"/><qti-template-declaration identifier=\"n\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-template-processing>\n{rules}\n  </qti-template-processing>\n</qti-assessment-item>"
        ))
        .map_err(messages)
    }

    #[test]
    fn every_kind_of_template_rule_reads_in_order() {
        let rules = "<qti-template-condition><qti-template-if><qti-null/><qti-exit-template/></qti-template-if></qti-template-condition>\n<qti-set-template-value identifier=\"A\"><qti-random-integer max=\"9\" step=\"n\"/></qti-set-template-value>\n<qti-set-correct-response identifier=\"RESPONSE\"><qti-null/></qti-set-correct-response>\n<qti-set-default-value identifier=\"SCORE\"><qti-random-float min=\"0.5\" max=\"1\"/></qti-set-default-value>\n<qti-template-constraint><qti-null/></qti-template-constraint>";
        let processing = item(rules)
            .expect("the item reads")
            .template_processing
            .expect("the item has template processing");
        let [
            TemplateRule::TemplateCondition(condition),
            TemplateRule::SetTemplateValue(template_value),
            TemplateRule::SetCorrectResponse(correct_response),
            TemplateRule::SetDefaultValue(default_value),
            TemplateRule::TemplateConstraint(Expression::Null),
        ] = &processing.rules[..]
        else {
            panic!("the rules read as written: {:?}", processing.rules)
        };
        assert_eq!(condition.if_branch.rules, [TemplateRule::ExitTemplate]);
        let Expression::RandomInteger(RandomInteger { min, max, step, .. }) =
            &template_value.expression
        else {
            panic!("A is drawn at random")
        };
        assert_eq!(
            (min, max.to_string(), step.as_ref().map(ToString::to_string)),
            (&None, "9".to_owned(), Some("n".to_owned()))
        );
        assert_eq!(correct_response.identifier.as_str(), "RESPONSE");
        assert!(matches!(
            default_value.expression,
            Expression::RandomFloat(_)
        ));
    }

    #[test]
    fn template_processing_needs_a_rule_of_its_own_kind() {
        assert_eq!(
            item(""),
            Err(vec![
                "2:3: qti-template-processing needs at least one rule".to_owned()
            ])
        );
        assert_eq!(
            item("<qti-set-outcome-value identifier=\"SCORE\"><qti-null/></qti-set-outcome-value>"),
            Err(vec![
                "3:1: qti-set-outcome-value is not allowed here in qti-template-processing"
                    .to_owned()
            ])
        );
    }

    /// The test of interpretation INT-020 of the conformance suite.
    #[test]
    fn a_template_constraint_may_sit_in_a_branch_of_a_condition() {
        let rules = "<qti-template-condition><qti-template-if><qti-null/><qti-set-template-value identifier=\"A\"><qti-random-integer max=\"9\"/></qti-set-template-value><qti-template-constraint><qti-gt><qti-variable identifier=\"A\"/><qti-base-value base-type=\"integer\">1</qti-base-value></qti-gt></qti-template-constraint></qti-template-if></qti-template-condition>";
        let processing = item(rules)
            .expect("the item reads")
            .template_processing
            .expect("the item has template processing");
        let [TemplateRule::TemplateCondition(condition)] = &processing.rules[..] else {
            panic!("the rules read as written: {:?}", processing.rules)
        };
        assert!(matches!(
            condition.if_branch.rules[..],
            [
                TemplateRule::SetTemplateValue(_),
                TemplateRule::TemplateConstraint(_)
            ]
        ));
    }

    #[test]
    fn a_random_number_needs_its_greatest_value() {
        assert_eq!(
            item(
                "<qti-set-template-value identifier=\"A\"><qti-random-integer min=\"1\"/></qti-set-template-value>"
            ),
            Err(vec![
                "3:40: qti-random-integer lacks the required attribute max".to_owned()
            ])
        );
    }
}
