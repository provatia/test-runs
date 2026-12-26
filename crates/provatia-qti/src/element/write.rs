//! The writing framework: each model type writes itself as XML, as the
//! statement of [`element`](crate::element) that binds it says, and another
//! crate writes a document of another vocabulary through the same
//! [`Writer`].
//!
//! Element-only content is indented two spaces per level; mixed content is
//! written as held.

use std::fmt;

use crate::extension::ExtensionElement;
use crate::simple_types::ExtensionAttribute;
use crate::xml::{QTI, XML, XSI};

/// The location of the QTI 3.0.1 schema, written on every root element.
const SCHEMA_LOCATION: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd";

/// What the writer's own namespace prefixes start with.
const EXTENSION_PREFIX: &str = "data-ext";

/// A model type that writes itself as an element, with what it holds,
/// through a [`Writer`].
pub(crate) trait WriteXml {
    /// Writes the element where `writer` is.
    fn write(&self, writer: &mut Writer);
}

impl<T: WriteXml> WriteXml for Option<T> {
    fn write(&self, writer: &mut Writer) {
        each(writer, self.as_slice());
    }
}

impl<T: WriteXml> WriteXml for Vec<T> {
    fn write(&self, writer: &mut Writer) {
        each(writer, self);
    }
}

impl<T: WriteXml, const N: usize> WriteXml for [T; N] {
    fn write(&self, writer: &mut Writer) {
        each(writer, self);
    }
}

/// The attributes of one element, in the order they are added, and the
/// namespace bindings its name needs.
#[derive(Debug, Default)]
pub struct WrittenAttributes<'a> {
    attributes: Vec<(&'a str, String)>,
    extensions: &'a [ExtensionAttribute],
    bindings: Vec<(Option<&'a str>, &'a str)>,
}

impl<'a> WrittenAttributes<'a> {
    /// No attribute and no binding.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the attribute `name`, whose value is written as `value`
    /// displays, escaped as XML requires.
    #[must_use]
    pub fn with(mut self, name: &'a str, value: &impl fmt::Display) -> Self {
        self.attributes.push((name, value.to_string()));
        self
    }

    /// Adds the attribute `name` when `value` is given, as
    /// [`WrittenAttributes::with`] does.
    #[must_use]
    pub fn with_optional(self, name: &'a str, value: Option<impl fmt::Display>) -> Self {
        match value {
            Some(value) => self.with(name, &value),
            None => self,
        }
    }

    /// Adds the extension attributes kept from reading.
    pub(crate) fn with_extensions(mut self, extensions: &'a [ExtensionAttribute]) -> Self {
        self.extensions = extensions;
        self
    }

    /// Binds `prefix`, or the default namespace for `None`, to `namespace`
    /// on the element, which declares the binding unless it is in scope
    /// already. An empty `namespace` undeclares the default namespace. The
    /// prefixes `data-ext0`, `data-ext1`, and so on are the writer's own.
    #[must_use]
    pub fn binding(mut self, prefix: Option<&'a str>, namespace: &'a str) -> Self {
        self.bindings.push((prefix, namespace));
        self
    }
}

/// Writes one document: its XML declaration, then its root element with the
/// default namespace and the `xsi:schemaLocation` the document is written
/// with. Element-only content is indented by two spaces a level, and text
/// and attribute values are escaped as XML requires.
///
/// ```
/// use provatia_qti::xml::{Writer, WrittenAttributes};
///
/// let moons = ["Phobos", "Deimos"];
/// let rings: Option<u8> = None;
/// let text = Writer::document_in("urn:example:planets", "urn:example:planets planets.xsd", |writer| {
///     let attributes = WrittenAttributes::new().with("name", &"Mars");
///     writer.elements("planet", attributes, |writer| {
///         for moon in moons {
///             writer.text_element("moon", WrittenAttributes::new(), moon);
///         }
///         writer.empty("rings", WrittenAttributes::new().with_optional("count", rings));
///         let crater = WrittenAttributes::new()
///             .binding(Some("c"), "urn:example:craters")
///             .with("name", &"Stickney & Hall");
///         writer.empty("c:crater", crater);
///     });
/// });
/// assert_eq!(
///     text,
///     r#"<?xml version="1.0" encoding="UTF-8"?>
/// <planet xmlns="urn:example:planets" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="urn:example:planets planets.xsd" name="Mars">
///   <moon>Phobos</moon>
///   <moon>Deimos</moon>
///   <rings/>
///   <c:crater xmlns:c="urn:example:craters" name="Stickney &amp; Hall"/>
/// </planet>
/// "#
/// );
/// ```
#[derive(Debug)]
pub struct Writer {
    output: String,
    /// The layout of each element open, innermost last.
    open: Vec<Layout>,
    /// The namespace bindings each element open declares, innermost last:
    /// a prefix, or `None` for the default namespace, and its namespace.
    /// An element declares only a binding not in scope, so that a deep tree
    /// of one vocabulary does not declare its namespace on every element
    /// and exceed `xml::MAX_NAMESPACE_BINDINGS` when it is read back.
    scopes: Vec<Vec<(Option<String>, String)>>,
    /// The default namespace of the document, declared on its root.
    namespace: String,
    /// The `xsi:schemaLocation` written on the root, if any.
    schema_location: Option<String>,
}

impl Writer {
    /// Writes `root` as a document in the QTI namespace.
    pub(crate) fn document(root: &impl WriteXml) -> String {
        Self::document_in(QTI, SCHEMA_LOCATION, |writer| root.write(writer))
    }

    /// Writes `root` as an element in the QTI namespace, which it declares
    /// as the default, with no XML declaration and no schema location: an
    /// element the XSD declares only inside another, written on its own.
    pub(crate) fn element(root: &impl WriteXml) -> String {
        let mut writer = Self {
            output: String::new(),
            open: Vec::new(),
            scopes: Vec::new(),
            namespace: QTI.to_owned(),
            schema_location: None,
        };
        root.write(&mut writer);
        writer.output
    }

    /// Writes `content`, mixed content of an element, without the element,
    /// inside which the QTI namespace is the default.
    pub(crate) fn content(content: &[impl WriteXml]) -> String {
        let mut writer = Self {
            output: String::new(),
            open: vec![Layout::Mixed],
            scopes: vec![vec![(None, QTI.to_owned())]],
            namespace: String::new(),
            schema_location: None,
        };
        each(&mut writer, content);
        writer.output
    }

    /// Writes the document whose root element `root` writes, with
    /// `namespace` as its default namespace and `schema_location` as its
    /// root's `xsi:schemaLocation`.
    #[must_use]
    pub fn document_in(
        namespace: &str,
        schema_location: &str,
        root: impl FnOnce(&mut Writer),
    ) -> String {
        let mut writer = Self {
            output: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
            open: Vec::new(),
            scopes: Vec::new(),
            namespace: namespace.to_owned(),
            schema_location: Some(schema_location.to_owned()),
        };
        root(&mut writer);
        writer.output.push('\n');
        writer.output
    }

    /// Writes the element `name`, unprefixed or with the prefix of a binding
    /// in scope, with no content.
    pub fn empty(&mut self, name: &str, attributes: WrittenAttributes<'_>) {
        self.start_tag(name, attributes);
        self.scopes.pop();
        self.output.push_str("/>");
    }

    /// Writes the element `name` with content of elements only, which
    /// `content` writes, each on a line of its own.
    pub fn elements(
        &mut self,
        name: &str,
        attributes: WrittenAttributes<'_>,
        content: impl FnOnce(&mut Writer),
    ) {
        self.with_content(name, attributes, Layout::Elements, content);
    }

    /// Writes the element `name` holding `children`, each on lines of its
    /// own.
    pub(crate) fn children(
        &mut self,
        name: &str,
        attributes: WrittenAttributes<'_>,
        children: &[&dyn WriteXml],
    ) {
        self.elements(name, attributes, |writer| {
            for child in children {
                child.write(writer);
            }
        });
    }

    /// Writes the element `name` whose content mixes text and elements.
    pub(crate) fn mixed(
        &mut self,
        name: &str,
        attributes: WrittenAttributes<'_>,
        content: &[impl WriteXml],
    ) {
        self.with_content(name, attributes, Layout::Mixed, |writer| {
            each(writer, content);
        });
    }

    /// Writes the element `name` holding only `text`.
    pub fn text_element(&mut self, name: &str, attributes: WrittenAttributes<'_>, text: &str) {
        self.with_content(name, attributes, Layout::Mixed, |writer| writer.text(text));
    }

    /// Writes `element`, an element of another vocabulary kept as read, in
    /// its namespace.
    ///
    /// ```
    /// use provatia_qti::ExtensionElement;
    /// use provatia_qti::xml::{self, Writer, WrittenAttributes};
    ///
    /// let lom = ExtensionElement::from_tree(&xml::parse(
    ///     r#"<lom xmlns="http://ltsc.ieee.org/xsd/LOM"><general/></lom>"#,
    /// )?);
    /// let text = Writer::document_in("urn:example:manifest", "", |writer| {
    ///     writer.elements("metadata", WrittenAttributes::new(), |writer| {
    ///         writer.extension_element(&lom);
    ///     });
    /// });
    /// assert!(text.contains(r#"<data-ext0:lom xmlns:data-ext0="http://ltsc.ieee.org/xsd/LOM">"#), "{text}");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn extension_element(&mut self, element: &ExtensionElement) {
        element.write(self);
    }

    /// Text in mixed content.
    pub(crate) fn text(&mut self, text: &str) {
        for character in text.chars() {
            match character {
                '&' => self.output.push_str("&amp;"),
                '<' => self.output.push_str("&lt;"),
                '>' => self.output.push_str("&gt;"),
                '\r' => self.output.push_str("&#xD;"),
                other => self.output.push(other),
            }
        }
    }

    fn with_content(
        &mut self,
        name: &str,
        attributes: WrittenAttributes<'_>,
        layout: Layout,
        content: impl FnOnce(&mut Writer),
    ) {
        self.start_tag(name, attributes);
        self.output.push('>');
        let content_start = self.output.len();
        self.open.push(layout);
        content(self);
        self.open.pop();
        self.scopes.pop();
        if self.output.len() == content_start {
            self.output.truncate(content_start - 1);
            self.output.push_str("/>");
            return;
        }
        if layout == Layout::Elements {
            self.new_line(self.open.len());
        }
        self.output.push_str("</");
        self.output.push_str(name);
        self.output.push('>');
    }

    /// Writes the start tag of `name` without its closing `>`, and opens
    /// the scope of the namespace bindings it declares.
    fn start_tag(&mut self, name: &str, attributes: WrittenAttributes<'_>) {
        if self.open.last() == Some(&Layout::Elements) {
            self.new_line(self.open.len());
        }
        self.output.push('<');
        self.output.push_str(name);
        self.scopes.push(Vec::new());
        if self.open.is_empty() {
            let namespace = std::mem::take(&mut self.namespace);
            self.declare(None, &namespace);
            if let Some(schema_location) = self.schema_location.take() {
                self.declare(Some("xsi"), XSI);
                self.attribute("xsi:schemaLocation", &schema_location);
            }
        }
        for (prefix, namespace) in attributes.bindings {
            if self.bound(prefix) != Some(namespace) {
                self.declare(prefix, namespace);
            }
        }
        for (name, value) in attributes.attributes {
            self.attribute(name, &value);
        }
        for extension in attributes.extensions {
            let Some(namespace) = extension.namespace.as_deref() else {
                self.attribute(&extension.name, &extension.value);
                continue;
            };
            let prefix = self.prefix_for(namespace);
            if self.bound(Some(&prefix)) != Some(namespace) {
                self.declare(Some(&prefix), namespace);
            }
            self.attribute(&format!("{prefix}:{}", extension.name), &extension.value);
        }
    }

    /// The namespace `prefix`, or the default namespace for `None`, is bound
    /// to where the writer is, if it is bound. The prefix `xml` is bound
    /// everywhere, and no other may name its namespace (XML Namespaces 1.0,
    /// section 3).
    fn bound(&self, prefix: Option<&str>) -> Option<&str> {
        if prefix == Some("xml") {
            return Some(XML);
        }
        self.scopes
            .iter()
            .rev()
            .flatten()
            .find(|(bound, _)| bound.as_deref() == prefix)
            .map(|(_, namespace)| namespace.as_str())
    }

    /// The prefix to write a name of `namespace` with where the writer is: the
    /// one of its own that is bound to it there, or else the next, which the
    /// start tag being written is to declare. They are `data-ext0`,
    /// `data-ext1`, and so on, since the name of an extension attribute, with
    /// its prefix, is to start with `data-` ([`super::extension_naming`]).
    /// None is bound to a second namespace, so the bindings in scope are no
    /// more than the namespaces in use.
    pub(crate) fn prefix_for(&self, namespace: &str) -> String {
        if namespace == XML {
            return "xml".to_owned();
        }
        let mut own = self.scopes.iter().flatten().filter(|(prefix, _)| {
            prefix
                .as_deref()
                .is_some_and(|it| it.starts_with(EXTENSION_PREFIX))
        });
        // Those in scope are numbered without a gap, as each is declared
        // inside the ones before it.
        let count = own.clone().count();
        let number = own.position(|(_, bound)| bound == namespace);
        format!("{EXTENSION_PREFIX}{}", number.unwrap_or(count))
    }

    /// Declares the binding of `prefix`, or of the default namespace for
    /// `None`, to `namespace` on the start tag being written.
    fn declare(&mut self, prefix: Option<&str>, namespace: &str) {
        match prefix {
            Some(prefix) => self.attribute(&format!("xmlns:{prefix}"), namespace),
            None => self.attribute("xmlns", namespace),
        }
        if let Some(here) = self.scopes.last_mut() {
            here.push((prefix.map(str::to_owned), namespace.to_owned()));
        }
    }

    fn attribute(&mut self, name: &str, value: &str) {
        self.output.push(' ');
        self.output.push_str(name);
        self.output.push_str("=\"");
        for character in value.chars() {
            match character {
                '&' => self.output.push_str("&amp;"),
                '<' => self.output.push_str("&lt;"),
                '"' => self.output.push_str("&quot;"),
                '\t' => self.output.push_str("&#x9;"),
                '\n' => self.output.push_str("&#xA;"),
                '\r' => self.output.push_str("&#xD;"),
                other => self.output.push(other),
            }
        }
        self.output.push('"');
    }

    fn new_line(&mut self, depth: usize) {
        self.output.push('\n');
        for _ in 0..depth {
            self.output.push_str("  ");
        }
    }
}

/// Writes each item of a sequence.
pub(crate) fn each<T: WriteXml>(writer: &mut Writer, items: &[T]) {
    for item in items {
        item.write(writer);
    }
}

/// How an element's content is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Elements,
    Mixed,
}
