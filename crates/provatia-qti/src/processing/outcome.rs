//! Outcome processing: how a test's outcomes are computed.

use super::{
    Condition, Rule, SetElement, SetValue, branch_expressions, branch_rules, processing_rules,
    read_condition, read_rules,
};
use crate::expression::Expression;
use crate::extension::{Include, is_include};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// `qti-outcome-processing`: the rules that compute a test's outcomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeProcessing {
    /// The rules, in the order they run.
    pub rules: Vec<OutcomeRule>,
}

impl OutcomeProcessing {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let rules = read_rules(reporter, element)?;
        Ok(Self { rules })
    }
}

impl WriteXml for OutcomeProcessing {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-outcome-processing",
            WrittenAttributes::new(),
            |writer| {
                write::each(writer, &self.rules);
            },
        );
    }
}

processing_rules! {
    /// A rule of outcome processing.
    OutcomeRule {
        OutcomeCondition = [
            "qti-outcome-condition",
            "qti-outcome-if",
            "qti-outcome-else-if",
            "qti-outcome-else"
        ],
        OutcomeProcessingFragment = "qti-outcome-processing-fragment",
        /// `qti-exit-test`: ends this run of outcome processing.
        ExitTest = "qti-exit-test",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentTest;
    use crate::test_support::messages;

    /// A test that declares `SCORE`, and `GRADE` with a lookup table, and
    /// whose outcome processing holds `rules`, which start on line 8.
    fn test(rules: &str) -> Result<AssessmentTest, Vec<String>> {
        AssessmentTest::read(&format!(
            "<qti-assessment-test xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" xmlns:v=\"urn:example:vendor\" identifier=\"t\" title=\"t\">\n  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/><qti-outcome-declaration identifier=\"GRADE\" cardinality=\"single\" base-type=\"string\"><qti-interpolation-table><qti-interpolation-table-entry source-value=\"0.5\" target-value=\"pass\"/></qti-interpolation-table></qti-outcome-declaration>\n  <qti-test-part identifier=\"P\" navigation-mode=\"linear\" submission-mode=\"individual\">\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>\n  </qti-test-part>\n  <qti-outcome-processing>\n{rules}\n  </qti-outcome-processing>\n</qti-assessment-test>"
        ))
        .map_err(messages)
    }

    #[test]
    fn every_kind_of_outcome_rule_reads_in_order() {
        let rules = "<qti-outcome-condition><qti-outcome-if><qti-null/><qti-exit-test/></qti-outcome-if><qti-outcome-else/></qti-outcome-condition>\n<qti-outcome-processing-fragment><qti-set-outcome-value identifier=\"SCORE\"><qti-number-correct section-identifier=\"S\"/></qti-set-outcome-value></qti-outcome-processing-fragment>\n<qti-lookup-outcome-value identifier=\"GRADE\"><qti-custom-operator class=\"Grade\" v:engine=\"cas\"><qti-null/></qti-custom-operator></qti-lookup-outcome-value>";
        let processing = test(rules)
            .expect("the test reads")
            .outcome_processing
            .expect("the test has outcome processing");
        let [
            OutcomeRule::OutcomeCondition(condition),
            OutcomeRule::OutcomeProcessingFragment(fragment),
            OutcomeRule::LookupOutcomeValue(lookup),
        ] = &processing.rules[..]
        else {
            panic!("the rules read as written: {:?}", processing.rules)
        };
        assert_eq!(condition.if_branch.rules, [OutcomeRule::ExitTest]);
        assert_eq!(condition.else_branch, Some(Vec::new()));
        assert!(matches!(
            &fragment[..],
            [OutcomeRule::SetOutcomeValue(set)] if matches!(set.expression, Expression::NumberCorrect(_))
        ));
        let Expression::CustomOperator(custom) = &lookup.expression else {
            panic!("the value looked up is a vendor's")
        };
        assert_eq!(
            custom.class.as_ref().map(ToString::to_string),
            Some("Grade".to_owned())
        );
        assert_eq!(
            (
                custom.extensions[0].name.as_str(),
                custom.operands.as_slice()
            ),
            ("engine", [Expression::Null].as_slice())
        );
    }

    #[test]
    fn a_custom_operator_keeps_only_attributes_of_other_namespaces() {
        assert_eq!(
            test(
                "<qti-set-outcome-value identifier=\"SCORE\"><qti-custom-operator engine=\"cas\"/></qti-set-outcome-value>"
            )
            .map(drop),
            Err(vec![
                "9:64: qti-custom-operator does not allow the attribute engine".to_owned()
            ])
        );
    }

    #[test]
    fn a_rule_of_response_processing_is_not_allowed() {
        assert_eq!(
            test("<qti-exit-response/>").map(drop),
            Err(vec![
                "9:1: qti-exit-response is not allowed here in qti-outcome-processing".to_owned()
            ])
        );
    }
}
