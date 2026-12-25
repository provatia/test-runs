//! Markup of other namespaces that the model keeps without interpreting it:
//! elements that a QTI element or a PNP document admits without its schema
//! declaring them, kept as written, and inclusions of XInclude 1.0, kept
//! unresolved.

mod include;

pub(crate) use include::is_include;
pub use include::{Fallback, FallbackNode, Include, IncludeNode, IncludeParse};

use crate::element::Child;
use std::sync::Arc;

use crate::content::{walk_fields, walk_variants};
use crate::diagnostics::Location;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::unsafe_markup;
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::simple_types::ExtensionAttribute;
use crate::xml::{Element, Name, Node, QTI};

/// An element that a QTI element admits without declaring it, such as the
/// vendor-defined content of a `qti-selection` or a `qti-custom-interaction`,
/// or that a PNP document admits among its supports, or a tree of MathML or
/// SSML, which reading first checks against the schema of its vocabulary,
/// kept with its attributes and content as written. In QTI content, reading
/// rejects an element that runs script, opens or navigates a browsing
/// context, or changes where URLs resolve, in any namespace, and an
/// attribute that would run script or load a `data` URL (interpretation
/// INT-012 of the conformance suite); a PNP document, which is not
/// rendered, keeps every attribute and element.
///
/// ```
/// use provatia_qti::{AssessmentSection, ExtensionNode, SectionAssembly};
///
/// let section = AssessmentSection::read(r#"
///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         xmlns:v="urn:example:vendor" identifier="S" title="Planets" visible="true">
///       <qti-selection select="1">
///         <v:strategy name="balanced">by topic</v:strategy>
///       </qti-selection>
///       <qti-assessment-item-ref identifier="I1" href="items/mars.xml"/>
///     </qti-assessment-section>"#)?;
/// let SectionAssembly::Rules { selection: Some(selection), .. } = &section.assembly else {
///     panic!("the section selects")
/// };
/// let strategy = &selection.content[0];
/// assert_eq!(strategy.namespace.as_deref(), Some("urn:example:vendor"));
/// assert_eq!(strategy.name, "strategy");
/// assert_eq!(strategy.attributes[0].value, "balanced");
/// assert_eq!(strategy.content, [ExtensionNode::Text("by topic".to_owned())]);
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionElement {
    /// The element's namespace, or `None` for an element in no namespace.
    pub namespace: Option<Arc<str>>,
    /// The element's local name.
    pub name: String,
    /// Its attributes, in the order written.
    pub attributes: Vec<ExtensionAttribute>,
    /// Its content, in order, whitespace included.
    pub content: Vec<ExtensionNode>,
    /// Where the element was read from.
    pub location: Location,
}

impl ExtensionElement {
    /// Reads the children not yet matched of an element whose declaration
    /// admits, after them, any number of elements of other namespaces
    /// (`##other`) and nothing else: each such element is kept, and any
    /// other content is reported.
    pub(crate) fn read_remaining(reporter: &mut Reporter, children: Children<'_>) -> Vec<Self> {
        Self::read_admitted(reporter, children, |name| read::is_outside(name, QTI))
    }

    /// Reads the children of `parent`, whose declaration admits any number
    /// of elements of any namespace (`##any`), the QTI namespace included,
    /// and nothing else: each element is kept, and any text other than
    /// whitespace is reported.
    pub(crate) fn read_any_children(reporter: &mut Reporter, parent: &Element) -> Vec<Self> {
        let children = Children::new(reporter, parent);
        Self::read_admitted(reporter, children, |_| true)
    }

    /// Reads the children that `children` has left whose names `admits`
    /// accepts, and reports the rest of the content.
    fn read_admitted(
        reporter: &mut Reporter,
        mut children: Children<'_>,
        admits: impl Fn(&Name) -> bool,
    ) -> Vec<Self> {
        let mut extensions = Vec::new();
        while let Some(child) = children.next_if(&admits) {
            extensions.push(Self::read(reporter, child));
        }
        children.finish(reporter);
        extensions
    }

    /// Reads `element`, an element of QTI content kept as written, with
    /// everything inside it.
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Self {
        let attributes = Self::checked_attributes(reporter, element);
        Self::assembled(element, attributes, |child| Self::read(reporter, child))
    }

    /// The attributes of `element`, kept as written, after reporting the
    /// element and each attribute that content kept as written excludes.
    fn checked_attributes(reporter: &mut Reporter, element: &Element) -> Vec<ExtensionAttribute> {
        if let Some(diagnostic) = unsafe_markup::element_rejection(element) {
            reporter.add(diagnostic);
        }
        Attributes::new(element).finish_as_written(reporter)
    }

    /// Reads `element`, the root of a tree of MathML or SSML that reading
    /// has checked against its schema, as [`ExtensionElement::read`] reads
    /// content kept as written, except for the elements of the QTI namespace
    /// in it, which that check read against their declarations
    /// (interpretation INT-079). Of such an element, and of the QTI elements
    /// inside it, only a URL with the `data` scheme is reported here, which
    /// content kept as written excludes and the declared reading admits;
    /// another vocabulary inside it was read as a tree of its own.
    pub(crate) fn read_vocabulary(reporter: &mut Reporter, element: &Element) -> Self {
        if element.name.namespace.as_deref() == Some(QTI) {
            return Self::read_declared(reporter, element);
        }
        let attributes = Self::checked_attributes(reporter, element);
        Self::assembled(element, attributes, |child| {
            Self::read_vocabulary(reporter, child)
        })
    }

    /// Keeps `element`, an element of the QTI namespace that reading has
    /// read against its declaration, with what it holds, reporting each URL
    /// of a QTI element in it that has the `data` scheme.
    fn read_declared(reporter: &mut Reporter, element: &Element) -> Self {
        if element.name.namespace.as_deref() != Some(QTI) {
            return Self::from_tree(element);
        }
        for attribute in &element.attributes {
            if let Some(diagnostic) = unsafe_markup::data_url_rejection(element, attribute) {
                reporter.add(diagnostic);
            }
        }
        Self::assembled(element, Self::kept_attributes(element), |child| {
            Self::read_declared(reporter, child)
        })
    }

    /// The tree whose root is `element`, with every element, attribute, and
    /// run of text inside it, none of them checked, as a PNP document keeps
    /// an extension element: the profile requires a schema for its
    /// namespace, which the library does not check it against.
    ///
    /// ```
    /// use provatia_qti::{ExtensionElement, ExtensionNode, xml};
    ///
    /// let root = xml::parse(r#"<lom xmlns="http://ltsc.ieee.org/xsd/LOM" onclick="kept"><general/></lom>"#)?;
    /// let kept = ExtensionElement::from_tree(&root);
    /// assert_eq!(kept.namespace.as_deref(), Some("http://ltsc.ieee.org/xsd/LOM"));
    /// assert_eq!(kept.attributes[0].value, "kept");
    /// assert!(matches!(&kept.content[..], [ExtensionNode::Element(general)] if general.name == "general"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn from_tree(element: &Element) -> Self {
        Self::assembled(element, Self::kept_attributes(element), Self::from_tree)
    }

    /// The attributes of `element`, none of them checked.
    fn kept_attributes(element: &Element) -> Vec<ExtensionAttribute> {
        element
            .attributes
            .iter()
            .map(|attribute| ExtensionAttribute {
                namespace: attribute.name.namespace.clone(),
                name: attribute.name.local.clone(),
                value: attribute.value.clone(),
            })
            .collect()
    }

    /// `element` with `attributes`, each child element read with `child`.
    fn assembled(
        element: &Element,
        attributes: Vec<ExtensionAttribute>,
        mut child: impl FnMut(&Element) -> Self,
    ) -> Self {
        let content = element
            .content
            .iter()
            .map(|node| match node {
                Node::Element(element) => ExtensionNode::Element(child(element)),
                Node::Text { text, .. } => ExtensionNode::Text(text.clone()),
            })
            .collect();
        Self {
            namespace: element.name.namespace.clone(),
            name: element.name.local.clone(),
            attributes,
            content,
            location: Location::of(element),
        }
    }
}

/// The elements of other namespaces (`##other`) that some declarations admit
/// after the children they name.
impl Child for ExtensionElement {
    const NAMES: &'static str = "element of another namespace";

    fn read_next(reporter: &mut Reporter, children: &mut Children<'_>) -> Option<Read<Self>> {
        children
            .next_if(|name| read::is_outside(name, QTI))
            .map(|element| Ok(Self::read(reporter, element)))
    }
}

impl WriteXml for ExtensionElement {
    fn write(&self, writer: &mut Writer) {
        // Each element binds its namespace, or undeclares the default one,
        // so that it is in its namespace wherever it is written.
        let prefix = self
            .namespace
            .as_deref()
            .map(|it| (writer.prefix_for(it), it));
        let (name, binding) = match &prefix {
            Some((prefix, namespace)) => (
                format!("{prefix}:{}", self.name),
                (Some(prefix.as_str()), *namespace),
            ),
            None => (self.name.clone(), (None, "")),
        };
        let attributes = WrittenAttributes::new()
            .binding(binding.0, binding.1)
            .with_extensions(&self.attributes);
        writer.mixed(&name, attributes, &self.content);
    }
}

walk_fields!(part ExtensionElement { content });

/// A piece of the content of an [`ExtensionElement`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionNode {
    /// A child element.
    Element(ExtensionElement),
    /// A run of text, which may be whitespace only.
    Text(String),
}

walk_variants!(ExtensionNode { Element } else { Text });

impl WriteXml for ExtensionNode {
    fn write(&self, writer: &mut Writer) {
        match self {
            ExtensionNode::Element(element) => element.write(writer),
            ExtensionNode::Text(text) => writer.text(text),
        }
    }
}
