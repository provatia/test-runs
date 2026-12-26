//! The targets of branch rules: what the QTI 3.0.1 information model allows
//! (sections 5.23, 5.98, and 7.5).

use super::structure::{Named, NodeKind, Structure};
use crate::test::BranchRule;
use crate::validate::Report;

/// The targets of a branch rule that name no node of the test.
const RESERVED_TARGETS: [&str; 3] = ["EXIT_SECTION", "EXIT_TESTPART", "EXIT_TEST"];

/// A branch rule, with the number of the node it belongs to, and the
/// inclusion of the section document it is written in, if it is written in
/// one.
pub(super) struct Rule<'m> {
    pub(super) owner: usize,
    pub(super) branch: &'m BranchRule,
    pub(super) inclusion: Option<usize>,
}

impl Structure<'_> {
    /// Reports each branch rule whose target the information model does not
    /// allow. A target that names no node is reported when the walk knows
    /// every node and `whole_test` is set: a section document read alone
    /// may branch to a node of the test that includes it.
    pub(super) fn check_targets(&self, report: &mut Report<'_>, whole_test: bool) {
        for Rule {
            owner,
            branch,
            inclusion,
        } in &self.rules
        {
            let target = &branch.target;
            if RESERVED_TARGETS.contains(&target.as_str()) {
                continue;
            }
            let owner = &self.nodes[*owner];
            let problem = match self.named(target.as_str()) {
                Named::Nothing if whole_test && self.complete => {
                    Some("which names no test part, section, or item reference of the test")
                }
                Named::Node(node) if !self.is_visible_from(node.inclusion, *inclusion) => Some(
                    "which is inside a section document a qti-assessment-section-ref includes; a \
                     branch rule may target the reference but nothing inside the section it \
                     includes",
                ),
                Named::Node(node) if owner.kind == NodeKind::TestPart => {
                    (node.kind != NodeKind::TestPart || node.start <= owner.start)
                        .then_some("but a branch rule of a test part must target a later test part")
                }
                Named::Node(node) if node.kind == NodeKind::TestPart || node.part != owner.part => {
                    Some(
                        "but a branch rule of a section or an item reference must target a \
                         section or an item reference of its own test part",
                    )
                }
                Named::Node(node) if node.start <= owner.end => Some(
                    "which does not follow the section or item reference the rule belongs to; a \
                     branch rule targets what has not been presented",
                ),
                Named::Node(node) if node.repeated => Some(
                    "an item reference that a selection with replacement may present more than \
                     once, which a branch rule must not target",
                ),
                _ => None,
            };
            if let Some(problem) = problem {
                self.report_in(report, *inclusion).at(
                    &branch.location,
                    format!("qti-branch-rule targets {target}, {problem}"),
                );
            }
        }
    }

    /// Whether a branch rule written in the section document `from`, or in
    /// the document checked for `None`, may target a node of the section
    /// document `target`: the document that holds the rule, or one that
    /// includes it, holds the node, since a referenced section is a leaf
    /// for branching.
    fn is_visible_from(&self, target: Option<usize>, from: Option<usize>) -> bool {
        let (Some(target), Some(from)) = (target, from) else {
            return target.is_none();
        };
        self.inclusions
            .get(target)
            .and_then(|including| including.last)
            .is_some_and(|last| (target..=last).contains(&from))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use crate::AssessmentTest;
    use crate::test_support::diagnostics;
    use crate::validate::test::tests::{section_document, with_sections};
    use crate::validate::tests::test_document;

    const TRUE: &str = "<qti-base-value base-type=\"boolean\">true</qti-base-value>";

    /// A branch rule that targets `target` when true.
    pub(in crate::validate::test) fn branch_rule(target: &str) -> String {
        format!("<qti-branch-rule target=\"{target}\">{TRUE}</qti-branch-rule>")
    }

    /// qti/content-model#Backward branch target
    #[test]
    fn a_branch_rule_targets_what_follows_it() {
        let sections = format!(
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\"/>\n      <qti-assessment-item-ref identifier=\"I2\" href=\"b.xml\">{}</qti-assessment-item-ref>\n      <qti-assessment-item-ref identifier=\"I3\" href=\"c.xml\">{}</qti-assessment-item-ref>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"T\" title=\"s\" visible=\"true\">{}<qti-assessment-item-ref identifier=\"I4\" href=\"d.xml\"/></qti-assessment-section>",
            branch_rule("I1"),
            branch_rule("S"),
            branch_rule("I4"),
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &test_document("", &sections, "")),
            [
                "6:61: qti-branch-rule targets I1, which does not follow the section or item reference the rule belongs to; a branch rule targets what has not been presented",
                "7:61: qti-branch-rule targets S, which does not follow the section or item reference the rule belongs to; a branch rule targets what has not been presented",
                "9:69: qti-branch-rule targets I4, which does not follow the section or item reference the rule belongs to; a branch rule targets what has not been presented",
            ]
        );
    }

    /// qti/content-model#Branch to an item selected with replacement
    /// qti/content-model#Branch into a section selected with replacement
    #[test]
    fn a_branch_rule_does_not_target_an_item_selected_with_replacement() {
        let item = "<qti-assessment-item-ref identifier=\"I3\" href=\"c.xml\"/>";
        let section = format!(
            "<qti-assessment-section identifier=\"S3\" title=\"s\" visible=\"true\">{item}</qti-assessment-section>"
        );
        for member in [item, &section] {
            let test = |with_replacement: bool| {
                let sections = format!(
                    "    <qti-assessment-section identifier=\"S1\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\">{}</qti-assessment-item-ref>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"S2\" title=\"s\" visible=\"true\">\n      <qti-selection select=\"2\" with-replacement=\"{with_replacement}\"/>\n      <qti-assessment-item-ref identifier=\"I2\" href=\"b.xml\"/>\n      {member}\n    </qti-assessment-section>",
                    branch_rule("I3"),
                );
                test_document("", &sections, "")
            };
            AssessmentTest::read(&test(false)).expect("each item is presented once");
            assert_eq!(
                diagnostics(AssessmentTest::read, &test(true)),
                [
                    "5:61: qti-branch-rule targets I3, an item reference that a selection with replacement may present more than once, which a branch rule must not target"
                ]
            );
        }
    }

    /// qti/content-model#Branch into a referenced section
    #[test]
    fn a_branch_rule_does_not_target_inside_a_referenced_section() {
        let documents = [(
            "moons.xml".to_owned(),
            section_document(
                "moons",
                "<qti-assessment-item-ref identifier=\"q7\" href=\"q7.xml\"/>",
            ),
        )];
        let sections = format!(
            "    <qti-assessment-section identifier=\"s1\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"q1\" href=\"q1.xml\">{}{}{}</qti-assessment-item-ref>\n    </qti-assessment-section>\n    <qti-assessment-section-ref identifier=\"s2\" href=\"moons.xml\"/>",
            branch_rule("q7"),
            branch_rule("s2"),
            branch_rule("moons"),
        );
        let text = test_document("", &sections, "");
        assert_eq!(
            with_sections(&text, &documents),
            [
                "5:62: qti-branch-rule targets q7, which is inside a section document a qti-assessment-section-ref includes; a branch rule may target the reference but nothing inside the section it includes"
            ]
        );
    }

    /// qti/content-model#Branch to a later section of the same test part
    #[test]
    fn a_branch_rule_may_target_a_later_section_of_its_test_part() {
        let sections = format!(
            "    <qti-assessment-section identifier=\"S1\" title=\"s\" visible=\"true\">{}\n      <qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\">{}</qti-assessment-item-ref>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"S2\" title=\"s\" visible=\"true\"/>\n    <qti-assessment-section identifier=\"S3\" title=\"s\" visible=\"true\"/>",
            branch_rule("S2"),
            branch_rule("S3"),
        );
        assert!(AssessmentTest::read(&test_document("", &sections, "")).is_ok());
    }

    #[test]
    fn a_branch_rule_of_a_test_part_targets_a_later_test_part() {
        let text = format!(
            "<qti-assessment-test xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"t\" title=\"t\">\n  <qti-test-part identifier=\"P1\" navigation-mode=\"linear\" submission-mode=\"individual\">{}<qti-assessment-section identifier=\"S1\" title=\"s\" visible=\"true\">{}</qti-assessment-section></qti-test-part>\n  <qti-test-part identifier=\"P2\" navigation-mode=\"linear\" submission-mode=\"individual\">{}<qti-assessment-section identifier=\"S2\" title=\"s\" visible=\"true\"/></qti-test-part>\n</qti-assessment-test>",
            branch_rule("S1"),
            branch_rule("S2"),
            branch_rule("P2"),
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "2:88: qti-branch-rule targets S1, but a branch rule of a test part must target a later test part",
                "2:257: qti-branch-rule targets S2, but a branch rule of a section or an item reference must target a section or an item reference of its own test part",
                "3:88: qti-branch-rule targets P2, but a branch rule of a test part must target a later test part",
            ]
        );
    }

    /// qti/content-model#Identifier of two sections
    #[test]
    fn an_identifier_of_two_nodes_makes_no_branch_rule_wrong() {
        let part = |identifier: &str, sections: &str| {
            format!(
                "  <qti-test-part identifier=\"{identifier}\" navigation-mode=\"linear\" submission-mode=\"individual\">\n{sections}\n  </qti-test-part>"
            )
        };
        let section = |identifier: &str, item: &str, rule: &str| {
            format!(
                "    <qti-assessment-section identifier=\"{identifier}\" title=\"s\" visible=\"true\">{rule}<qti-assessment-item-ref identifier=\"{item}\" href=\"a.xml\"/></qti-assessment-section>"
            )
        };
        let test = |parts: [String; 2]| {
            format!(
                "<qti-assessment-test xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"t\" title=\"t\">\n{}\n</qti-assessment-test>",
                parts.join("\n")
            )
        };
        let owner = [
            part("P1", &section("S1", "I1", "")),
            part(
                "P2",
                &[
                    section("S1", "I2", &branch_rule("S2")),
                    section("S2", "I3", ""),
                ]
                .join("\n"),
            ),
        ];
        let target = [
            part("P1", &section("S1", "I1", "")),
            part(
                "P2",
                &[
                    section("S2", "I2", &branch_rule("S1")),
                    section("S1", "I3", ""),
                ]
                .join("\n"),
            ),
        ];
        for (parts, line) in [(owner, 6), (target, 7)] {
            assert_eq!(
                diagnostics(AssessmentTest::read, &test(parts)),
                [format!(
                    "{line}:5: qti-assessment-section has the identifier S1, which the qti-assessment-section at 3:5 already has; it must be unique in the document"
                )]
            );
        }
    }

    #[test]
    fn a_branch_rule_targets_a_node_of_the_test() {
        let sections = format!(
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\">{}{}</qti-assessment-item-ref>\n    </qti-assessment-section>",
            branch_rule("NOWHERE"),
            branch_rule("EXIT_TESTPART"),
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &test_document("", &sections, "")),
            [
                "5:60: qti-branch-rule targets NOWHERE, which names no test part, section, or item reference of the test"
            ]
        );
    }

    #[test]
    fn a_branch_rule_does_not_target_inside_the_section_document_before() {
        let document = |section: &str, members: &str| {
            let name = format!("{section}.xml");
            (name, section_document(section, members))
        };
        let rule = branch_rule("q1");
        let documents = [
            document(
                "moons",
                "<qti-assessment-item-ref identifier=\"q1\" href=\"phobos.xml\"/>",
            ),
            document(
                "rings",
                &format!(
                    "<qti-assessment-item-ref identifier=\"q2\" href=\"saturn.xml\">{rule}</qti-assessment-item-ref>"
                ),
            ),
        ];
        let sections = "    <qti-assessment-section-ref identifier=\"R1\" href=\"moons.xml\"/>\n    <qti-assessment-section-ref identifier=\"R2\" href=\"rings.xml\"/>";
        assert_eq!(
            with_sections(&test_document("", sections, ""), &documents),
            [
                "5:5: in the section document rings.xml that qti-assessment-section-ref R2 \
                 includes, at 1:180: qti-branch-rule targets q1, which is inside a section \
                 document a qti-assessment-section-ref includes; a branch rule may target the \
                 reference but nothing inside the section it includes"
            ]
        );
    }

    #[test]
    fn a_branch_rule_of_an_included_section_document_is_checked() {
        let documents = [(
            "moons.xml".to_owned(),
            section_document(
                "moons",
                &format!(
                    "<qti-assessment-item-ref identifier=\"q1\" href=\"phobos.xml\"/><qti-assessment-item-ref identifier=\"q2\" href=\"deimos.xml\">{}</qti-assessment-item-ref>",
                    branch_rule("I"),
                ),
            ),
        )];
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"mars.xml\"/>\n    </qti-assessment-section>\n    <qti-assessment-section-ref identifier=\"R\" href=\"moons.xml\"/>";
        assert_eq!(
            with_sections(&test_document("", sections, ""), &documents),
            [
                "7:5: in the section document moons.xml that qti-assessment-section-ref R \
                 includes, at 1:240: qti-branch-rule targets I, which does not follow the section \
                 or item reference the rule belongs to; a branch rule targets what has not been \
                 presented"
            ]
        );
    }
}
