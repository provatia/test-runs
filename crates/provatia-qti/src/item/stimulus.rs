//! Shared stimuli: content, such as a reading passage, that several items
//! refer to and present with themselves.

use crate::catalog::CatalogInfo;
use crate::content::{self, BlockStatic, CommonAttributes, ContentModel};
use crate::diagnostics::DocumentError;
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Language};
use crate::stylesheet::Stylesheet;
use crate::validate::unsafe_markup::Url;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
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
            Self::read_element,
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

    pub(crate) fn read_element(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let title = attributes.title(reporter);
        let label = attributes.optional(reporter, "label");
        let xml_lang = attributes.optional_xml(reporter, "lang");
        let tool_name = attributes.optional(reporter, "tool-name");
        let tool_version = attributes.optional(reporter, "tool-version");
        let extensions = attributes.finish_with_extensions(reporter);
        let mut children = Children::new(reporter, element);
        let stylesheets = children.each(reporter, "qti-stylesheet", Stylesheet::read);
        let stimulus_body = children.required(reporter, "qti-stimulus-body", StimulusBody::read);
        let catalog_info = children.read_optional(reporter, "qti-catalog-info", CatalogInfo::read);
        children.finish(reporter);
        Ok(Self {
            identifier: identifier?,
            title: title?,
            label: label?,
            xml_lang: xml_lang?,
            tool_name: tool_name?,
            tool_version: tool_version?,
            extensions,
            stylesheets: stylesheets?,
            stimulus_body: stimulus_body?,
            catalog_info: catalog_info?,
        })
    }
}

impl WriteXml for AssessmentStimulus {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("title", &self.title)
            .with_optional("label", self.label.as_ref())
            .with_optional("xml:lang", self.xml_lang.as_ref())
            .with_optional("tool-name", self.tool_name.as_ref())
            .with_optional("tool-version", self.tool_version.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-assessment-stimulus", attributes, |writer| {
            write::each(writer, &self.stylesheets);
            self.stimulus_body.write(writer);
            if let Some(catalog_info) = &self.catalog_info {
                catalog_info.write(writer);
            }
        });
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

impl StimulusBody {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let attributes = CommonAttributes::read(reporter, Attributes::new(element));
        let content =
            content::read_non_empty_elements(reporter, element, ContentModel::STIMULUS_BODY);
        Ok(Self {
            attributes: attributes?,
            content: content?,
        })
    }
}

impl WriteXml for StimulusBody {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-stimulus-body",
            self.attributes.written(WrittenAttributes::new()),
            |writer| write::each(writer, &self.content),
        );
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

impl AssessmentStimulusRef {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let href = attributes.required(reporter, "href").map(|Url(href)| href);
        let title = attributes.optional(reporter, "title");
        let extensions = attributes.finish_with_extensions(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            href: href?,
            title: title?,
            extensions,
        })
    }
}

impl WriteXml for AssessmentStimulusRef {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("href", &self.href)
            .with_optional("title", self.title.as_ref())
            .with_extensions(&self.extensions);
        writer.empty("qti-assessment-stimulus-ref", attributes);
    }
}
