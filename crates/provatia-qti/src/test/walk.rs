//! The walk over the sections of a test or a section document: each section
//! defined inline at any depth, an `xi:include` standing for the members
//! its fallback holds, as reading takes a fallback for the content it
//! stands in for. A section that a `qti-assessment-section-ref` names is in
//! a document of its own, and is met only where the caller gives that
//! document.

use std::collections::HashSet;

use super::{
    AssessmentItemRef, AssessmentSection, AssessmentSectionRef, AssessmentTest, SectionMember,
    TestPart, TestPartSection,
};
use crate::simple_types::Identifier;

/// A member of a section, once each inclusion is replaced by the members
/// its fallback holds.
#[derive(Clone, Copy)]
pub(crate) enum Member<'a> {
    /// A reference to an item.
    ItemRef(&'a AssessmentItemRef),
    /// A sub-section defined inline.
    Section(&'a AssessmentSection),
    /// A sub-section by reference to a section document.
    SectionRef(&'a AssessmentSectionRef),
}

impl AssessmentTest {
    /// Each section the test's parts define inline, and each section inside
    /// those, in the order of [`AssessmentSection::sections`].
    ///
    /// ```
    /// use provatia_qti::AssessmentTest;
    ///
    /// // The test of `doc/planets-test.xml`, whose section S holds I1, the
    /// // section S2 with I2, and I3.
    /// # let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/planets-test.xml"));
    /// let test = AssessmentTest::read(text)?;
    /// let sections: Vec<&str> =
    ///     test.sections().iter().map(|section| section.identifier.as_str()).collect();
    /// assert_eq!(sections, ["S", "S2"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn sections(&self) -> Vec<&AssessmentSection> {
        self.inline_sections()
            .flat_map(AssessmentSection::sections)
            .collect()
    }

    /// The sections and section references of the test's parts, in order.
    pub(crate) fn part_sections(&self) -> impl Iterator<Item = &TestPartSection> {
        self.test_parts.iter().flat_map(|part| &part.sections)
    }

    /// The sections the test's parts define inline, in order.
    pub(crate) fn inline_sections(&self) -> impl Iterator<Item = &AssessmentSection> {
        self.test_parts.iter().flat_map(TestPart::inline_sections)
    }
}

impl TestPart {
    /// The sections the part defines inline, in order.
    pub(crate) fn inline_sections(&self) -> impl Iterator<Item = &AssessmentSection> {
        self.sections.iter().filter_map(|section| match section {
            TestPartSection::Section(section) => Some(section.as_ref()),
            TestPartSection::SectionRef(_) => None,
        })
    }
}

impl AssessmentSection {
    /// The section and each section inside it, in document order, a
    /// section before those inside it, those in the fallbacks of inclusions
    /// included. A section that a `qti-assessment-section-ref` names is in
    /// a document of its own.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-assessment-section identifier="inner" title="Inner moons" visible="true">
    ///         <qti-assessment-item-ref identifier="I1" href="items/phobos.xml"/>
    ///       </qti-assessment-section>
    ///       <qti-assessment-section-ref identifier="R" href="rings.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let sections: Vec<&str> =
    ///     section.sections().iter().map(|section| section.identifier.as_str()).collect();
    /// assert_eq!(sections, ["moons", "inner"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn sections(&self) -> Vec<&AssessmentSection> {
        let mut sections = vec![self];
        for member in self.members_with_fallbacks() {
            if let Member::Section(section) = member {
                sections.extend(section.sections());
            }
        }
        sections
    }

    /// The item references of the section and of the sections inside it, in
    /// document order, those in the fallbacks of inclusions included. Those
    /// of a section document that a `qti-assessment-section-ref` names are
    /// in that document.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-assessment-item-ref identifier="I1" href="items/phobos.xml"/>
    ///       <qti-assessment-section identifier="outer" title="Outer moons" visible="true">
    ///         <qti-assessment-item-ref identifier="I2" href="items/deimos.xml"/>
    ///       </qti-assessment-section>
    ///       <qti-assessment-section-ref identifier="R" href="rings.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// let references: Vec<&str> = section
    ///     .item_refs()
    ///     .iter()
    ///     .map(|item_ref| item_ref.identifier.as_str())
    ///     .collect();
    /// assert_eq!(references, ["I1", "I2"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn item_refs(&self) -> Vec<&AssessmentItemRef> {
        let mut item_refs = Vec::new();
        for member in self.members_with_fallbacks() {
            match member {
                Member::ItemRef(item_ref) => item_refs.push(item_ref),
                Member::Section(section) => item_refs.extend(section.item_refs()),
                Member::SectionRef(_) => {}
            }
        }
        item_refs
    }

    /// The section references of the section and of the sections inside
    /// it, in document order, those in the fallbacks of inclusions included.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-assessment-section-ref identifier="R1" href="phobos.xml"/>
    ///       <qti-assessment-section identifier="outer" title="Outer moons" visible="true">
    ///         <qti-assessment-section-ref identifier="R2" href="deimos.xml"/>
    ///       </qti-assessment-section>
    ///     </qti-assessment-section>"#)?;
    /// let hrefs: Vec<&str> = section
    ///     .section_refs()
    ///     .iter()
    ///     .map(|section_ref| section_ref.href.as_str())
    ///     .collect();
    /// assert_eq!(hrefs, ["phobos.xml", "deimos.xml"]);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn section_refs(&self) -> Vec<&AssessmentSectionRef> {
        let mut section_refs = Vec::new();
        for member in self.members_with_fallbacks() {
            match member {
                Member::SectionRef(section_ref) => section_refs.push(section_ref),
                Member::Section(section) => section_refs.extend(section.section_refs()),
                Member::ItemRef(_) => {}
            }
        }
        section_refs
    }

    /// The section and the sections inside it that hold the item reference
    /// `reference`, outermost first, each with the key of the document that
    /// holds it, or `None` when none does. The section is in the document
    /// `document`, and `resolve` gives the section document a reference
    /// names, as [`AssessmentTest::rubric_blocks_at`] describes. `searched`
    /// holds the section documents searched before, which hold none.
    pub(crate) fn sections_holding<'a, D>(
        &'a self,
        document: Option<&'a D>,
        reference: &Identifier,
        resolve: &mut impl FnMut(
            Option<&'a D>,
            &'a AssessmentSectionRef,
        ) -> Option<(&'a D, &'a AssessmentSection)>,
        searched: &mut HashSet<*const AssessmentSection>,
    ) -> Option<Vec<(Option<&'a D>, &'a AssessmentSection)>> {
        for member in self.members_with_fallbacks() {
            let inner = match member {
                Member::ItemRef(item_ref) if &item_ref.identifier == reference => Vec::new(),
                Member::Section(section) => {
                    match section.sections_holding(document, reference, resolve, searched) {
                        Some(sections) => sections,
                        None => continue,
                    }
                }
                Member::SectionRef(section_ref) => {
                    match section_ref.sections_holding(document, reference, resolve, searched) {
                        Some(sections) => sections,
                        None => continue,
                    }
                }
                Member::ItemRef(_) => continue,
            };
            return Some(std::iter::once((document, self)).chain(inner).collect());
        }
        None
    }

    /// The section's members in document order, each inclusion replaced by
    /// the members its fallback holds, at any depth of inclusion.
    pub(crate) fn members_with_fallbacks(&self) -> Vec<Member<'_>> {
        let mut members = Vec::new();
        for member in &self.members {
            add_member(member, &mut members);
        }
        members
    }
}

impl AssessmentSectionRef {
    /// The sections that hold the item reference `reference` in the section
    /// document the section reference, in the document `document`, names, as
    /// [`AssessmentSection::sections_holding`] gives them, or `None` when
    /// none does or the document is in `searched`.
    pub(crate) fn sections_holding<'a, D>(
        &'a self,
        document: Option<&'a D>,
        reference: &Identifier,
        resolve: &mut impl FnMut(
            Option<&'a D>,
            &'a AssessmentSectionRef,
        ) -> Option<(&'a D, &'a AssessmentSection)>,
        searched: &mut HashSet<*const AssessmentSection>,
    ) -> Option<Vec<(Option<&'a D>, &'a AssessmentSection)>> {
        let (inner, section) = resolve(document, self)?;
        if !searched.insert(section) {
            return None;
        }
        section.sections_holding(Some(inner), reference, resolve, searched)
    }
}

/// Adds to `members` what `member` stands for.
fn add_member<'a>(member: &'a SectionMember, members: &mut Vec<Member<'a>>) {
    match member {
        SectionMember::ItemRef(item_ref) => members.push(Member::ItemRef(item_ref)),
        SectionMember::Section(section) => members.push(Member::Section(section)),
        SectionMember::SectionRef(section_ref) => members.push(Member::SectionRef(section_ref)),
        SectionMember::Include(include) => {
            for member in include.fallback_contents() {
                add_member(member, members);
            }
        }
    }
}
