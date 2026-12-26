//! The checks of a test and of a section document: the identifiers of its
//! structure are unique, its branch rules target what the information
//! model allows, and its outcome processing, conditions, and feedback name what
//! the test declares.

mod branch_rules;
mod sections;
mod structure;
mod variables;

use super::expressions::{self, Wanted};
use super::{Report, body, item};
use crate::diagnostics::Position;
use crate::element::read::Reporter;
use crate::test::{AssessmentSection, AssessmentTest, Controls};
use structure::{SectionDocuments, Structure};
use variables::{InContext, ItemDocuments, TestVariables};

/// Checks a test whose model could be built, whatever reading reported,
/// with the section documents its section references include and the
/// items its item references name.
pub(crate) fn test<'m>(
    reporter: &mut Reporter,
    test: &'m AssessmentTest,
    root: Position,
    documents: SectionDocuments<'m>,
    items: ItemDocuments<'m>,
) {
    let mut report = Report::new(reporter, root);
    let mut structure = Structure::new(documents);
    for part in &test.test_parts {
        structure.test_part(&mut report, part);
    }
    structure.check_targets(&mut report, true);

    let variables = TestVariables::declared_by(&mut report, test, &structure, items);
    let elsewhere = InContext {
        variables: &variables,
        outcome_processing: false,
    };
    let outcome_processing = InContext {
        variables: &variables,
        outcome_processing: true,
    };
    for declaration in &test.outcome_declarations {
        item::mastery_value(&mut report, declaration);
        item::lookup_values(&mut report, declaration);
    }
    for (inclusion, controls) in &structure.controls {
        conditions(
            &mut structure.report_in(&mut report, *inclusion),
            &elsewhere,
            controls,
        );
    }
    for (inclusion, item_ref) in &structure.item_refs {
        let mut report = structure.report_in(&mut report, *inclusion);
        variables.template_defaults(&mut report, item_ref);
        for default in &item_ref.template_defaults {
            let expression = &default.expression;
            item::excluded_expression(&mut report, "a template default", expression);
            let mut report = report.within(&item_ref.location);
            expressions::expression(&elsewhere, &mut report, expression);
        }
    }
    if let Some(processing) = &test.outcome_processing {
        expressions::rules(&outcome_processing, &mut report, &processing.rules);
    }
    let feedbacks = test
        .test_feedbacks
        .iter()
        .chain(test.test_parts.iter().flat_map(|part| &part.test_feedbacks));
    for feedback in feedbacks {
        let (element, identifier) = ("qti-test-feedback", &feedback.outcome_identifier);
        let location = &feedback.location;
        expressions::variable(
            &outcome_processing,
            &mut report,
            element,
            identifier,
            Wanted::OutcomeThatShows,
            location,
        );
        body::unanswered(
            &mut report,
            &outcome_processing,
            "a qti-test-feedback",
            feedback,
        );
    }
    let rubric_blocks = test.rubric_blocks.iter().map(|block| (None, block));
    for (inclusion, block) in structure.rubric_blocks.iter().copied().chain(rubric_blocks) {
        let mut report = structure.report_in(&mut report, inclusion);
        body::unanswered(
            &mut report,
            &outcome_processing,
            "a qti-rubric-block",
            block,
        );
    }
}

/// Checks a section document whose model could be built, whatever reading
/// reported. A branch rule may target a node of the test that includes the
/// document, so a target the document does not hold is not reported.
pub(crate) fn section(reporter: &mut Reporter, section: &AssessmentSection, root: Position) {
    let mut report = Report::new(reporter, root);
    let mut structure = Structure::new(&|_, _| None);
    structure.section(&mut report, section, 0, None, None, true);
    structure.check_targets(&mut report, false);
}

/// Checks the expressions of the pre-conditions and branch rules of
/// `controls`, which `variables` resolves outside outcome processing.
fn conditions(report: &mut Report<'_>, variables: &InContext<'_, '_, '_>, controls: &Controls) {
    for condition in &controls.pre_conditions {
        item::excluded_expression(report, "a pre-condition", &condition.expression);
        expressions::condition(variables, report, &condition.expression);
    }
    for rule in &controls.branch_rules {
        item::excluded_expression(report, "a branch rule", &rule.expression);
        let mut report = report.within(&rule.location);
        expressions::condition(variables, &mut report, &rule.expression);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{diagnostics, messages};
    use crate::validate::tests::test_document;

    /// The section document whose section `identifier` holds `members`.
    pub(super) fn section_document(identifier: &str, members: &str) -> AssessmentSection {
        AssessmentSection::read(&format!(
            "<qti-assessment-section xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"{identifier}\" title=\"s\" visible=\"true\">{members}</qti-assessment-section>"
        ))
        .expect("the section document reads")
    }

    /// The diagnostics of the test `text`, read with the section documents
    /// `documents`, each named by the `href` that includes it.
    pub(super) fn with_sections(
        text: &str,
        documents: &[(String, AssessmentSection)],
    ) -> Vec<String> {
        let tree = crate::xml::parse(text).expect("the test parses");
        let documents = |_: Option<&str>, href: &str| {
            documents
                .iter()
                .find(|(written, _)| written == href)
                .map(|(written, section)| (written.as_str(), section))
        };
        messages(
            AssessmentTest::read_tree_with_sections(&tree, documents)
                .expect_err("the test is rejected"),
        )
    }

    /// The test of interpretation INT-138 of the conformance suite.
    /// qti/content-model#Interaction in a rubric block of a test
    #[test]
    fn a_test_asks_nothing_outside_its_items() {
        let asks = "<qti-content-body>\n<p><qti-inline-choice-interaction response-identifier=\"I.R\"><qti-inline-choice identifier=\"P\">p</qti-inline-choice></qti-inline-choice-interaction><qti-gap identifier=\"G\"/></p></qti-content-body>";
        let outcome = "<qti-outcome-declaration identifier=\"GRADE\" cardinality=\"single\" base-type=\"identifier\"/>";
        let sections = format!(
            "<qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"><qti-rubric-block view=\"candidate\">{asks}</qti-rubric-block><qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/></qti-assessment-section>"
        );
        let feedback = format!(
            "<qti-test-feedback access=\"atEnd\" outcome-identifier=\"GRADE\" show-hide=\"show\" identifier=\"A\">{asks}</qti-test-feedback>"
        );
        let refused = |line: usize, holder: &str| {
            [
                format!(
                    "{line}:4: qti-inline-choice-interaction is inside {holder}, which must not contain an interaction"
                ),
                format!("{line}:148: qti-gap must be inside a qti-gap-match-interaction"),
            ]
        };
        assert_eq!(
            diagnostics(
                AssessmentTest::read,
                &test_document(outcome, &sections, &feedback)
            ),
            [
                refused(5, "a qti-rubric-block"),
                refused(8, "a qti-test-feedback")
            ]
            .concat()
        );
    }
}
