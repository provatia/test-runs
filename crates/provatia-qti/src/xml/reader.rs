//! The reading of a document into its tree, by the events of quick-xml.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesDecl, BytesRef, BytesStart, Event, attributes};
use quick_xml::name::{NamespaceError, PrefixDeclaration, QName, ResolveResult};
use quick_xml::{NsReader, XmlVersion};

use super::characters::{
    character_data, characters, is_char, is_whitespace, not_well_formed, qualified_name,
    within_limit,
};
use super::position::{LineIndex, advanced};
use super::{
    Attribute, Element, MAX_ATTRIBUTES, MAX_DEPTH, MAX_NAMESPACE_BINDINGS, Name,
    NamespaceDeclaration, Node,
};
use crate::diagnostics::{Diagnostic, Position, excerpt};

/// Reads a document of at most `max_nodes` elements and attributes into the
/// tree of its root element, stopping at the first violation.
pub(super) fn tree(text: &str, max_nodes: usize) -> Result<Element, Diagnostic> {
    // quick-xml counts its offsets from after a byte order mark.
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    characters(text)?;
    let mut lines = LineIndex::new(text);
    let mut reader = NsReader::from_str(text);
    reader
        .resolver_mut()
        .set_max_namespace_bindings(MAX_NAMESPACE_BINDINGS);
    reader.config_mut().check_comments = true;
    let mut held = Held {
        namespaces: HashMap::new(),
        nodes: 0,
        max_nodes,
    };
    let mut open: Vec<Element> = Vec::new();
    let mut root = None;
    loop {
        let offset = reader.buffer_position();
        let position = lines.position(offset);
        let read = reader
            .read_resolved_event()
            .map(|(namespace, event)| (held.shared(&namespace, position), event));
        let (namespace, event) = match read {
            Ok((namespace, event)) => (namespace?, event),
            Err(error) => {
                let stopped = lines.position(reader.error_position());
                return Err(read_error(&error, position, stopped));
            }
        };
        match event {
            Event::Start(_) | Event::Empty(_) if root.is_some() => {
                return Err(outside_root(true, position));
            }
            Event::Start(_) | Event::Empty(_) if open.len() == MAX_DEPTH => {
                return Err(Diagnostic::new(
                    position,
                    format!("the document nests elements deeper than {MAX_DEPTH} levels"),
                ));
            }
            Event::Start(start) => {
                open.push(element(&reader, &mut held, &start, namespace, position)?);
            }
            Event::Empty(start) => {
                let empty = element(&reader, &mut held, &start, namespace, position)?;
                place(&mut open, &mut root, empty);
            }
            Event::End(_) => {
                let mut closed = open.pop().ok_or_else(|| {
                    Diagnostic::new(
                        position,
                        "the document is not well-formed XML: end tag without a start tag",
                    )
                })?;
                // A list reserves room for four nodes with its first, which
                // would quadruple the memory of a tree of nested elements.
                closed.content.shrink_to_fit();
                place(&mut open, &mut root, closed);
            }
            Event::Text(content) => {
                if open.is_empty() && !content.as_ref().chars().all(is_whitespace) {
                    return Err(outside_root(root.is_some(), position));
                }
                character_data(&content, position)?;
                append_text(&mut open, position, &content.xml10_content());
            }
            Event::CData(content) => {
                if open.is_empty() {
                    return Err(outside_root(root.is_some(), position));
                }
                append_text(&mut open, position, &content.xml10_content());
            }
            Event::GeneralRef(reference) => {
                if open.is_empty() {
                    return Err(outside_root(root.is_some(), position));
                }
                let resolved = resolve_reference(&reference, position)?;
                append_text(&mut open, position, &resolved);
            }
            Event::Eof => {
                return root.ok_or_else(|| {
                    Diagnostic::new(
                        position,
                        "the document is not well-formed XML: it ends before its root element closes",
                    )
                });
            }
            Event::Decl(_) if offset > 0 => {
                return Err(not_well_formed(
                    position,
                    "an XML declaration stands after the start",
                ));
            }
            Event::DocType(_) if root.is_some() || !open.is_empty() => {
                return Err(not_well_formed(
                    position,
                    "a document type declaration stands after the root element begins",
                ));
            }
            Event::Decl(declaration) => encoding(&declaration, position)?,
            Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
}

/// Checks that the XML `declaration` at `position` names no encoding but
/// UTF-8, or US-ASCII, a part of it: a reader that follows another, as XML 1.0,
/// section 4.3.3, has it, sees other characters.
fn encoding(declaration: &BytesDecl<'_>, position: Position) -> Result<(), Diagnostic> {
    let named = declaration.encoding().transpose();
    let named = named.map_err(|error| not_well_formed(position, &error.to_string()))?;
    let is_read = |named: &str| {
        let read = ["UTF-8", "UTF8", "US-ASCII", "ASCII"];
        read.iter().any(|name| named.eq_ignore_ascii_case(name))
    };
    match named {
        Some(named) if !is_read(&named) => Err(Diagnostic::new(
            position,
            format!(
                "the document declares the encoding {}; save it as UTF-8, and declare that or none",
                excerpt(&named)
            ),
        )),
        _ => Ok(()),
    }
}

/// The diagnostic of `error`, which quick-xml reports reading the event that
/// begins at `position`, having stopped at `stopped`.
fn read_error(error: &quick_xml::Error, position: Position, stopped: Position) -> Diagnostic {
    match error {
        quick_xml::Error::Namespace(NamespaceError::TooManyBindings(_)) => Diagnostic::new(
            position,
            format!(
                "the document has more than {MAX_NAMESPACE_BINDINGS} namespace declarations in scope"
            ),
        ),
        _ => Diagnostic::new(
            stopped,
            format!(
                "the document is not well-formed XML: {}",
                excerpt(&error.to_string())
            ),
        ),
    }
}

/// What the tree of a document holds so far.
struct Held {
    /// One copy of each namespace, by the value of its declaration as
    /// written.
    namespaces: HashMap<String, Arc<str>>,
    /// The number of elements and attributes.
    nodes: usize,
    /// The most there may be.
    max_nodes: usize,
}

impl Held {
    /// The namespace a name resolved to, as the tree holds it.
    fn shared(
        &mut self,
        namespace: &ResolveResult<'_>,
        position: Position,
    ) -> Result<Option<Arc<str>>, Diagnostic> {
        match namespace {
            ResolveResult::Unbound => Ok(None),
            ResolveResult::Bound(namespace) => {
                let written = namespace.as_ref();
                if let Some(held) = self.namespaces.get(written) {
                    return Ok(Some(Arc::clone(held)));
                }
                let declaration = attributes::Attribute {
                    key: QName("xmlns"),
                    value: Cow::Borrowed(written),
                };
                // A value that cannot be read is reported with the
                // attributes of the element that declares it.
                let namespace = declaration.normalized_value(XmlVersion::Implicit1_0);
                let namespace: Arc<str> = Arc::from(namespace.unwrap_or_default());
                self.namespaces
                    .insert(written.to_owned(), Arc::clone(&namespace));
                Ok(Some(namespace))
            }
            ResolveResult::Unknown(prefix) => Err(Diagnostic::new(
                position,
                format!("the namespace prefix {} is not declared", excerpt(prefix)),
            )),
        }
    }

    /// Counts an element or an attribute at `position`, which must be within
    /// the maximum.
    fn count(&mut self, position: Position) -> Result<(), Diagnostic> {
        self.nodes += 1;
        if self.nodes > self.max_nodes {
            return Err(Diagnostic::new(
                position,
                format!(
                    "the document has more than {} elements and attributes",
                    self.max_nodes
                ),
            ));
        }
        Ok(())
    }
}

/// The diagnostic of content other than whitespace, comments, and
/// processing instructions outside the root element, which XML forbids.
fn outside_root(after: bool, position: Position) -> Diagnostic {
    let place = if after { "after" } else { "before" };
    Diagnostic::new(
        position,
        format!("the document is not well-formed XML: it has content {place} its root element"),
    )
}

fn element(
    reader: &NsReader<&[u8]>,
    held: &mut Held,
    start: &BytesStart<'_>,
    namespace: Option<Arc<str>>,
    position: Position,
) -> Result<Element, Diagnostic> {
    let qualified = start.name().as_ref().to_owned();
    qualified_name(&qualified, "element", position)?;
    held.count(position)?;
    let tag = start.as_ref();
    // Each attribute is located from the one before it, so that locating
    // them all reads the tag once.
    let mut located = (0, Position::new(position.line(), position.column() + 1));
    let mut namespaces = Vec::new();
    let mut attributes = Vec::new();
    for (index, attribute) in start.attributes().enumerate() {
        if index == MAX_ATTRIBUTES {
            return Err(Diagnostic::new(
                position,
                format!("{qualified} has more than {MAX_ATTRIBUTES} attributes"),
            ));
        }
        let attribute = attribute.map_err(|error| {
            Diagnostic::new(
                position,
                format!(
                    "the document is not well-formed XML: {}",
                    excerpt(&error.to_string())
                ),
            )
        })?;
        let key = attribute.key;
        // quick-xml lends the name from the text of the tag.
        let offset = key.as_ref().as_ptr().addr() - tag.as_ptr().addr();
        let attribute_position = advanced(located.1, &tag[located.0..offset]);
        located = (offset, attribute_position);
        qualified_name(key.as_ref(), "attribute", attribute_position)?;
        // XML 1.0, production 40: whitespace stands before each attribute.
        if !tag[..offset].ends_with(is_whitespace) {
            return Err(not_well_formed(
                attribute_position,
                &format!("no whitespace stands before attribute {}", key.as_ref()),
            ));
        }
        held.count(attribute_position)?;
        let value = attribute_value(&attribute, attribute_position)?;
        if let Some(declaration) = key.as_namespace_binding() {
            let prefix = match declaration {
                PrefixDeclaration::Default => None,
                PrefixDeclaration::Named(prefix) => Some(prefix.to_owned()),
            };
            within_limit(&value, "a namespace", attribute_position)?;
            // XML Namespaces 1.0, section 5, "No Prefix Undeclaring": only the
            // default namespace is undeclared.
            if prefix.is_some() && value.is_empty() {
                return Err(not_well_formed(
                    attribute_position,
                    &format!("{} binds its prefix to no namespace", key.as_ref()),
                ));
            }
            namespaces.push(NamespaceDeclaration {
                prefix,
                namespace: value,
            });
            continue;
        }
        let (resolved, local) = reader.resolver().resolve_attribute(key);
        let name = Name {
            namespace: held.shared(&resolved, attribute_position)?,
            local: local.as_ref().to_owned(),
        };
        // XML Namespaces 1.0, section 6.3: no two attributes of an element
        // have the same expanded name, though their prefixes differ.
        if let Some(earlier) = attributes
            .iter()
            .find(|earlier: &&Attribute| earlier.name == name)
        {
            return Err(Diagnostic::new(
                attribute_position,
                format!(
                    "the document is not well-formed XML: attribute {} has the name of {}",
                    key.as_ref(),
                    earlier.qualified
                ),
            ));
        }
        attributes.push(Attribute {
            name,
            qualified: key.as_ref().to_owned(),
            value,
            position: attribute_position,
        });
    }
    // As of its content, a list reserves room for four with its first.
    namespaces.shrink_to_fit();
    attributes.shrink_to_fit();
    Ok(Element {
        name: Name {
            namespace,
            local: start.local_name().as_ref().to_owned(),
        },
        qualified,
        namespaces,
        attributes,
        content: Vec::new(),
        position,
    })
}

/// The normalised value of `attribute`, whose name is at `position`.
fn attribute_value(
    attribute: &attributes::Attribute<'_>,
    position: Position,
) -> Result<String, Diagnostic> {
    let name = attribute.key.as_ref();
    // XML 1.0, production 10: an attribute value holds no `<`.
    if attribute.value.contains('<') {
        return Err(not_well_formed(
            position,
            &format!("the value of attribute {name} holds <"),
        ));
    }
    let value = attribute
        .normalized_value(XmlVersion::Implicit1_0)
        .map_err(|error| {
            Diagnostic::new(
                position,
                format!(
                    "invalid value of attribute {name}: {}",
                    excerpt(&error.to_string())
                ),
            )
        })?;
    if let Some(character) = value.chars().find(|character| !is_char(*character)) {
        return Err(not_well_formed(
            position,
            &format!(
                "the value of attribute {name} holds U+{:04X}, which is not an XML character",
                u32::from(character)
            ),
        ));
    }
    Ok(value.into_owned())
}

/// Adds `element`, which is closed, to the innermost open element, or makes
/// it the root.
fn place(open: &mut [Element], root: &mut Option<Element>, element: Element) {
    match open.last_mut() {
        Some(parent) => parent.content.push(Node::Element(element)),
        None => *root = Some(element),
    }
}

/// Appends text to the innermost open element, joining it with text read
/// just before, as entity references split one run of text into several
/// events. An empty CDATA section is no text.
fn append_text(open: &mut [Element], position: Position, text: &str) {
    let Some(parent) = open.last_mut().filter(|_| !text.is_empty()) else {
        return;
    };
    match parent.content.last_mut() {
        Some(Node::Text { text: previous, .. }) => previous.push_str(text),
        _ => parent.content.push(Node::Text {
            text: text.to_owned(),
            position,
        }),
    }
}

/// The text a character reference or a predefined entity reference stands
/// for.
fn resolve_reference(
    reference: &BytesRef<'_>,
    position: Position,
) -> Result<Cow<'static, str>, Diagnostic> {
    match reference.resolve_char_ref() {
        Ok(Some(character)) if is_char(character) => Ok(Cow::Owned(character.to_string())),
        Ok(Some(character)) => Err(not_well_formed(
            position,
            &format!(
                "the character reference &{}; names U+{:04X}, which is not an XML character",
                reference.xml10_content(),
                u32::from(character)
            ),
        )),
        Ok(None) => {
            let name = reference.xml10_content();
            resolve_predefined_entity(&name)
                .map(Cow::Borrowed)
                .ok_or_else(|| {
                    Diagnostic::new(position, format!("undefined entity &{};", excerpt(&name)))
                })
        }
        Err(error) => Err(Diagnostic::new(
            position,
            format!(
                "invalid character reference &{};: {}",
                excerpt(&reference.xml10_content()),
                excerpt(&error.to_string())
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MAX_NAME_CHARACTERS, QTI, XML, parse};
    use super::*;

    fn text_of(element: &Element) -> String {
        element
            .content
            .iter()
            .map(|node| match node {
                Node::Text { text, .. } => text.clone(),
                Node::Element(child) => text_of(child),
            })
            .collect()
    }

    fn error(text: &str) -> String {
        parse(text)
            .expect_err("the text is not well-formed")
            .to_string()
    }

    #[test]
    fn names_resolve_to_namespaces() {
        let root = parse(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:m="http://www.w3.org/1998/Math/MathML" xml:lang="en"><m:math/></qti-assessment-item>"#,
        )
        .expect("the document is well-formed");
        assert!(root.name.is(Some(QTI), "qti-assessment-item"));
        assert_eq!(root.attributes.len(), 1);
        assert!(root.attributes[0].name.is(Some(XML), "lang"));
        let Node::Element(math) = &root.content[0] else {
            panic!("expected an element")
        };
        assert!(
            math.name
                .is(Some("http://www.w3.org/1998/Math/MathML"), "math")
        );
        assert_eq!(math.qualified, "m:math");
    }

    #[test]
    fn a_namespace_is_the_value_its_declaration_holds() {
        let root = parse(r#"<p:a xmlns:p="urn:u?a=1&amp;b=&#50;"/>"#)
            .expect("the document is well-formed");
        assert!(root.name.is(Some("urn:u?a=1&b=2"), "a"), "{root:?}");
        assert_eq!(root.namespaces[0].namespace, "urn:u?a=1&b=2");
    }

    #[test]
    fn the_names_of_a_document_share_one_copy_of_a_namespace() {
        let text = format!(
            "<a xmlns='urn:u' xmlns:p='urn:u'>{}</a>",
            "<b p:c=''/>".repeat(1_000)
        );
        let root = parse(&text).expect("the document is well-formed");
        let own = root.name.namespace.as_ref().expect("a has a namespace");
        let shares = |name: &Name| {
            name.namespace
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, own))
        };
        let sharing = root
            .elements()
            .filter(|b| shares(&b.name) && shares(&b.attributes[0].name))
            .count();
        assert_eq!(sharing, 1_000);
    }

    #[test]
    fn namespace_declarations_are_kept_apart_from_attributes() {
        let root = parse(
            r#"<xs:schema xmlns="urn:target" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:m3="http://www.w3.org/1998/Math/MathML" version="1"/>"#,
        )
        .expect("the document is well-formed");
        let declaration = |prefix: Option<&str>, namespace: &str| NamespaceDeclaration {
            prefix: prefix.map(str::to_owned),
            namespace: namespace.to_owned(),
        };
        assert_eq!(
            root.namespaces,
            [
                declaration(None, "urn:target"),
                declaration(Some("xs"), "http://www.w3.org/2001/XMLSchema"),
                declaration(Some("m3"), "http://www.w3.org/1998/Math/MathML"),
            ]
        );
        assert_eq!(root.attributes.len(), 1);
        assert_eq!(root.attributes[0].qualified, "version");
    }

    #[test]
    fn text_keeps_whitespace_and_expands_references() {
        let root = parse("<p>a &amp; b&#x20;<![CDATA[<c>]]>\n d</p>")
            .expect("the document is well-formed");
        assert_eq!(root.content.len(), 1, "{root:?}");
        assert_eq!(text_of(&root), "a & b <c>\n d");
        let empty = parse("<p><![CDATA[]]></p>").expect("the document is well-formed");
        assert!(empty.content.is_empty(), "{empty:?}");
    }

    #[test]
    fn comments_and_processing_instructions_are_dropped() {
        let root =
            parse("<?xml version=\"1.0\"?><!-- c --><a><!-- c --><b/><?pi x?></a>\n<!-- c -->\n")
                .expect("the document is well-formed");
        assert_eq!(root.content.len(), 1);
    }

    #[test]
    fn positions_are_lines_and_columns() {
        let root = parse("<a>\n  <b\n     c=\"1\"/>\n</a>").expect("the document is well-formed");
        assert_eq!(root.position, Position::new(1, 1));
        let Node::Element(b) = &root.content[1] else {
            panic!("expected an element")
        };
        assert_eq!(b.position, Position::new(2, 3));
        assert_eq!(b.attributes[0].position, Position::new(3, 6));
    }

    #[test]
    fn attribute_positions_are_those_of_their_names() {
        let root = parse("<img src=\"images/alt.png\" title='alt=\"x\"'\n  alt = \"Mars\"/>")
            .expect("the document is well-formed");
        let positions: Vec<(&str, Position)> = root
            .attributes
            .iter()
            .map(|attribute| (attribute.qualified.as_str(), attribute.position))
            .collect();
        assert_eq!(
            positions,
            [
                ("src", Position::new(1, 6)),
                ("title", Position::new(1, 27)),
                ("alt", Position::new(2, 3)),
            ]
        );
    }

    #[test]
    fn malformed_documents_are_located() {
        assert!(
            error("<a>\n<b></a>").starts_with("2:4: the document is not well-formed XML: "),
            "the mismatched end tag is located"
        );
        assert_eq!(
            error("<a xmlns:x=\"u\"><y:b/></a>"),
            "1:16: the namespace prefix y is not declared"
        );
        assert_eq!(
            error("<a>\n<b>"),
            "2:4: the document is not well-formed XML: it ends before its root element closes"
        );
    }

    #[test]
    fn text_holds_only_xml_characters() {
        assert_eq!(
            error("<p>\n a\u{1}b</p>"),
            "2:3: the document is not well-formed XML: U+0001 is not an XML character"
        );
        assert_eq!(
            error("<p><![CDATA[a\u{FFFE}]]></p>"),
            "1:14: the document is not well-formed XML: U+FFFE is not an XML character"
        );
        assert_eq!(
            error("<p>\n<!-- \u{1} --></p>"),
            "2:6: the document is not well-formed XML: U+0001 is not an XML character"
        );
    }

    #[test]
    fn a_character_reference_names_an_xml_character() {
        assert_eq!(
            error("<p>x&#1;y</p>"),
            "1:5: the document is not well-formed XML: the character reference &#1; names U+0001, which is not an XML character"
        );
        assert_eq!(
            error("<p a='x&#xFFFE;'/>"),
            "1:4: the document is not well-formed XML: the value of attribute a holds U+FFFE, which is not an XML character"
        );
        assert!(parse("<p>&#x9;&#x10000;</p>").is_ok());
    }

    #[test]
    fn character_data_holds_no_cdata_end() {
        assert_eq!(
            error("<p>a]]>b</p>"),
            "1:5: the document is not well-formed XML: character data holds ]]>"
        );
        assert!(parse("<p>a]]&gt;b ]] ></p>").is_ok());
    }

    #[test]
    fn an_attribute_value_holds_no_less_than_sign() {
        assert_eq!(
            error("<p b='1' a='x<y'/>"),
            "1:10: the document is not well-formed XML: the value of attribute a holds <"
        );
        assert!(parse("<p a='x&lt;y'/>").is_ok());
    }

    #[test]
    fn names_are_qualified_names() {
        assert_eq!(
            error("<1p/>"),
            "1:1: the document is not well-formed XML: the element name 1p is not an XML qualified name"
        );
        assert_eq!(
            error("<p 1a='x'/>"),
            "1:4: the document is not well-formed XML: the attribute name 1a is not an XML qualified name"
        );
        assert_eq!(
            error("<a xmlns:b='urn:u'><b:c:d/></a>"),
            "1:20: the document is not well-formed XML: the element name b:c:d is not an XML qualified name"
        );
    }

    #[test]
    fn markup_the_tree_drops_stands_where_xml_admits_it() {
        for (text, rejection) in [
            (
                "<a><!-- b -- c --></a>",
                "1:11: the document is not well-formed XML: ill-formed document: forbidden string `--` was found in a comment",
            ),
            (
                "\n<?xml version='1.0'?><a/>",
                "2:1: the document is not well-formed XML: an XML declaration stands after the start",
            ),
            (
                "<a/><!DOCTYPE a>",
                "1:5: the document is not well-formed XML: a document type declaration stands after the root element begins",
            ),
        ] {
            assert_eq!(error(text), rejection);
        }
        let marked = parse("\u{FEFF}<?xml version='1.0'?><!DOCTYPE a>\n<a/>")
            .expect("the document is well-formed");
        assert_eq!(marked.position, Position::new(2, 1));
    }

    #[test]
    fn a_document_declares_no_encoding_but_utf_8() {
        for declared in ["", " encoding='utf-8'", " encoding=\"US-ASCII\""] {
            let text = format!("<?xml version='1.0'{declared}?><a/>");
            parse(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
        }
        for (declared, rejection) in [
            (
                "encoding='ISO-8859-1'",
                "1:1: the document declares the encoding ISO-8859-1; save it as UTF-8, and declare that or none",
            ),
            (
                "encoding=UTF-8",
                "1:1: the document is not well-formed XML: position 27: attribute value must be enclosed in `\"` or `'`",
            ),
        ] {
            let text = format!("\u{FEFF}<?xml version='1.0' {declared}?><a/>");
            assert_eq!(error(&text), rejection);
        }
    }

    #[test]
    fn whitespace_stands_before_each_attribute() {
        assert_eq!(
            error("<a b='1'c='2'/>"),
            "1:9: the document is not well-formed XML: no whitespace stands before attribute c"
        );
    }

    #[test]
    fn a_prefix_is_bound_to_a_namespace() {
        assert_eq!(
            error("<a xmlns:p=''/>"),
            "1:4: the document is not well-formed XML: xmlns:p binds its prefix to no namespace"
        );
        parse("<a xmlns='u'><b xmlns=''/></a>").expect("the default namespace is undeclared");
    }

    #[test]
    fn an_attribute_name_is_unique_once_its_prefix_is_resolved() {
        assert_eq!(
            error(r#"<a xmlns:p="urn:u" xmlns:q="urn:u" p:x="1" q:x="2"/>"#),
            "1:44: the document is not well-formed XML: attribute q:x has the name of p:x"
        );
    }

    #[test]
    fn content_outside_the_root_element_is_rejected() {
        assert_eq!(
            error("<a/><b>"),
            "1:5: the document is not well-formed XML: it has content after its root element"
        );
        assert_eq!(
            error("<a></a>\n<b/>"),
            "2:1: the document is not well-formed XML: it has content after its root element"
        );
        assert_eq!(
            error("<a/>text"),
            "1:5: the document is not well-formed XML: it has content after its root element"
        );
        assert_eq!(
            error("text<a/>"),
            "1:1: the document is not well-formed XML: it has content before its root element"
        );
        assert_eq!(
            error("<a/>&amp;"),
            "1:5: the document is not well-formed XML: it has content after its root element"
        );
    }

    /// qti/content-model#Elements nested too deep
    #[test]
    fn nesting_is_limited() {
        let nested = |depth: usize| format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
        assert!(parse(&nested(MAX_DEPTH)).is_ok());
        assert_eq!(
            error(&nested(MAX_DEPTH + 1)),
            format!("1:301: the document nests elements deeper than {MAX_DEPTH} levels")
        );
        let empty_too_deep = format!(
            "{}<b/>{}",
            "<a>".repeat(MAX_DEPTH),
            "</a>".repeat(MAX_DEPTH)
        );
        assert_eq!(
            error(&empty_too_deep),
            format!("1:301: the document nests elements deeper than {MAX_DEPTH} levels")
        );
        assert_eq!(
            error(&nested(100_000)),
            format!("1:301: the document nests elements deeper than {MAX_DEPTH} levels")
        );
    }

    /// qti/content-model#Too many attributes
    #[test]
    fn attributes_are_limited() {
        assert_eq!(MAX_ATTRIBUTES, 128);
        // A start tag of `count` attributes, the first ten of them
        // namespace declarations.
        let attributes = |count: usize| {
            let attributes: Vec<String> = (0..count)
                .map(|index| {
                    if index < 10 {
                        format!("xmlns:n{index}='urn:n{index}'")
                    } else {
                        format!("a{index}=''")
                    }
                })
                .collect();
            format!("<a>\n  <b {}/></a>", attributes.join(" "))
        };
        let root = parse(&attributes(MAX_ATTRIBUTES)).expect("the document is well-formed");
        let b = root.elements().next().expect("a holds b");
        assert_eq!(
            (b.namespaces.len(), b.attributes.len()),
            (10, MAX_ATTRIBUTES - 10)
        );
        assert_eq!(
            error(&attributes(MAX_ATTRIBUTES + 1)),
            "2:3: b has more than 128 attributes"
        );
    }

    /// qti/content-model#Too many namespace declarations in scope
    #[test]
    fn namespace_declarations_in_scope_are_limited() {
        let declarations = |count: usize| {
            let declarations: Vec<String> = (0..count)
                .map(|index| format!("xmlns:n{index}='urn:n{index}'"))
                .collect();
            format!("<a {}>\n<b xmlns:p='urn:p'/></a>", declarations.join(" "))
        };
        assert!(parse(&declarations(MAX_NAMESPACE_BINDINGS - 1)).is_ok());
        assert_eq!(
            error(&declarations(MAX_NAMESPACE_BINDINGS)),
            "2:1: the document has more than 128 namespace declarations in scope"
        );
    }

    /// qti/content-model#Too many elements and attributes
    #[test]
    fn elements_and_attributes_are_limited() {
        // The root and 33,333 elements of two attributes each are the limit;
        // the last of them begins the fourth line.
        let text = format!(
            "<a>{}\n\n\n<b c='' xmlns:d='u'/><b/></a>",
            "<b c='' xmlns:d='u'/>".repeat(33_332)
        );
        assert_eq!(
            error(&text),
            "4:22: the document has more than 100000 elements and attributes"
        );
    }

    /// qti/content-model#Name too long
    #[test]
    fn names_are_limited() {
        let name = |characters: usize| "é".repeat(characters);
        let (longest, longer) = (name(MAX_NAME_CHARACTERS), name(MAX_NAME_CHARACTERS + 1));
        parse(&format!("<{longest} {longest}='' xmlns='{longest}'/>"))
            .expect("the names are within the limit");
        assert_eq!(
            [
                error(&format!("<a><{longer}/></a>")),
                error(&format!("<a b='' {longer}=''/>")),
                error(&format!("<a b='' xmlns:c='{longer}'/>")),
            ],
            [
                "1:4: the name of an element has more than 256 characters",
                "1:9: the name of an attribute has more than 256 characters",
                "1:9: the name of a namespace has more than 256 characters",
            ]
        );
    }
}
