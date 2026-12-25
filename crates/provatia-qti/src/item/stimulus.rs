//! Shared stimuli: content, such as a reading passage, that several items
//! refer to and present with themselves.

use crate::catalog::CatalogInfo;
use crate::content::{self, BlockStatic, CommonAttributes, ContentModel};
use crate::diagnostics::DocumentError;
use crate::element::read::{self, Attributes, Read, Reporter};
use crate::element::unsafe_markup::Url;
use crate::element::write::{Writer, WrittenAttributes};
use crate::element::{AttributeGroup, ElementType, NamedElement, element};
use crate::simple_types::{ExtensionAttribute, Identifier, Language};
use crate::stylesheet::Stylesheet;
use crate::xml::{self, Element, QTI};

/// A `qti-assessment-stimulus`: content that items share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentStimulus {
    /// The stimulus's identifier.
    pub identifier: Identifier,
    /// Its title.
    pub title: String,
    /// A label for authoring tools.
    pub label: Option<String>,
    /// The language of its content, as `xml:lang`.
    pub xml_lang: Option<Language>,
    /// The tool that wrote it.
    pub tool_name: Option<String>,
    /// The version of that tool.
    pub tool_version: Option<String>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The stylesheets that apply to its content.
    pub stylesheets: Vec<Stylesheet>,
    /// The content presented.
    pub stimulus_body: StimulusBody,
    /// Alternative content for elements of the body.
    pub catalog_info: Option<CatalogInfo>,
}

element!(AssessmentStimulus = "qti-assessment-stimulus" [
    identifier, title with document_title, label, xml_lang = "xml:lang", tool_name, tool_version,
    ..extensions
] { stylesheets, stimulus_body, catalog_info });

impl AssessmentStimulus {
    /// Reads a stimulus document, rejecting it with every violation found.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a document that is not well-formed XML or
    /// violates the QTI 3.0.1 binding.
    pub fn read(text: &str) -> Result<Self, DocumentError> {
        Self::read_tree(&xml::parse(text)?)
    }

    /// Reads a stimulus from the tree of its document, which may have
    /// changed since it was parsed, as [`AssessmentStimulus::read`] reads
    /// its text. Each diagnostic is at the position the tree gives the node
    /// it concerns.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-assessment-stimulus",
            ElementType::read,
            // A stimulus declares no variable and refers to none.
            |_, _, _| {},
        )
    }

    /// Writes the stimulus as a document. Written from a model that
    /// [`AssessmentStimulus::read`] returned, the document validates against
    /// the QTI 3.0.1 XSD and reads back to an equal model; a model built or
    /// changed in code is written as it is, unchecked.
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }
}

/// A `qti-stimulus-body`: the content of a stimulus, blocks of HTML and
/// MathML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusBody {
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The blocks presented, in document order.
    pub content: Vec<BlockStatic>,
}

impl NamedElement for StimulusBody {
    const NAME: &'static str = "qti-stimulus-body";
}

impl ElementType for StimulusBody {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, &mut Attributes::new(element));
        let content =
            content::read_non_empty_elements(reporter, element, ContentModel::STIMULUS_BODY);
        Ok(Self {
            attributes: attributes?,
            content: content?,
        })
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = self.attributes.written(WrittenAttributes::new());
        writer.children(name, attributes, &[&self.content]);
    }
}

/// A `qti-assessment-stimulus-ref`: an item's reference to a shared
/// stimulus it presents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentStimulusRef {
    /// The identifier of the stimulus.
    pub identifier: Identifier,
    /// The URI of the stimulus document, relative to the item.
    pub href: String,
    /// The title of the stimulus.
    pub title: Option<String>,
    /// Further attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
}

element!(AssessmentStimulusRef = "qti-assessment-stimulus-ref" [
    identifier, href as Url, title, ..extensions
] {});
