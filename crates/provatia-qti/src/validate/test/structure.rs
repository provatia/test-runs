//! The walk of the sections of a test, through the section documents it
//! includes, in which the identifiers of its structure are unique.

use std::collections::HashMap;

use super::branch_rules::Rule;
use super::sections::{adaptive, selection, selects_with_replacement};
use crate::content::TestRubricBlock;
use crate::diagnostics::Location;
use crate::simple_types::Identifier;
use crate::test::{
    AssessmentItemRef, AssessmentSection, AssessmentSectionRef, Controls, SectionMember, TestPart,
    TestPartSection, Weight,
};
use crate::validate::{IncludedDocument, Report, Unique};
use crate::xml::MAX_DEPTH;

/// The section document a section reference includes, given the name of the
/// section document that holds the reference, or `None` for the test, and
/// the reference's `href` as written: the document, with a name that
/// identifies it among the documents the function gives.
pub(crate) type SectionDocuments<'m> =
    &'m dyn Fn(Option<&str>, &str) -> Option<(&'m str, &'m AssessmentSection)>;

/// The kind of a node of a test's structure.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NodeKind {
    TestPart,
    Section,
    SectionRef,
    ItemRef,
}

impl NodeKind {
    /// The element of a node of this kind.
    const fn element(self) -> &'static str {
        match self {
            NodeKind::TestPart => "qti-test-part",
            NodeKind::Section => "qti-assessment-section",
            NodeKind::SectionRef => "qti-assessment-section-ref",
            NodeKind::ItemRef => "qti-assessment-item-ref",
        }
    }
}

/// A node of a test's structure, by its place in a walk of the test in
/// document order, the section documents it includes taking the places of
/// their references.
pub(super) struct Node {
    pub(super) kind: NodeKind,
    location: Location,
    /// The inclusion of the section document that it is written in, if it
    /// is in one: of the section of a section document, the document's own.
    written_in: Option<usize>,
    /// The index of its test part.
    pub(super) part: usize,
    /// The number of the node in the walk.
    pub(super) start: usize,
    /// The number of the last node inside it, or `start` for a node with
    /// nothing inside.
    pub(super) end: usize,
    /// Whether it is an item reference that the test may present more than
    /// once, since its section, or one around that, selects with
    /// replacement.
    pub(super) repeated: bool,
    /// The inclusion of the section document that holds it, if one does: of
    /// the section of a section document, that of its reference.
    pub(super) inclusion: Option<usize>,
}

impl Node {
    /// A node of `kind`, read from `location`, of the number `start` in the
    /// walk, with no node inside it, in test part `part` and the section
    /// document `inclusion`.
    const fn new(
        kind: NodeKind,
        location: Location,
        start: usize,
        part: usize,
        inclusion: Option<usize>,
    ) -> Self {
        Self {
            kind,
            location,
            written_in: inclusion,
            part,
            start,
            end: start,
            repeated: false,
            inclusion,
        }
    }
}

/// What an identifier names in the structure of a test.
pub(super) enum Named<'s> {
    Nothing,
    Node(&'s Node),
    /// Several nodes, which is reported. Which of them is meant is not known,
    /// so that nothing is said of what names them.
    Several,
}

/// A section document the walk includes in the test.
pub(super) struct Inclusion<'m> {
    /// The name the section documents give it.
    pub(super) name: &'m str,
    /// The last of the inclusions inside it, itself when there is none, or
    /// `None` while the walk is inside it.
    pub(super) last: Option<usize>,
    /// The reference of the document checked through which the walk reached
    /// the section document, where its problems are reported.
    reference: &'m AssessmentSectionRef,
}

/// What a walk of a test or a section document records: the identifiers of
/// its structure, which must be unique in it with the section documents
/// it includes; its nodes, and those of the section documents; its branch
/// rules; and what its outcome processing and conditions may name. What
/// a section document holds is recorded with the document's inclusion.
pub(super) struct Structure<'m> {
    documents: SectionDocuments<'m>,
    /// The nodes, each at its number.
    pub(super) nodes: Vec<Node>,
    /// The number of the first node of each identifier, and whether another
    /// has it too.
    identifiers: HashMap<&'m str, (usize, bool)>,
    pub(super) rules: Vec<Rule<'m>>,
    /// The controls of the test's parts, sections, and item references.
    pub(super) controls: Vec<(Option<usize>, &'m Controls)>,
    pub(super) item_refs: Vec<(Option<usize>, &'m AssessmentItemRef)>,
    pub(super) rubric_blocks: Vec<(Option<usize>, &'m TestRubricBlock)>,
    /// The section documents included, in the order the walk met them.
    pub(super) inclusions: Vec<Inclusion<'m>>,
    /// The inclusion of each section document, by its name.
    included: HashMap<&'m str, usize>,
    /// The number of test parts met.
    parts: usize,
    /// The number of sections open where the walk is, and of those that
    /// select with replacement.
    open: usize,
    repeating: usize,
    /// Whether every section reference met includes a section document the
    /// walk could read, and no `xi:include` was met among the members of a
    /// section, so that every node of the test is known.
    pub(super) complete: bool,
}

impl<'m> Structure<'m> {
    pub(super) fn new(documents: SectionDocuments<'m>) -> Self {
        Self {
            documents,
            nodes: Vec::new(),
            identifiers: HashMap::new(),
            rules: Vec::new(),
            controls: Vec::new(),
            item_refs: Vec::new(),
            rubric_blocks: Vec::new(),
            inclusions: Vec::new(),
            included: HashMap::new(),
            parts: 0,
            open: 0,
            repeating: 0,
            complete: true,
        }
    }

    /// What `identifier` names.
    pub(super) fn named(&self, identifier: &str) -> Named<'_> {
        match self.identifiers.get(identifier) {
            None => Named::Nothing,
            Some((_, true)) => Named::Several,
            Some(&(node, false)) => Named::Node(&self.nodes[node]),
        }
    }

    /// The report of the nodes of the section document `inclusion`, or of
    /// the document checked for `None`.
    pub(super) fn report_in<'r>(
        &'r self,
        report: &'r mut Report<'_>,
        inclusion: Option<usize>,
    ) -> Report<'r> {
        let included = inclusion.and_then(|index| self.inclusions.get(index));
        report.of_included(included.map(|included| IncludedDocument {
            name: included.name,
            reference: included.reference,
        }))
    }

    /// The name of the section document `inclusion`, or `None` for the
    /// document checked.
    fn name_of(&self, inclusion: Option<usize>) -> Option<&'m str> {
        Some(self.inclusions.get(inclusion?)?.name)
    }

    /// Records `node`, which has `identifier`, and reports it when an
    /// earlier node has the identifier too. Returns its number.
    fn record(&mut self, report: &mut Report<'_>, identifier: &'m Identifier, node: Node) -> usize {
        let number = node.start;
        let (first, shared) = self
            .identifiers
            .entry(identifier.as_str())
            .or_insert((number, false));
        if *first == number {
            self.nodes.push(node);
            return number;
        }
        *shared = true;
        let earlier = &self.nodes[*first];
        let at = report.position(&earlier.location);
        let (of, scope) = match self.name_of(earlier.written_in) {
            Some(name) => (
                format!(" of the section document {name}"),
                "in the test and the section documents it includes",
            ),
            None if node.written_in.is_some() => (
                " of the test".to_owned(),
                "in the test and the section documents it includes",
            ),
            None => (String::new(), "in the document"),
        };
        self.report_in(report, node.written_in).at(
            &node.location,
            format!(
                "{} has the identifier {identifier}, which the {} at {at}{of} already has; \
                 it must be unique {scope}",
                node.kind.element(),
                earlier.kind.element()
            ),
        );
        self.nodes.push(node);
        number
    }

    /// Records the branch rules of the node `owner`, written in the section
    /// document `inclusion`, or in the document checked for `None`.
    fn rules(&mut self, owner: usize, controls: &'m Controls, inclusion: Option<usize>) {
        self.controls.push((inclusion, controls));
        self.rules
            .extend(controls.branch_rules.iter().map(|branch| Rule {
                owner,
                branch,
                inclusion,
            }));
    }

    /// Sets the end of `node` to the last node recorded.
    fn close(&mut self, node: usize) {
        self.nodes[node].end = self.nodes.len() - 1;
    }

    /// Records `test_part` and what it contains, in document order.
    pub(super) fn test_part(&mut self, report: &mut Report<'_>, test_part: &'m TestPart) {
        let part = self.parts;
        self.parts += 1;
        let (location, number) = (test_part.location, self.nodes.len());
        let node = Node::new(NodeKind::TestPart, location, number, part, None);
        let node = self.record(report, &test_part.identifier, node);
        self.rules(node, &test_part.controls, None);
        let rubric_blocks = test_part.rubric_blocks.iter();
        self.rubric_blocks
            .extend(rubric_blocks.map(|block| (None, block)));
        for section in &test_part.sections {
            match section {
                TestPartSection::Section(section) => {
                    self.section(report, section, part, None, None, true);
                }
                TestPartSection::SectionRef(section_ref) => {
                    self.section_ref(report, section_ref, part, None, true);
                }
            }
        }
        self.close(node);
    }

    /// Records `section`, in test part `part`, and what it contains, in
    /// document order. `inclusion` is the section document that holds the
    /// section element, or `None` for the document checked; `around` is that
    /// of the node the section is, which differs from it for the section a
    /// document holds, which stands for the reference that includes it.
    /// `top` is set for a section its test part holds, or the section of a
    /// section document checked alone, which a test part may hold.
    pub(super) fn section(
        &mut self,
        report: &mut Report<'_>,
        section: &'m AssessmentSection,
        part: usize,
        around: Option<usize>,
        inclusion: Option<usize>,
        top: bool,
    ) {
        let (location, number) = (section.location, self.nodes.len());
        let node = Node {
            inclusion: around,
            ..Node::new(NodeKind::Section, location, number, part, inclusion)
        };
        let node = self.record(report, &section.identifier, node);
        self.contents(report, section, node, inclusion, top);
        self.close(node);
    }

    /// Records what `section`, which is `node`, holds. The sections of
    /// one document nest no deeper than its elements, but those of section
    /// documents that include one another may: the walk recurses once for
    /// each, as what runs the test does, so it stops where they nest deeper
    /// than the elements of a document.
    fn contents(
        &mut self,
        report: &mut Report<'_>,
        section: &'m AssessmentSection,
        node: usize,
        inclusion: Option<usize>,
        top: bool,
    ) {
        if self.open == MAX_DEPTH {
            self.complete = false;
            self.report_in(report, inclusion).at(
                &section.location,
                format!(
                    "qti-assessment-section {} is nested deeper than {MAX_DEPTH} \
                     sections, counted through the section documents the test includes",
                    section.identifier
                ),
            );
            return;
        }
        self.open += 1;
        self.rules(node, &section.controls, inclusion);
        let rubric_blocks = section.rubric_blocks.iter();
        self.rubric_blocks
            .extend(rubric_blocks.map(|block| (inclusion, block)));
        let mut own = self.report_in(report, inclusion);
        selection(&mut own, section, |section_ref| {
            let (_, document) = (self.documents)(self.name_of(inclusion), &section_ref.href)?;
            Some(document)
        });
        adaptive(&mut own, section, top);
        let repeating = usize::from(selects_with_replacement(section));
        self.repeating += repeating;
        let part = self.nodes[node].part;
        for member in &section.members {
            self.member(report, member, part, inclusion);
        }
        self.repeating -= repeating;
        self.open -= 1;
    }

    /// Records `member`, a member of a section of the section document
    /// `inclusion`, or of the document checked for `None`.
    fn member(
        &mut self,
        report: &mut Report<'_>,
        member: &'m SectionMember,
        part: usize,
        inclusion: Option<usize>,
    ) {
        match member {
            SectionMember::ItemRef(item_ref) => {
                let (location, number) = (item_ref.location, self.nodes.len());
                let node = Node {
                    repeated: self.repeating > 0,
                    ..Node::new(NodeKind::ItemRef, location, number, part, inclusion)
                };
                let node = self.record(report, &item_ref.identifier, node);
                self.rules(node, &item_ref.controls, inclusion);
                let mut own = self.report_in(report, inclusion);
                let mut weights = Unique::new("among the weights of its item reference");
                for Weight {
                    identifier,
                    location,
                    ..
                } in &item_ref.weights
                {
                    weights.record(&mut own, identifier, "qti-weight", *location);
                }
                self.item_refs.push((inclusion, item_ref));
            }
            SectionMember::Section(sub_section) => {
                self.section(report, sub_section, part, inclusion, inclusion, false);
            }
            SectionMember::SectionRef(section_ref) => {
                self.section_ref(report, section_ref, part, inclusion, false);
            }
            // The fallback stands for the inclusion when its file cannot be
            // found, and the file may hold other nodes.
            SectionMember::Include(include) => {
                self.complete = false;
                for member in include.fallback_contents() {
                    self.member(report, member, part, inclusion);
                }
            }
        }
    }

    /// Records a reference to a section document, of the section document
    /// `inclusion`, or of the document checked for `None`, and the nodes of
    /// the document when the walk can read it, in the place of the
    /// reference. A branch rule may target the reference, or the section
    /// the document holds, but nothing inside it (`AssessmentSectionRefDType`).
    /// A document that includes itself, through any number of references,
    /// is reported, and so is a document included twice, whose identifiers
    /// would repeat in the test. `top` is set for a reference its test part
    /// holds.
    fn section_ref(
        &mut self,
        report: &mut Report<'_>,
        section_ref: &'m AssessmentSectionRef,
        part: usize,
        inclusion: Option<usize>,
        top: bool,
    ) {
        let (identifier, location) = (&section_ref.identifier, section_ref.location);
        let number = self.nodes.len();
        let node = Node::new(NodeKind::SectionRef, location, number, part, inclusion);
        let node = self.record(report, identifier, node);
        let Some((name, document)) = (self.documents)(self.name_of(inclusion), &section_ref.href)
        else {
            self.complete = false;
            return;
        };
        if let Some(earlier) = self
            .included
            .get(name)
            .and_then(|index| self.inclusions.get(*index))
        {
            let message = if earlier.last.is_none() {
                format!(
                    "qti-assessment-section-ref {identifier} includes the section document \
                     {name}, which includes itself through the references that lead to it"
                )
            } else {
                format!(
                    "qti-assessment-section-ref {identifier} includes the section document \
                     {name}, which qti-assessment-section-ref {} already includes; the \
                     identifiers of its nodes would repeat in the test",
                    earlier.reference.identifier
                )
            };
            self.report_in(report, inclusion).at(&location, message);
            return;
        }
        let reference = inclusion
            .and_then(|index| self.inclusions.get(index))
            .map_or(section_ref, |including| including.reference);
        let index = self.inclusions.len();
        self.inclusions.push(Inclusion {
            name,
            last: None,
            reference,
        });
        self.included.insert(name, index);
        if document.identifier == section_ref.identifier {
            // The section the document holds is the node of the reference.
            self.contents(report, document, node, Some(index), top);
        } else {
            self.section(report, document, part, inclusion, Some(index), top);
        }
        self.close(node);
        let last = self.inclusions.len() - 1;
        if let Some(including) = self.inclusions.get_mut(index) {
            including.last = Some(last);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::diagnostics;
    use crate::validate::test::branch_rules::tests::branch_rule;
    use crate::validate::test::tests::{section_document, with_sections};
    use crate::validate::tests::test_document;
    use crate::xml::MAX_DEPTH;
    use crate::{AssessmentSection, AssessmentTest};

    #[test]
    fn identifiers_of_the_test_structure_are_unique() {
        let text = test_document(
            "",
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"P\" href=\"a.xml\"/>\n    </qti-assessment-section>",
            "",
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "5:7: qti-assessment-item-ref has the identifier P, which the qti-test-part at 3:3 already has; it must be unique in the document"
            ]
        );
    }

    #[test]
    fn a_section_reference_shares_the_identifiers_of_the_test_structure() {
        let text = test_document(
            "",
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-section-ref identifier=\"I\" href=\"s1.xml\"/>\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>\n    <qti-assessment-section-ref identifier=\"S\" href=\"s2.xml\"/>",
            "",
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "6:7: qti-assessment-item-ref has the identifier I, which the qti-assessment-section-ref at 5:7 already has; it must be unique in the document",
                "8:5: qti-assessment-section-ref has the identifier S, which the qti-assessment-section at 4:5 already has; it must be unique in the document",
            ]
        );
    }

    #[test]
    fn identifiers_of_a_section_document_are_unique() {
        let text = "<qti-assessment-section xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"S\" title=\"s\" visible=\"true\">\n  <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n  <qti-assessment-section identifier=\"I\" title=\"t\" visible=\"false\"/>\n</qti-assessment-section>";
        assert_eq!(
            diagnostics(AssessmentSection::read, text),
            [
                "3:3: qti-assessment-section has the identifier I, which the qti-assessment-item-ref at 2:3 already has; it must be unique in the document"
            ]
        );
    }

    /// qti/content-model#Two weights of one identifier
    #[test]
    fn the_weights_of_an_item_reference_have_an_identifier_each() {
        let test = |second: &str| {
            let sections = format!(
                "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I1\" href=\"a.xml\"><qti-weight identifier=\"W\" value=\"2\"/><qti-weight identifier=\"{second}\" value=\"3\"/></qti-assessment-item-ref>\n      <qti-assessment-item-ref identifier=\"I2\" href=\"b.xml\"><qti-weight identifier=\"W\" value=\"4\"/></qti-assessment-item-ref>\n    </qti-assessment-section>"
            );
            test_document("", &sections, "")
        };
        AssessmentTest::read(&test("V")).expect("each item reference has a W of its own");
        assert_eq!(
            diagnostics(AssessmentTest::read, &test("W")),
            [
                "5:99: qti-weight has the identifier W, which the qti-weight at 5:61 already has; it must be unique among the weights of its item reference"
            ]
        );
    }

    /// qti/content-model#Section document that includes itself
    #[test]
    fn a_section_document_that_includes_itself_is_reported_at_the_reference() {
        let documents = [(
            "planets.xml".to_owned(),
            section_document(
                "planets",
                "<qti-assessment-section-ref identifier=\"again\" href=\"planets.xml\"/>",
            ),
        )];
        let text = test_document(
            "",
            "    <qti-assessment-section-ref identifier=\"R\" href=\"planets.xml\"/>",
            "",
        );
        assert_eq!(
            with_sections(&text, &documents),
            [
                "4:5: in the section document planets.xml that qti-assessment-section-ref R \
                 includes, at 1:123: qti-assessment-section-ref again includes the section \
                 document planets.xml, which includes itself through the references that lead to \
                 it"
            ]
        );
    }

    #[test]
    fn each_section_document_is_walked_once() {
        // Each document refers twice to the next: walked once per
        // reference, the chain would take 2 to the power of its length.
        let length = 40;
        let documents: Vec<(String, AssessmentSection)> = (0..length)
            .map(|level| {
                let next = level + 1;
                let members = if next < length {
                    format!(
                        "<qti-assessment-section-ref identifier=\"a{level}\" href=\"d{next}.xml\"/><qti-assessment-section-ref identifier=\"b{level}\" href=\"d{next}.xml\"/>"
                    )
                } else {
                    "<qti-assessment-item-ref identifier=\"last\" href=\"last.xml\"/>".to_owned()
                };
                (format!("d{level}.xml"), section_document(&format!("s{level}"), &members))
            })
            .collect();
        let text = test_document(
            "",
            "    <qti-assessment-section-ref identifier=\"R\" href=\"d0.xml\"/>",
            "",
        );
        let diagnostics = with_sections(&text, &documents);
        assert_eq!(diagnostics.len(), length - 1);
        // The deepest is found first, and diagnostics at one place keep the
        // order they were found in.
        assert_eq!(
            diagnostics[length - 2],
            "4:5: in the section document d0.xml that qti-assessment-section-ref R includes, at \
             1:177: qti-assessment-section-ref b0 includes the section document d1.xml, which \
             qti-assessment-section-ref R already includes; the identifiers of its nodes would \
             repeat in the test"
        );
    }

    /// qti/content-model#Sections nested too deep through section documents
    #[test]
    fn sections_nest_through_section_documents_no_deeper_than_elements_in_one() {
        // The test includes a chain of `length` documents, each holding one
        // section that includes the next.
        let rejected = |length: usize| {
            let documents: Vec<(String, AssessmentSection)> = (1..=length)
                .map(|level| {
                    let members = if level < length {
                        let next = level + 1;
                        format!("<qti-assessment-section-ref identifier=\"r{next}\" href=\"d{next}.xml\"/>")
                    } else {
                        "<qti-assessment-item-ref identifier=\"last\" href=\"last.xml\"/>".to_owned()
                    };
                    let section = section_document(&format!("s{level}"), &members);
                    (format!("d{level}.xml"), section)
                })
                .collect();
            // The rule targets no node, so that a test read whole is rejected
            // too, and for that alone.
            let sections = format!(
                "    <qti-assessment-section-ref identifier=\"r1\" href=\"d1.xml\"/>\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">{}</qti-assessment-section>",
                branch_rule("NOWHERE"),
            );
            with_sections(&test_document("", &sections, ""), &documents)
        };
        assert_eq!(
            rejected(100),
            [
                "5:69: qti-branch-rule targets NOWHERE, which names no test part, section, or item reference of the test"
            ]
        );
        assert_eq!(
            rejected(101),
            [
                "4:5: in the section document d101.xml that qti-assessment-section-ref r1 \
                 includes, at 1:1: qti-assessment-section s101 is nested deeper than 100 \
                 sections, counted through the section documents the test includes"
            ]
        );
    }

    #[test]
    fn sections_beside_one_another_do_not_count_as_nested() {
        let sections: Vec<String> = (0..=MAX_DEPTH)
            .map(|section| {
                format!(
                    "<qti-assessment-section identifier=\"S{section}\" title=\"s\" visible=\"true\"/>"
                )
            })
            .collect();
        AssessmentTest::read(&test_document("", &sections.concat(), "")).expect("the test reads");
    }

    #[test]
    fn an_identifier_of_an_included_section_document_is_unique_in_the_test() {
        let documents = [
            (
                "moons.xml".to_owned(),
                section_document(
                    "moons",
                    "<qti-assessment-item-ref identifier=\"I\" href=\"phobos.xml\"/>",
                ),
            ),
            (
                "same.xml".to_owned(),
                section_document(
                    "S2",
                    "<qti-assessment-item-ref identifier=\"J\" href=\"deimos.xml\"/>",
                ),
            ),
        ];
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"mars.xml\"/>\n    </qti-assessment-section>\n    <qti-assessment-section-ref identifier=\"R\" href=\"moons.xml\"/>\n    <qti-assessment-section-ref identifier=\"S2\" href=\"same.xml\"/>";
        assert_eq!(
            with_sections(&test_document("", sections, ""), &documents),
            [
                "7:5: in the section document moons.xml that qti-assessment-section-ref R \
                 includes, at 1:121: qti-assessment-item-ref has the identifier I, which the \
                 qti-assessment-item-ref at 5:7 of the test already has; it must be unique in the \
                 test and the section documents it includes"
            ]
        );
    }
}
