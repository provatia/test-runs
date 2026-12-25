//! The checks of one section: its selection is within its members, and it is
//! adaptive only where a delivery runs an adaptive section.

use crate::test::{AssessmentSection, AssessmentSectionRef, SectionAssembly, SectionMember};
use crate::validate::Report;

/// Reports `section` when it is adaptive and not where the CAT 1.0
/// implementation guide, section 2.3, allows one: "An adaptive section must
/// not have nested subsections and cannot be nested in another QTI
/// assessment section. That is, an adaptive section must be one of the
/// top-level sections in the QTI test part containing it, and must specify
/// all the items in the item pool directly". `top` is set for a section its
/// test part holds, itself or by a section reference, or that a section
/// document holds.
pub(super) fn adaptive(report: &mut Report<'_>, section: &AssessmentSection, top: bool) {
    if !matches!(section.assembly, SectionAssembly::Adaptive(_)) {
        return;
    }
    let identifier = &section.identifier;
    let restriction = "(CAT 1.0 implementation guide, section 2.3)";
    if !top {
        report.at(
            &section.location,
            format!(
                "qti-assessment-section {identifier} is adaptive and nested in another section; \
                 an adaptive section is one of the top-level sections of its test part \
                 {restriction}"
            ),
        );
    }
    if section
        .members
        .iter()
        .any(|member| !matches!(member, SectionMember::ItemRef(_)))
    {
        report.at(
            &section.location,
            format!(
                "qti-assessment-section {identifier} is adaptive and holds a member other than \
                 an item reference; an adaptive section names the items of its pool directly, \
                 without nested sections {restriction}"
            ),
        );
    }
}

/// Checks the `select` of the selection of `section`: a number of members
/// from 0, at most the number of its members unless it selects with
/// replacement, a sub-section counting as 1, "The number of children to
/// select may exceed the number of child elements defined only if
/// with-replacement is true" (QTI 3.0.1 information model, Table 5.129.1),
/// and at least the number of its required members, "It is an error if a
/// section contains a selection rule that selects fewer child elements than
/// the number of required elements it contains" (Table 4.2.2). The members
/// of a section that holds an `xi:include` are not known, and are not
/// counted. `included` gives the section a section reference includes, which
/// is required as one in the place of the reference would be, where it can
/// be read.
pub(super) fn selection<'m>(
    report: &mut Report<'_>,
    section: &'m AssessmentSection,
    included: impl Fn(&'m AssessmentSectionRef) -> Option<&'m AssessmentSection>,
) {
    let SectionAssembly::Rules {
        selection: Some(selection),
        ..
    } = &section.assembly
    else {
        return;
    };
    let select = *selection.select.value();
    let location = &section.location;
    let identifier = &section.identifier;
    if select < 0 {
        report.at(
            location,
            format!("qti-selection of {identifier} has select {select}; a selection selects 0 or more members"),
        );
        return;
    }
    if section
        .members
        .iter()
        .any(|member| matches!(member, SectionMember::Include(_)))
    {
        return;
    }
    let members = section.members.len();
    let required = section
        .members
        .iter()
        .filter(|member| {
            match member {
                SectionMember::ItemRef(item_ref) => item_ref.required.as_ref(),
                SectionMember::Section(sub_section) => sub_section.required.as_ref(),
                SectionMember::SectionRef(section_ref) => {
                    included(section_ref).and_then(|document| document.required.as_ref())
                }
                SectionMember::Include(_) => None,
            }
            .is_some_and(|required| *required.value())
        })
        .count();
    let select = usize::try_from(select).unwrap_or(usize::MAX);
    if select > members && !selects_with_replacement(section) {
        report.at(
            location,
            format!(
                "qti-selection of {identifier} selects {select} of its {members} members without replacement (Table 5.129.1)"
            ),
        );
    }
    if select < required {
        report.at(
            location,
            format!(
                "qti-selection of {identifier} selects {select}, fewer than its {required} required members (Table 4.2.2)"
            ),
        );
    }
}

/// Whether `section` selects its item references with replacement.
pub(super) fn selects_with_replacement(section: &AssessmentSection) -> bool {
    match &section.assembly {
        SectionAssembly::Rules {
            selection: Some(selection),
            ..
        } => selection
            .with_replacement
            .as_ref()
            .is_some_and(|value| *value.value()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::diagnostics;
    use crate::validate::test::tests::{section_document, with_sections};
    use crate::validate::tests::test_document;
    use crate::{AssessmentTest, Lexical};

    /// The adaptive selection of a section.
    const ADAPTIVE: &str = "<qti-adaptive-selection><qti-adaptive-engine-ref identifier=\"E\" href=\"engine.json\"/></qti-adaptive-selection>";

    /// qti/content-model#Selection of more members than a section holds
    #[test]
    fn a_selection_selects_from_0_to_the_members_and_at_least_the_required_ones() {
        let section = |identifier: &str, select: &str, required: &str| {
            format!(
                "    <qti-assessment-section identifier=\"{identifier}\" title=\"s\" visible=\"true\">\n      <qti-selection select=\"{select}\"/>\n      <qti-assessment-item-ref identifier=\"{identifier}1\" href=\"a.xml\" required=\"{required}\"/>\n      <qti-assessment-item-ref identifier=\"{identifier}2\" href=\"b.xml\" required=\"{required}\"/>\n      <qti-assessment-section identifier=\"{identifier}3\" title=\"s\" visible=\"false\"><qti-assessment-item-ref identifier=\"{identifier}4\" href=\"c.xml\"/></qti-assessment-section>\n    </qti-assessment-section>"
            )
        };
        let sections = [
            section("A", "3", "false"),
            section("B", "4", "false"),
            section("C", "-1", "false"),
            section("D", "1", "true"),
        ]
        .join("\n");
        // With replacement, more are selected than there are, and a required
        // section counts among the required members.
        let sections = format!(
            "{sections}\n    <qti-assessment-section identifier=\"E\" title=\"s\" visible=\"true\"><qti-selection select=\"2\" with-replacement=\"true\"/><qti-assessment-item-ref identifier=\"E1\" href=\"a.xml\"/></qti-assessment-section>\n    <qti-assessment-section identifier=\"F\" title=\"s\" visible=\"true\"><qti-selection select=\"0\"/><qti-assessment-section identifier=\"F1\" title=\"s\" visible=\"true\" required=\"true\"/></qti-assessment-section>"
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &test_document("", &sections, "")),
            [
                "10:5: qti-selection of B selects 4 of its 3 members without replacement (Table 5.129.1)",
                "16:5: qti-selection of C has select -1; a selection selects 0 or more members",
                "22:5: qti-selection of D selects 1, fewer than its 2 required members (Table 4.2.2)",
                "29:5: qti-selection of F selects 0, fewer than its 1 required members (Table 4.2.2)",
            ]
        );
    }

    #[test]
    fn a_selection_counts_a_section_document_that_is_required() {
        let mut documents = ["A", "B"].map(|identifier| {
            let mut document = section_document(identifier, "");
            document.required = Some(Lexical::new(true));
            (format!("{identifier}.xml"), document)
        });
        let test = test_document(
            "",
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-selection select=\"1\"/>\n      <qti-assessment-section-ref identifier=\"RA\" href=\"A.xml\"/>\n      <qti-assessment-section-ref identifier=\"RB\" href=\"B.xml\"/>\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"N\" title=\"s\" visible=\"true\"><qti-selection select=\"-1\"/></qti-assessment-section>",
            "",
        );
        let negative =
            "10:5: qti-selection of N has select -1; a selection selects 0 or more members";
        assert_eq!(
            with_sections(&test, &documents),
            [
                "4:5: qti-selection of S selects 1, fewer than its 2 required members (Table 4.2.2)",
                negative,
            ]
        );
        documents[1].1.required = None;
        assert_eq!(with_sections(&test, &documents), [negative]);
    }

    /// qti/content-model#Adaptive section nested in a section
    #[test]
    fn an_adaptive_section_is_a_top_level_section_of_item_references() {
        let sections = format!(
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-section identifier=\"A\" title=\"a\" visible=\"true\">{ADAPTIVE}<qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\"/></qti-assessment-section>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"B\" title=\"b\" visible=\"true\">{ADAPTIVE}\n      <qti-assessment-section identifier=\"C\" title=\"c\" visible=\"true\"><qti-assessment-item-ref identifier=\"I2\" href=\"a.xml\"/></qti-assessment-section>\n    </qti-assessment-section>"
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &test_document("", &sections, "")),
            [
                "5:7: qti-assessment-section A is adaptive and nested in another section; an \
                 adaptive section is one of the top-level sections of its test part (CAT 1.0 \
                 implementation guide, section 2.3)",
                "7:5: qti-assessment-section B is adaptive and holds a member other than an item \
                 reference; an adaptive section names the items of its pool directly, without \
                 nested sections (CAT 1.0 implementation guide, section 2.3)",
            ]
        );
    }

    #[test]
    fn an_adaptive_section_document_is_nested_where_a_section_refers_to_it() {
        let documents = [(
            "pool.xml".to_owned(),
            section_document(
                "POOL",
                &format!("{ADAPTIVE}<qti-assessment-item-ref identifier=\"I2\" href=\"b.xml\"/>"),
            ),
        )];
        let top = "    <qti-assessment-section-ref identifier=\"POOL\" href=\"pool.xml\"/>";
        assert_eq!(
            with_sections(
                &test_document(
                    "",
                    &format!(
                        "{top}\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"><qti-pre-condition><qti-variable identifier=\"NONE\"/></qti-pre-condition><qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\"/></qti-assessment-section>"
                    ),
                    ""
                ),
                &documents,
            ),
            ["5:88: qti-variable names NONE, which the test does not declare"],
            "a test part may hold the adaptive section of a section document"
        );
        let renamed = top.replace("identifier=\"POOL\"", "identifier=\"R\"");
        let messages = with_sections(
            &test_document(
                "",
                &format!(
                    "{renamed}\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"><qti-pre-condition><qti-variable identifier=\"NONE\"/></qti-pre-condition><qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\"/></qti-assessment-section>"
                ),
                "",
            ),
            &documents,
        );
        assert_eq!(
            messages,
            ["5:88: qti-variable names NONE, which the test does not declare"],
            "and so may one whose reference has another identifier"
        );
        let nested = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-section-ref identifier=\"POOL\" href=\"pool.xml\"/>\n    </qti-assessment-section>";
        assert_eq!(
            with_sections(&test_document("", nested, ""), &documents),
            [
                "5:7: in the section document pool.xml that qti-assessment-section-ref POOL \
                 includes, at 1:1: qti-assessment-section POOL is adaptive and nested in another \
                 section; an adaptive section is one of the top-level sections of its test part \
                 (CAT 1.0 implementation guide, section 2.3)"
            ]
        );
    }
}
