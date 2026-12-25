//! Sections: the members of a test part, defined inline, in a section
//! document, or by reference to one.

use super::{AssessmentItemRef, Controls, SectionAssembly};
use crate::content::TestRubricBlock;
use crate::diagnostics::{DocumentError, Location};
use crate::extension::{Include, is_include};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{self, Element, Name, QTI};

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
            Self::read_element,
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

    pub(crate) fn read_element(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let required = attributes.optional(reporter, "required");
        let fixed = attributes.optional(reporter, "fixed");
        let title = attributes.title(reporter);
        let class = attributes.optional(reporter, "class");
        let visible = attributes.required(reporter, "visible");
        let keep_together = attributes.optional(reporter, "keep-together");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let controls = Controls::read(reporter, &mut children);
        let assembly = SectionAssembly::read(reporter, &mut children);
        let rubric_blocks = children.each(reporter, "qti-rubric-block", TestRubricBlock::read);
        let mut members = Vec::new();
        while let Some(child) = children.next_if(SectionMember::is_member) {
            members.push(SectionMember::read(reporter, child));
        }
        children.finish(reporter);
        Ok(Self {
            identifier: identifier?,
            title: title?,
            required: required?,
            fixed: fixed?,
            class: class?,
            visible: visible?,
            keep_together: keep_together?,
            extensions,
            controls: controls?,
            assembly: assembly?,
            rubric_blocks: rubric_blocks?,
            members: read::all(members)?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for AssessmentSection {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("required", self.required.as_ref())
            .with_optional("fixed", self.fixed.as_ref())
            .with("title", &self.title)
            .with_optional("class", self.class.as_ref())
            .with("visible", &self.visible)
            .with_optional("keep-together", self.keep_together.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-assessment-section", attributes, |writer| {
            self.controls.write(writer);
            self.assembly.write(writer);
            write::each(writer, &self.rubric_blocks);
            write::each(writer, &self.members);
        });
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
    /// Whether `name` is that of a member of a section.
    fn is_member(name: &Name) -> bool {
        is_include(name)
            || matches!(
                read::qti_local(name),
                Some(
                    "qti-assessment-item-ref"
                        | "qti-assessment-section"
                        | "qti-assessment-section-ref"
                )
            )
    }

    /// Reads `element`, whose name [`SectionMember::is_member`] accepts.
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        match read::qti_local(&element.name) {
            Some("qti-assessment-item-ref") => AssessmentItemRef::read(reporter, element)
                .map(|item_ref| SectionMember::ItemRef(Box::new(item_ref))),
            Some("qti-assessment-section") => AssessmentSection::read_element(reporter, element)
                .map(|section| SectionMember::Section(Box::new(section))),
            Some(_) => AssessmentSectionRef::read(reporter, element).map(SectionMember::SectionRef),
            None => {
                let read = |reporter: &mut Reporter, child: &Element, _: &Element| {
                    Self::is_member(&child.name).then(|| Self::read(reporter, child))
                };
                Include::read(reporter, element, &read)
                    .map(|include| SectionMember::Include(Box::new(include)))
            }
        }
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

impl AssessmentSectionRef {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let class = attributes.optional(reporter, "class");
        let href = attributes.required(reporter, "href");
        let extensions = attributes.finish_with_extensions(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            class: class?,
            href: href?,
            extensions,
            location: Location::of(element),
        })
    }
}

impl WriteXml for AssessmentSectionRef {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("class", self.class.as_ref())
            .with("href", &self.href)
            .with_extensions(&self.extensions);
        writer.empty("qti-assessment-section-ref", attributes);
    }
}
