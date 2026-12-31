//! The XML layer under the model: a tree of elements and text with resolved
//! namespaces and source positions, for a document of any schema, and the
//! writer the model writes documents with. Comments, processing
//! instructions, and the document type are dropped.

mod characters;
pub(crate) mod children;
mod position;
mod reader;

pub use crate::element::write::{Writer, WrittenAttributes};
pub(crate) use characters::{
    CHARACTERS, NAME_CONTINUATION, NAME_START, has_more_characters_than, is_name_continuation,
    is_ncname, is_whitespace,
};
pub use characters::{is_char, replace_inadmissible};
pub use children::Children;

use std::sync::Arc;

use crate::capped_list::CappedList;
use crate::diagnostics::{Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, Position, excerpt};

/// The namespace of QTI 3 assessment content.
pub(crate) const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";
/// The XML namespace, bound to the `xml` prefix.
pub const XML: &str = "http://www.w3.org/XML/1998/namespace";
/// The XML Schema instance namespace, bound to the `xsi` prefix by convention.
pub const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
/// The XML Linking Language namespace, of `xlink:href`.
pub(crate) const XLINK: &str = "http://www.w3.org/1999/xlink";
/// The namespace of XInclude 1.0.
const XINCLUDE: &str = "http://www.w3.org/2001/XInclude";

/// The maximum nesting of elements [`parse`] reads, the root counted as
/// one. The model's readers, validators, and writers recurse once per level,
/// so the limit keeps a document from exhausting the stack.
pub const MAX_DEPTH: usize = 100;

/// The maximum number of attributes on one start tag of a document
/// [`parse`] reads, namespace declarations included. The XML reader
/// compares each attribute's name with every earlier one's, so the limit
/// bounds that work by the length of the tag. It leaves room for namespace
/// declarations and `data-*` attributes beside the 67 attributes the QTI
/// 3.0.1 XSD declares on `qti-extended-text-interaction`, which no other
/// element exceeds.
pub const MAX_ATTRIBUTES: usize = 128;

/// The maximum number of namespace declarations in scope at one place of a
/// document [`parse`] reads, each declaration on an open element counted,
/// a prefix declared again included. quick-xml searches the declarations in
/// scope to resolve each prefixed name, so the limit bounds that search.
pub const MAX_NAMESPACE_BINDINGS: usize = 128;

/// The maximum number of characters of the name of an element, an
/// attribute, or a namespace in a document [`parse`] reads, a prefix and its
/// colon included. A diagnostic may name the parent of its element, and a
/// document written declares the namespace of each element of another
/// vocabulary that stands beside it, so the limit bounds both by the number
/// of elements.
pub const MAX_NAME_CHARACTERS: usize = 256;

/// The maximum number of elements and attributes of a document [`parse`]
/// reads, namespace declarations included. Each takes up to 300 bytes of the
/// tree however few it takes of the document, so the limit bounds the memory
/// of a tree by about 30 MB beside the text of its document.
pub const MAX_NODES: usize = 100_000;

/// A name in a namespace, or in none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    /// The namespace, or `None` for a name in no namespace. The names of a
    /// document share one copy of each.
    pub namespace: Option<Arc<str>>,
    /// The local part.
    pub local: String,
}

impl Name {
    /// Whether this is the name `local` in `namespace`.
    #[must_use]
    pub fn is(&self, namespace: Option<&str>, local: &str) -> bool {
        self.namespace.as_deref() == namespace && self.local == local
    }
}

/// An attribute as written, with its value normalised as XML requires.
#[derive(Debug, Clone)]
pub struct Attribute {
    /// Its namespace and local name.
    pub name: Name,
    /// Its name with the prefix it was written with, by which diagnostics
    /// name it as the author did.
    pub qualified: String,
    /// Its normalised value.
    pub value: String,
    /// The position of its name.
    pub position: Position,
}

/// A namespace declaration of a start tag: `xmlns="..."` or
/// `xmlns:prefix="..."`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceDeclaration {
    /// The prefix it binds, or `None` for the default namespace.
    pub prefix: Option<String>,
    /// The namespace name, empty where it undeclares the default namespace.
    pub namespace: String,
}

/// An element with its namespace declarations, its other attributes, and its
/// content.
#[derive(Debug, Clone)]
pub struct Element {
    /// Its namespace and local name.
    pub name: Name,
    /// Its name with the prefix it was written with.
    pub qualified: String,
    /// The namespace declarations of its start tag, in the order written.
    /// The names of elements and attributes are resolved already; a
    /// declaration resolves a prefixed name written in a value, such as an
    /// XML Schema's `ref="m3:math"`.
    pub namespaces: Vec<NamespaceDeclaration>,
    /// Its other attributes, in the order written.
    pub attributes: Vec<Attribute>,
    /// Its content, in order.
    pub content: Vec<Node>,
    /// The position of its start tag.
    pub position: Position,
}

impl Element {
    /// The attribute `local` in `namespace`, if the element carries it.
    ///
    /// ```
    /// let root = provatia_qti::xml::parse(r#"<resource identifier="r1"/>"#)?;
    /// let identifier = root.attribute(None, "identifier");
    /// assert_eq!(identifier.map(|attribute| attribute.value.as_str()), Some("r1"));
    /// assert!(root.attribute(None, "href").is_none());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn attribute(&self, namespace: Option<&str>, local: &str) -> Option<&Attribute> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name.is(namespace, local))
    }

    /// The unqualified attribute `local`, which the element's declaration
    /// requires, in a document of any namespace.
    ///
    /// ```
    /// let root = provatia_qti::xml::parse(r#"<resource identifier="r1"/>"#)?;
    /// let identifier = root.required_attribute("identifier");
    /// assert_eq!(identifier.map(|attribute| attribute.value.as_str()), Ok("r1"));
    /// assert_eq!(
    ///     root.required_attribute("type").expect_err("resource lacks type").to_string(),
    ///     "1:1: resource lacks the required attribute type"
    /// );
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostic of the attribute's absence, located at the
    /// element.
    pub fn required_attribute(&self, local: &str) -> Result<&Attribute, Diagnostic> {
        self.attribute(None, local)
            .ok_or_else(|| missing_attribute(self, local))
    }

    /// The diagnostic of the child `local`, which the element lacks and its
    /// declaration requires.
    #[must_use]
    pub fn missing_child(&self, local: &str) -> Diagnostic {
        Diagnostic::new(
            self.position,
            format!("{} lacks the required element {local}", self.qualified),
        )
    }

    /// The diagnostic of the element where `parent` does not admit it.
    #[must_use]
    pub fn not_allowed_in(&self, parent: &Self) -> Diagnostic {
        self.inclusion_rejection().unwrap_or_else(|| {
            Diagnostic::new(
                self.position,
                format!(
                    "{} is not allowed here in {}",
                    self.qualified, parent.qualified
                ),
            )
        })
    }

    /// The diagnostic of the element where it includes a file by XInclude.
    pub(crate) fn inclusion_rejection(&self) -> Option<Diagnostic> {
        self.name.is(Some(XINCLUDE), "include").then(|| {
            Diagnostic::new(
                self.position,
                format!(
                    "{} includes a file, and a document holds all of its content itself: write \
                     what the file holds in the place of {}",
                    self.qualified, self.qualified
                ),
            )
        })
    }

    /// The diagnostic of `attribute`, which the element carries and its
    /// declaration lacks.
    #[must_use]
    pub fn undeclared(&self, attribute: &Attribute) -> Diagnostic {
        Diagnostic::new(
            attribute.position,
            format!(
                "{} does not allow the attribute {}",
                self.qualified, attribute.qualified
            ),
        )
    }

    /// The diagnostic of each text in the element that is more than
    /// whitespace, where its declaration admits elements only.
    pub fn stray_text(&self) -> impl Iterator<Item = Diagnostic> {
        self.content.iter().filter_map(|node| match node {
            Node::Text { text, position } if !text.chars().all(is_whitespace) => {
                let message = format!("{} does not allow text content", self.qualified);
                Some(Diagnostic::new(*position, message))
            }
            _ => None,
        })
    }

    /// The text in the element.
    #[must_use]
    pub fn text(&self) -> String {
        let texts = self.content.iter().filter_map(|node| match node {
            Node::Text { text, .. } => Some(text.as_str()),
            Node::Element(_) => None,
        });
        texts.collect()
    }

    /// The diagnostic of each child of the element, where its declaration
    /// admits text only.
    pub fn stray_elements(&self) -> impl Iterator<Item = Diagnostic> {
        self.elements().map(|child| {
            let message = format!(
                "{} allows text only, not {}",
                self.qualified, child.qualified
            );
            Diagnostic::new(child.position, message)
        })
    }

    /// The diagnostic of a document whose root is this element, and not
    /// `local` in `namespace`: that it is QTI 2, or the root it needs, beside
    /// its own namespace where that is another.
    #[must_use]
    pub fn unexpected_root(&self, local: &str, namespace: &str) -> Diagnostic {
        let own = self.name.namespace.as_deref().unwrap_or_default();
        // Its accessible profile, APIP, has the same names below another path.
        let earlier = ["2.0", "2.1", "2.2"]
            .into_iter()
            .find(|version| own.ends_with(&format!("/imsqti_v{}", version.replace('.', "p"))));
        let written_in = match own {
            "" => " in no namespace".to_owned(),
            _ if own == namespace => String::new(),
            _ => format!(" in the namespace {}", excerpt(own)),
        };
        let message = match earlier {
            Some(version) => format!(
                "this is a QTI {version} document, and Provatia reads QTI 3: convert it to QTI 3 first"
            ),
            None => format!(
                "the root element is {}{written_in}; expected {local} in the namespace {namespace}",
                self.qualified
            ),
        };
        Diagnostic::new(self.position, message)
    }

    /// The child elements, in order, without the text around them.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.content.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text { .. } => None,
        })
    }
}

/// A piece of element content.
#[derive(Debug, Clone)]
pub enum Node {
    /// A child element.
    Element(Element),
    /// A run of text, with character and entity references expanded.
    Text {
        /// The characters of the run, which may be whitespace only.
        text: String,
        /// Where it begins.
        position: Position,
    },
}

/// Reads a document into the tree of its root element. What the tree drops
/// is checked for its place and its characters, and of an XML declaration the
/// encoding it names, but not the version; nor is the target of a processing
/// instruction checked, or the declarations of a document type.
///
/// ```
/// use provatia_qti::xml;
///
/// let root = xml::parse("<a xmlns='urn:example'><b>text</b></a>")?;
/// assert!(root.name.is(Some("urn:example"), "a"));
///
/// let error = xml::parse("<a/><b/>").expect_err("the document has two roots");
/// assert_eq!(
///     error.to_string(),
///     "1:5: the document is not well-formed XML: it has content after its root element"
/// );
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
///
/// # Errors
///
/// Returns one diagnostic, at the place reading stopped, for a document
/// that is not well-formed, declares an encoding other than UTF-8 or its part
/// US-ASCII, uses an undeclared namespace prefix, nests elements deeper than
/// [`MAX_DEPTH`], has a start tag of more than [`MAX_ATTRIBUTES`] attributes,
/// has more than [`MAX_NAMESPACE_BINDINGS`] namespace declarations in scope,
/// holds a name of more than [`MAX_NAME_CHARACTERS`] characters, or has more
/// than [`MAX_NODES`] elements and attributes.
pub fn parse(text: &str) -> Result<Element, DocumentError> {
    parse_within(text, MAX_NODES)
}

/// Reads a document as [`parse`] does, of at most `max_nodes` elements and
/// attributes in the place of [`MAX_NODES`]: one that lists others, as the
/// manifest of a content package does, grows with their number.
///
/// # Errors
///
/// Returns what [`parse`] returns.
pub fn parse_within(text: &str, max_nodes: usize) -> Result<Element, DocumentError> {
    reader::tree(text, max_nodes).map_err(|diagnostic| {
        let mut diagnostics = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
        diagnostics.push(diagnostic);
        DocumentError::new(diagnostics)
    })
}

/// The diagnostic of an element that lacks the unqualified attribute
/// `local`, which its declaration requires.
pub(crate) fn missing_attribute(element: &Element, local: &str) -> Diagnostic {
    Diagnostic::new(
        element.position,
        format!("{} lacks the required attribute {local}", element.qualified),
    )
}
