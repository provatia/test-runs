//! Inclusions of XInclude 1.0, which the QTI 3.0.1 XSD admits in content,
//! among the members of a section, and among the rules of response and
//! outcome processing.

use super::ExtensionElement;
use crate::content::{Flow, walk_fields, walk_variants};
use crate::read::{self, Attributes, Read, Reporter};
use crate::simple_types::{ExtensionAttribute, qti_enumeration};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{Element, Name, Node};

/// The namespace of XInclude 1.0.
const XINCLUDE: &str = "http://www.w3.org/2001/XInclude";

/// What reads the elements of a fallback as what the place of its inclusion
/// holds: given an element of the fallback and its parent, it returns what
/// it makes of the element, or `None` for an element that is not of that
/// content.
pub(crate) type ReadFallback<'r, T> =
    &'r dyn Fn(&mut Reporter, &Element, &Element) -> Option<Read<T>>;

qti_enumeration! {
    /// How the file an `xi:include` names is included.
    IncludeParse {
        /// As XML: its root element stands for the inclusion.
        Xml = "xml",
        /// As text.
        Text = "text",
    }
}

/// An `xi:include` of XInclude 1.0: the place of the content of another
/// file, which whoever resolves the inclusion, such as a content package,
/// puts there. The model keeps the inclusion as written and does not
/// resolve it. `T` is what the place of the inclusion holds, such as
/// [`Flow`](crate::content::Flow) in content: the QTI elements of its
/// fallback are read as that.
///
/// Reading rejects an `xpointer`, which would include part of a file: no
/// public QTI document says which XPointer schemes content uses. Without
/// one, XInclude 1.0 requires `href` where the file is included as XML,
/// and reading reports one missing there; an inclusion as text without
/// `href` names the document itself. XInclude 1.0 forbids a fragment
/// identifier in `href`, an empty `href` where the file is included as
/// XML, which includes the document in itself (section 4.2.7, "Inclusion
/// Loops"), and an `accept` or `accept-language` outside the characters
/// from space to `~`.
///
/// ```
/// use provatia_qti::content::{Block, BlockStatic, Flow};
/// use provatia_qti::{AssessmentItem, FallbackNode, IncludeNode};
///
/// let item = AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         xmlns:xi="http://www.w3.org/2001/XInclude"
///         identifier="mars" title="Mars" time-dependent="false">
///       <qti-item-body>
///         <xi:include href="passage.xml"><xi:fallback><p>No passage</p></xi:fallback></xi:include>
///       </qti-item-body>
///     </qti-assessment-item>"#)?;
/// let body = item.item_body.expect("the item has a body");
/// let Block::Static(BlockStatic::Include(include)) = &body.content[0] else {
///     panic!("the body holds the inclusion")
/// };
/// assert_eq!(include.href.as_deref(), Some("passage.xml"));
/// let IncludeNode::Fallback(fallback) = &include.content[0] else {
///     panic!("the inclusion holds a fallback")
/// };
/// assert!(matches!(fallback.content[..], [FallbackNode::Content(Flow::Block(_))]));
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include<T> {
    /// The URI of the file, relative to the document. Absent, it names the
    /// document itself, as an empty URI does (XInclude 1.0, section 3.1),
    /// which only an inclusion as text may include.
    pub href: Option<String>,
    /// How the file is included; `None` stands for XML.
    pub parse: Option<IncludeParse>,
    /// The character encoding of a file included as text.
    pub encoding: Option<String>,
    /// The media types to request the file in, as the HTTP `Accept` header.
    pub accept: Option<String>,
    /// The languages to request the file in, as the HTTP `Accept-Language`
    /// header.
    pub accept_language: Option<String>,
    /// Its attributes of other namespaces, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Its content, in order, whitespace included.
    pub content: Vec<IncludeNode<T>>,
}

impl<T> Include<T> {
    /// Reads `element`, an `xi:include` in a place whose content `read`
    /// reads.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        read: ReadFallback<'_, T>,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let href: Read<Option<String>> = attributes.optional(reporter, "href");
        let parse = attributes.optional(reporter, "parse");
        let xpointer: Read<Option<String>> = attributes.optional(reporter, "xpointer");
        let encoding = attributes.optional(reporter, "encoding");
        let accept: Read<Option<String>> = attributes.optional(reporter, "accept");
        let accept_language: Read<Option<String>> =
            attributes.optional(reporter, "accept-language");
        let extensions = attributes.finish_with_namespaced_extensions(reporter, XINCLUDE);
        if let Ok(Some(_)) = xpointer {
            reporter.report(
                element.position,
                format!(
                    "{} carries an xpointer; only whole files are included",
                    element.qualified
                ),
            );
        }
        if let Ok(href) = &href {
            check_href(reporter, element, href.as_deref(), parse.ok().flatten());
        }
        for (attribute, value) in [("accept", &accept), ("accept-language", &accept_language)] {
            if let Ok(Some(value)) = value
                && !value
                    .chars()
                    .all(|character| matches!(character, ' '..='~'))
            {
                reporter.report(
                    element.position,
                    format!(
                        "the {attribute} of {} holds a character outside space to ~, which \
                         XInclude forbids",
                        element.qualified
                    ),
                );
            }
        }
        let mut has_fallback = false;
        let content = element
            .content
            .iter()
            .map(|node| match node {
                Node::Text { text, .. } => Ok(IncludeNode::Text(text.clone())),
                Node::Element(child) if is_fallback(&child.name) && !has_fallback => {
                    has_fallback = true;
                    Fallback::read(reporter, child, read).map(IncludeNode::Fallback)
                }
                Node::Element(child) if !is_xinclude(&child.name) => Ok(IncludeNode::Element(
                    ExtensionElement::read(reporter, child),
                )),
                Node::Element(child) => read::not_allowed(reporter, child, element),
            })
            .collect();
        Ok(Self {
            href: href?,
            parse: parse?,
            encoding: encoding?,
            accept: accept?,
            accept_language: accept_language?,
            extensions,
            content: read::all(content)?,
        })
    }

    /// What the fallback of the inclusion holds of the place of the
    /// inclusion, in document order, what the fallbacks of the inclusions
    /// it holds hold included: what stands for the inclusion while it is
    /// not resolved.
    ///
    /// ```
    /// use provatia_qti::{AssessmentSection, SectionMember};
    ///
    /// let section = AssessmentSection::read(r#"
    ///     <qti-assessment-section xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         xmlns:xi="http://www.w3.org/2001/XInclude"
    ///         identifier="moons" title="Moons" visible="true">
    ///       <xi:include href="phobos.xml"><xi:fallback>
    ///         <qti-assessment-item-ref identifier="I1" href="items/phobos.xml"/>
    ///       </xi:fallback></xi:include>
    ///     </qti-assessment-section>"#)?;
    /// let SectionMember::Include(include) = &section.members[0] else {
    ///     panic!("the section holds the inclusion")
    /// };
    /// let members: Vec<&SectionMember> = include.fallback_contents().collect();
    /// assert!(matches!(members[..], [SectionMember::ItemRef(_)]));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn fallback_contents(&self) -> impl Iterator<Item = &T> {
        self.content
            .iter()
            .filter_map(|node| match node {
                IncludeNode::Fallback(fallback) => Some(fallback),
                IncludeNode::Element(_) | IncludeNode::Text(_) => None,
            })
            .flat_map(|fallback| &fallback.content)
            .flat_map(FallbackNode::contents)
    }
}

impl<T: WriteXml> WriteXml for Include<T> {
    fn write(&self, writer: &mut Writer) {
        // Each inclusion binds its prefix, so that it is in its namespace
        // wherever it is written.
        let attributes = WrittenAttributes::new()
            .binding(Some("xi"), XINCLUDE)
            .with_optional("href", self.href.as_ref())
            .with_optional("parse", self.parse)
            .with_optional("encoding", self.encoding.as_ref())
            .with_optional("accept", self.accept.as_ref())
            .with_optional("accept-language", self.accept_language.as_ref())
            .with_extensions(&self.extensions);
        writer.mixed("xi:include", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}

walk_fields!(part Include<Flow> { content });

/// A piece of the content of an [`Include`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IncludeNode<T> {
    /// The `xi:fallback`, of which there is at most one.
    Fallback(Fallback<T>),
    /// An element of another namespace, or of none, kept as written, which
    /// XInclude ignores.
    Element(ExtensionElement),
    /// A run of text, which XInclude ignores.
    Text(String),
}

walk_variants!(IncludeNode<Flow> { Fallback, Element } else { Text });

impl<T: WriteXml> WriteXml for IncludeNode<T> {
    fn write(&self, writer: &mut Writer) {
        match self {
            IncludeNode::Fallback(fallback) => fallback.write(writer),
            IncludeNode::Element(element) => element.write(writer),
            IncludeNode::Text(text) => writer.text(text),
        }
    }
}

/// An `xi:fallback`: what stands for the inclusion when its file cannot be
/// found, nothing when it is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallback<T> {
    /// Its attributes of other namespaces, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// Its content, in order, whitespace included.
    pub content: Vec<FallbackNode<T>>,
}

impl<T> Fallback<T> {
    fn read(reporter: &mut Reporter, element: &Element, read: ReadFallback<'_, T>) -> Read<Self> {
        let extensions =
            Attributes::new(element).finish_with_namespaced_extensions(reporter, XINCLUDE);
        let content = element
            .content
            .iter()
            .map(|node| match node {
                Node::Text { text, .. } => Ok(FallbackNode::Text(text.clone())),
                Node::Element(child) if is_include(&child.name) => {
                    Include::read(reporter, child, read)
                        .map(|include| FallbackNode::Include(Box::new(include)))
                }
                Node::Element(child) if is_xinclude(&child.name) => {
                    read::not_allowed(reporter, child, element)
                }
                Node::Element(child) => match read(reporter, child, element) {
                    Some(content) => content.map(FallbackNode::Content),
                    None if read::qti_local(&child.name).is_some() => {
                        read::not_allowed(reporter, child, element)
                    }
                    None => Ok(FallbackNode::Element(ExtensionElement::read(
                        reporter, child,
                    ))),
                },
            })
            .collect();
        Ok(Self {
            extensions,
            content: read::all(content)?,
        })
    }
}

impl<T: WriteXml> WriteXml for Fallback<T> {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new().with_extensions(&self.extensions);
        writer.mixed("xi:fallback", attributes, |writer| {
            write::each(writer, &self.content);
        });
    }
}

walk_fields!(Fallback<Flow> { content });

/// A piece of the content of a [`Fallback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FallbackNode<T> {
    /// An `xi:include`, tried when the fallback is.
    Include(Box<Include<T>>),
    /// A QTI element of what the place of the inclusion holds, read as such.
    Content(T),
    /// An element of another namespace, or of none, kept as written.
    Element(ExtensionElement),
    /// A run of text.
    Text(String),
}

impl<T> FallbackNode<T> {
    /// What the node holds of the place of the inclusion: its content, or
    /// that of the fallback of the inclusion it is, in document order.
    pub(crate) fn contents(&self) -> Box<dyn Iterator<Item = &T> + '_> {
        match self {
            FallbackNode::Include(include) => Box::new(include.fallback_contents()),
            FallbackNode::Content(content) => Box::new(std::iter::once(content)),
            FallbackNode::Element(_) | FallbackNode::Text(_) => Box::new(std::iter::empty()),
        }
    }
}

impl<T: WriteXml> WriteXml for FallbackNode<T> {
    fn write(&self, writer: &mut Writer) {
        match self {
            FallbackNode::Include(include) => include.write(writer),
            FallbackNode::Content(content) => content.write(writer),
            FallbackNode::Element(element) => element.write(writer),
            FallbackNode::Text(text) => writer.text(text),
        }
    }
}

walk_variants!(FallbackNode<Flow> { Include, Content, Element } else { Text });

/// Whether `name` is that of an `xi:include`.
pub(crate) fn is_include(name: &Name) -> bool {
    name.is(Some(XINCLUDE), "include")
}

/// Whether `name` is that of an `xi:fallback`.
fn is_fallback(name: &Name) -> bool {
    name.is(Some(XINCLUDE), "fallback")
}

/// Reports what XInclude 1.0 forbids of `href`, the `href` of `element`,
/// which includes its file as `parse` says: a fragment identifier, and, for
/// a file included as XML, an empty or absent `href`, which names the
/// document that holds `element`.
fn check_href(
    reporter: &mut Reporter,
    element: &Element,
    href: Option<&str>,
    parse: Option<IncludeParse>,
) {
    let href = href.unwrap_or_default();
    if href.contains('#') {
        reporter.report(
            element.position,
            format!(
                "the href of {} holds a fragment identifier, which XInclude forbids",
                element.qualified
            ),
        );
    }
    if href.is_empty() && parse != Some(IncludeParse::Text) {
        reporter.report(
            element.position,
            format!(
                "{} names no file, which includes the document in itself; XInclude forbids \
                 that where a file is included as XML",
                element.qualified
            ),
        );
    }
}

/// Whether `name` is in the namespace of XInclude.
fn is_xinclude(name: &Name) -> bool {
    name.namespace.as_deref() == Some(XINCLUDE)
}
