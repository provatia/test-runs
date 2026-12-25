//! Sections: the members of a test part, defined inline, in a section
//! document, or by reference to one.

use super::{AssessmentItemRef, Controls, SectionAssembly};
use crate::content::TestRubricBlock;
use crate::diagnostics::{DocumentError, Location};
use crate::element::read::{self, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer};
use crate::element::{ChildField, ElementType, element};
use crate::extension::{Include, is_include};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
use crate::xml::{self, Element, QTI};

/// A `qti-assessment-section`: item references and sections grouped, defined
/// inline in a test or as the root of a section document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentSection {
    /// The section's identifier.
    pub identifier: Identifier,
    /// The title shown to the candidate when the section is visible.
    pub title: String,
    /// Whether a selection must include it; absent means false.
    pub required: Option<Lexical<bool>>,
    /// Whether ordering keeps it in place; absent means false.
    pub fixed: Option<Lexical<bool>>,
    /// Its classes, as written.
    pub class: Option<String>,
    /// Whether the candidate sees it as a section.
    pub visible: Lexical<bool>,
    /// Whether its items stay together when its parent is shuffled; absent
    /// means true.
    pub keep_together: Option<Lexical<bool>>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// How its items are delivered; the item session control it declares
    /// overrides its test part's.
    pub controls: Controls,
    /// How its members are chosen and arranged for each test session.
    pub assembly: SectionAssembly,
    /// The rubric blocks shown with it, each to the views it names.
    pub rubric_blocks: Vec<TestRubricBlock>,
    /// Its item references and sub-sections, in order.
    pub members: Vec<SectionMember>,
    /// Where the section was read from.
    pub location: Location,
}

element!(AssessmentSection at location = "qti-assessment-section" [
    identifier, required, fixed, title with document_title, class, visible, keep_together,
    ..extensions
] { controls, assembly, rubric_blocks, members });

impl AssessmentSection {
    /// Reads a section document, the document a `qti-assessment-section-ref`
    /// names, rejecting it with every violation found.
    ///
    /// ```
    /// use provatia_qti::AssessmentSection;
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <qti-assessment-item-ref identifier="I2" href="items/phobos.xml"/>
    ///     </qti-assessment-section>"#)?;
    /// assert_eq!(section.identifier.as_str(), "moons");
    ///
    /// let rejected = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="moons" title="Moons"/>"#).expect_err("visible is required");
    /// assert_eq!(
    ///     rejected.to_string(),
    ///     "2:5: qti-assessment-section lacks the required attribute visible"
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 binding.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        Self::read_tree(&xml::parse(text)?)
    }

    /// Reads a section document from its tree, which may have changed since
    /// it was parsed, as [`AssessmentSection::read`] reads its text. Each
    /// diagnostic is at the position the tree gives the node it concerns.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-assessment-section",
            ElementType::read,
            crate::validate::section,
        )
    }

    /// Writes the section as a section document. Written from a model that
    /// [`AssessmentSection::read`] returned, the document validates against
    /// the QTI 3.0.1 XSD and reads back to an equal model; a model built or
    /// changed in code is written as it is, unchecked.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }
}

/// A member of a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionMember {
    /// A reference to an item.
    ItemRef(Box<AssessmentItemRef>),
    /// A sub-section defined inline.
    Section(Box<AssessmentSection>),
    /// A sub-section by reference to a section document.
    SectionRef(AssessmentSectionRef),
    /// An `xi:include`, which the model does not resolve.
    Include(Box<Include<SectionMember>>),
}

impl SectionMember {
    /// Reads `element` as a member, if its name is that of one.
    fn read(reporter: &mut Reporter, element: &Element) -> Option<Read<Self>> {
        if is_include(&element.name) {
            let read =
                |reporter: &mut Reporter, child: &Element, _: &Element| Self::read(reporter, child);
            return Some(
                Include::read(reporter, element, &read)
                    .map(|include| SectionMember::Include(Box::new(include))),
            );
        }
        Some(match read::qti_local(&element.name)? {
            "qti-assessment-item-ref" => {
                ElementType::read(reporter, element).map(SectionMember::ItemRef)
            }
            "qti-assessment-section" => {
                ElementType::read(reporter, element).map(SectionMember::Section)
            }
            "qti-assessment-section-ref" => {
                ElementType::read(reporter, element).map(SectionMember::SectionRef)
            }
            _ => return None,
        })
    }
}

/// The members of a section, up to the first child that is none.
impl ChildField for Vec<SectionMember> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let members = std::iter::from_fn(|| {
            let member = SectionMember::read(reporter, children.peek()?)?;
            children.next_element();
            Some(member)
        });
        read::all(members.collect())
    }
}

impl WriteXml for SectionMember {
    fn write(&self, writer: &mut Writer) {
        match self {
            SectionMember::ItemRef(item_ref) => item_ref.write(writer),
            SectionMember::Section(section) => section.write(writer),
            SectionMember::SectionRef(section_ref) => section_ref.write(writer),
            SectionMember::Include(include) => include.write(writer),
        }
    }
}

/// A `qti-assessment-section-ref`: a section by reference to a section
/// document, which stands in the reference's place as if written there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentSectionRef {
    /// The reference's identifier, unique in the test, though several
    /// references may name one document.
    pub identifier: Identifier,
    /// Its classes, as written.
    pub class: Option<String>,
    /// The URI of the section document, relative to the test document. Like
    /// an item reference's, it is not checked for a scripting scheme.
    pub href: String,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Where the reference was read from.
    pub location: Location,
}

element!(AssessmentSectionRef at location = "qti-assessment-section-ref" [
    identifier, class, href, ..extensions
] {});
