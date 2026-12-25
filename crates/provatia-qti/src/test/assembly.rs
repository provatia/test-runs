//! How a section's members are chosen and arranged for each test session:
//! by selection and ordering rules, or by a CAT engine.

use crate::extension::ExtensionElement;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{Element, QTI};

/// How the members of a section are chosen and arranged for each test
/// session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionAssembly {
    /// By the rules of `qti-selection` and `qti-ordering`. Without a
    /// selection every member is selected, and without an ordering the
    /// members keep the order they are written in, so a section that
    /// declares neither has both absent.
    Rules {
        /// The rule that selects members.
        selection: Option<Selection>,
        /// The rule that arranges the members selected.
        ordering: Option<Ordering>,
    },
    /// `qti-adaptive-selection`: a CAT engine chooses the items.
    Adaptive(AdaptiveSelection),
}

impl SectionAssembly {
    /// Reads the assembly of a section from the children that may declare
    /// it, which come next in `children`.
    pub(crate) fn read(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        if let Some(adaptive) = children.optional("qti-adaptive-selection") {
            return AdaptiveSelection::read(reporter, adaptive).map(SectionAssembly::Adaptive);
        }
        let selection = children.read_optional(reporter, "qti-selection", Selection::read);
        let ordering = children.read_optional(reporter, "qti-ordering", Ordering::read);
        Ok(SectionAssembly::Rules {
            selection: selection?,
            ordering: ordering?,
        })
    }
}

impl WriteXml for SectionAssembly {
    fn write(&self, writer: &mut Writer) {
        match self {
            SectionAssembly::Rules {
                selection,
                ordering,
            } => {
                if let Some(selection) = selection {
                    selection.write(writer);
                }
                if let Some(ordering) = ordering {
                    ordering.write(writer);
                }
            }
            SectionAssembly::Adaptive(adaptive) => adaptive.write(writer),
        }
    }
}

/// A `qti-selection`: how many of a section's members each test session
/// selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The number of members to select, a sub-section counting as one: from
    /// 0, at least the number of required members, and more than the number
    /// of members only with replacement, which validation checks.
    pub select: Lexical<i32>,
    /// Whether a member may be selected more than once; absent means false.
    pub with_replacement: Option<Lexical<bool>>,
    /// Further attributes, each of another namespace, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Vendor-defined content, each element of another namespace.
    pub content: Vec<ExtensionElement>,
}

impl Selection {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let select = attributes.required(reporter, "select");
        let with_replacement = attributes.optional(reporter, "with-replacement");
        let extensions = attributes.finish_with_namespaced_extensions(reporter, QTI);
        let content = ExtensionElement::read_children(reporter, element);
        Ok(Self {
            select: select?,
            with_replacement: with_replacement?,
            extensions,
            content,
        })
    }
}

impl WriteXml for Selection {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("select", &self.select)
            .with_optional("with-replacement", self.with_replacement.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-selection", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}

/// A `qti-ordering`: how the members a section selects are arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordering {
    /// Whether the members are arranged in a random order; absent means
    /// false, the order they are written in. A visible sub-section, or an
    /// invisible one that keeps its members together, moves as one block.
    pub shuffle: Option<Lexical<bool>>,
    /// Further attributes, each of another namespace, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Vendor-defined content, each element of another namespace.
    pub content: Vec<ExtensionElement>,
}

impl Ordering {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let shuffle = attributes.optional(reporter, "shuffle");
        let extensions = attributes.finish_with_namespaced_extensions(reporter, QTI);
        let content = ExtensionElement::read_children(reporter, element);
        Ok(Self {
            shuffle: shuffle?,
            extensions,
            content,
        })
    }
}

impl WriteXml for Ordering {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("shuffle", self.shuffle.as_ref())
            .with_extensions(&self.extensions);
        writer.elements("qti-ordering", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}

/// A `qti-adaptive-selection`: the CAT engine that chooses a section's
/// items through the API of CAT 1.0, and the documents given to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveSelection {
    /// `qti-adaptive-engine-ref`: "The URL prefix of the CAT engine service
    /// endpoints" (CAT 1.0 implementation guide, section 2.2, read as
    /// interpretation INT-066 states), where the QTI 3.0.1 information
    /// model, section 5.3.1, names a file of "data about the target adaptive
    /// engine".
    pub adaptive_engine_ref: AdaptiveRef,
    /// `qti-adaptive-settings-ref`: the engine's settings, in a format of
    /// the engine's own.
    pub adaptive_settings_ref: Option<AdaptiveRef>,
    /// `qti-usagedata-ref`: the usage data of the items, in the format of
    /// QTI Usage Data.
    pub usagedata_ref: Option<AdaptiveRef>,
    /// `qti-metadata-ref`: the metadata of the items, in the format of QTI
    /// Metadata.
    pub metadata_ref: Option<AdaptiveRef>,
}

impl AdaptiveSelection {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let adaptive_engine_ref =
            children.required(reporter, "qti-adaptive-engine-ref", AdaptiveRef::read);
        let mut reference = |name| {
            children
                .optional(name)
                .map(|child| AdaptiveRef::read(reporter, child))
                .transpose()
        };
        let adaptive_settings_ref = reference("qti-adaptive-settings-ref");
        let usagedata_ref = reference("qti-usagedata-ref");
        let metadata_ref = reference("qti-metadata-ref");
        children.finish(reporter);
        Ok(Self {
            adaptive_engine_ref: adaptive_engine_ref?,
            adaptive_settings_ref: adaptive_settings_ref?,
            usagedata_ref: usagedata_ref?,
            metadata_ref: metadata_ref?,
        })
    }
}

impl WriteXml for AdaptiveSelection {
    fn write(&self, writer: &mut Writer) {
        writer.elements(
            "qti-adaptive-selection",
            WrittenAttributes::new(),
            |writer| {
                self.adaptive_engine_ref
                    .write(writer, "qti-adaptive-engine-ref");
                for (reference, name) in [
                    (&self.adaptive_settings_ref, "qti-adaptive-settings-ref"),
                    (&self.usagedata_ref, "qti-usagedata-ref"),
                    (&self.metadata_ref, "qti-metadata-ref"),
                ] {
                    if let Some(reference) = reference {
                        reference.write(writer, name);
                    }
                }
            },
        );
    }
}

/// A reference of an [`AdaptiveSelection`]: the content of
/// `qti-adaptive-engine-ref` and of the references to the documents given
/// to the CAT engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveRef {
    /// The identifier by which the engine knows what is referred to.
    pub identifier: Identifier,
    /// The URI. It is not checked for a scripting scheme: it is never given
    /// to a browser.
    pub href: String,
}

impl AdaptiveRef {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let href = attributes.required(reporter, "href");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            href: href?,
        })
    }

    /// Writes the reference as the element `name`.
    fn write(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with("href", &self.href);
        writer.empty(name, attributes);
    }
}
