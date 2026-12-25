//! Helpers of the tests: reading the documents of the repository and the
//! fetched sources, and the round-trip check of `qti/content-model`
//! "Lossless round trip" and "Equivalence of written XML", by which a
//! document read, written, and read again gives an equal model, and the
//! written XML is equivalent to the input, compared without the model, and
//! validates against its XSD: the QTI 3.0.1 XSD, or the PNP profile's for a
//! PNP document.
//!
//! The comparison and the validation read the schemas that
//! `conformance/fetch-sources.sh` fetches, and validation runs `xmllint`.
//!
//! A test of a rejection asserts each diagnostic with its line and column,
//! through [`diagnostics`], [`located`], or [`body_diagnostics`]. The
//! documents of the `qti-examples` corpus are listed by [`corpus`].

pub(crate) mod corpus;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use provatia_qti::xml::XSI;
use provatia_qti::{AssessmentItem, Description, DocumentError, InteractionKind};
use quick_xml::NsReader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

/// The namespace of the PNP profile, as its XSD declares it.
pub(crate) const PNP: &str = "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0";

/// The start of an item document, on one line, up to the content of its
/// body.
pub(crate) const BEFORE_BODY: &str = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xi="http://www.w3.org/2001/XInclude" identifier="i" title="t" time-dependent="false"><qti-item-body>"#;

/// The kind of each interaction that `description` lists.
pub(crate) fn kinds(description: &Description) -> Vec<InteractionKind> {
    description
        .interactions
        .iter()
        .map(|interaction| interaction.kind)
        .collect()
}

/// How long one run of `xmllint` may take before the test stops it and
/// fails.
const XMLLINT_DEADLINE: Duration = Duration::from_secs(120);

/// A document's path relative to the repository root, read as text.
pub(crate) fn document(relative: &str) -> String {
    let path = repository().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The paths, relative to the repository root and sorted, of the XML
/// documents under the directory `relative`, at any depth.
pub(crate) fn documents_under(relative: &str) -> Vec<String> {
    let mut directories = vec![repository().join(relative)];
    let mut documents = Vec::new();
    while let Some(directory) = directories.pop() {
        let entries = fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        for entry in entries {
            let path = entry.expect("the directory lists its entries").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "xml") {
                let path = path
                    .strip_prefix(repository())
                    .expect("the path is in the repository");
                documents.push(path.to_string_lossy().into_owned());
            }
        }
    }
    documents.sort();
    documents
}

/// The diagnostics of `read`, a reading that must fail, as [`located`]
/// gives them.
pub(crate) fn diagnostics<T>(read: Result<T, DocumentError>) -> Vec<String> {
    let Err(error) = read else {
        panic!("the document reads, and was to be rejected");
    };
    located(error)
}

/// The diagnostics of `error`, each as its line, its column, and its
/// message: `3:5: span is not allowed here in p`.
pub(crate) fn located(error: DocumentError) -> Vec<String> {
    error
        .into_iter()
        .map(|diagnostic| diagnostic.to_string())
        .collect()
}

/// The PNP document whose root element holds `content`, which begins on
/// its second line.
pub(crate) fn pnp_document(content: &str) -> String {
    format!("<access-for-all-pnp xmlns=\"{PNP}\">\n{content}\n</access-for-all-pnp>")
}

/// The diagnostics of the item that `before_body`, a start of an item
/// document on one line such as [`BEFORE_BODY`], and `body` begin, each as
/// the column in `body` at which it is located and its message. Each must
/// be on the item's one line.
pub(crate) fn body_diagnostics(before_body: &str, body: &str) -> Vec<(usize, String)> {
    let item = format!("{before_body}{body}</qti-item-body></qti-assessment-item>");
    let Err(error) = AssessmentItem::read(&item) else {
        panic!("the item reads, and was to be rejected");
    };
    error
        .into_iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.position().line(), 1, "{diagnostic}");
            (
                diagnostic.position().column() - before_body.len(),
                diagnostic.message().to_owned(),
            )
        })
        .collect()
}

/// The column at which the first occurrence of `text` in `body` starts.
pub(crate) fn column(body: &str, text: &str) -> usize {
    body.find(text)
        .unwrap_or_else(|| panic!("{text} is in the body"))
        + 1
}

/// Runs the model and comparison parts of the round-trip check on `input`
/// with the reader and writer of a model type, and returns the written
/// document for [`validate`].
pub(crate) fn round_trip<T, E>(
    name: &str,
    input: &str,
    read: impl Fn(&str) -> Result<T, E>,
    write: impl Fn(&T) -> String,
) -> String
where
    T: PartialEq + Debug,
    E: std::fmt::Display,
{
    let model = read(input).unwrap_or_else(|error| panic!("{name} does not read:\n{error}"));
    let output = write(&model);
    let reread = read(&output)
        .unwrap_or_else(|error| panic!("{name} does not read once written:\n{error}\n{output}"));
    assert_eq!(model, reread, "{name}: the model changed in a round trip");
    if let Err(difference) = equivalent(input, &output) {
        panic!("{name}: the written XML differs from the input: {difference}\n{output}");
    }
    output
}

/// Validates documents against the QTI 3.0.1 XSD with one run of `xmllint`,
/// offline, panicking with `xmllint`'s report when any is invalid.
pub(crate) fn validate(documents: &[(&str, String)]) {
    validate_against(&qti_xsd(), documents);
}

/// Validates documents against the XSD at `schema`, as [`validate`] does.
pub(crate) fn validate_against(schema: &Path, documents: &[(&str, String)]) {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "provatia-qti-validate-{}-{run}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).expect("the scratch directory is created");
    let paths: Vec<PathBuf> = documents
        .iter()
        .enumerate()
        .map(|(index, (_, document))| {
            let path = directory.join(format!("{index}.xml"));
            fs::write(&path, document).expect("the document is written");
            path
        })
        .collect();
    let xmllint = provatia_service_testing::output_within(
        Command::new("xmllint")
            .args(["--noout", "--nonet", "--schema"])
            .arg(schema)
            .args(&paths)
            .env("XML_CATALOG_FILES", conformance().join("catalog.xml")),
        XMLLINT_DEADLINE,
    )
    .expect("xmllint runs within its deadline; install libxml2's xmllint");
    fs::remove_dir_all(&directory).expect("the scratch directory is removed");
    let names: Vec<&str> = documents.iter().map(|(name, _)| *name).collect();
    assert!(
        xmllint.status.success(),
        "written documents do not validate ({names:?} as 0.xml, 1.xml, ...):\n{}",
        String::from_utf8_lossy(&xmllint.stderr)
    );
}

/// Whether two documents hold the same elements, attributes, attribute
/// values, and text in the same order, by the equivalence of the content
/// model spec: whitespace-only text beside elements in element-only content
/// is not significant.
pub(crate) fn equivalent(expected: &str, actual: &str) -> Result<(), String> {
    compare(&parse(expected), &parse(actual), "")
}

/// The repository's root directory.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn conformance() -> PathBuf {
    repository().join("conformance")
}

/// A file of the sources `conformance/fetch-sources.sh` fetches, by its path
/// below `conformance/sources/`.
pub(crate) fn source(relative: &str) -> PathBuf {
    let path = conformance().join("sources").join(relative);
    assert!(
        path.exists(),
        "{} is missing: run conformance/fetch-sources.sh",
        path.display()
    );
    path
}

fn qti_xsd() -> PathBuf {
    source("purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Name {
    namespace: Option<String>,
    local: String,
}

#[derive(Debug)]
enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug)]
struct Element {
    name: Name,
    attributes: BTreeMap<Name, String>,
    content: Vec<Node>,
}

fn name(namespace: &ResolveResult<'_>, local: &str) -> Name {
    Name {
        namespace: match namespace {
            ResolveResult::Bound(namespace) => Some(namespace.as_ref().to_owned()),
            ResolveResult::Unbound | ResolveResult::Unknown(_) => None,
        },
        local: local.to_owned(),
    }
}

/// Parses a document into elements, attributes other than namespace
/// declarations and the root's `xsi:schemaLocation`, and text, with
/// adjacent text joined. Comments and processing instructions are dropped.
fn parse(document: &str) -> Element {
    let mut reader = NsReader::from_str(document);
    let mut open: Vec<Element> = Vec::new();
    loop {
        let (namespace, event) = reader
            .read_resolved_event()
            .map(|(namespace, event)| (name(&namespace, "").namespace, event))
            .expect("the document is well-formed");
        let element = |reader: &NsReader<&[u8]>,
                       start: &quick_xml::events::BytesStart<'_>,
                       root: bool| Element {
            name: Name {
                namespace: namespace.clone(),
                local: start.local_name().as_ref().to_owned(),
            },
            attributes: start
                .attributes()
                .map(|attribute| attribute.expect("attributes are well-formed"))
                .filter(|attribute| {
                    let key = attribute.key.as_ref();
                    key != "xmlns" && !key.starts_with("xmlns:")
                })
                .filter_map(|attribute| {
                    let (resolved, local) = reader.resolver().resolve_attribute(attribute.key);
                    let attribute_name = name(&resolved, local.as_ref());
                    let value = attribute
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .expect("values are well-formed");
                    let schema_location = attribute_name.namespace.as_deref() == Some(XSI)
                        && attribute_name.local == "schemaLocation";
                    (!(root && schema_location)).then(|| (attribute_name, value.into_owned()))
                })
                .collect(),
            content: Vec::new(),
        };
        let text = match event {
            Event::Start(start) => {
                let started = element(&reader, &start, open.is_empty());
                open.push(started);
                continue;
            }
            Event::Empty(start) => {
                let empty = element(&reader, &start, open.is_empty());
                match open.last_mut() {
                    Some(parent) => parent.content.push(Node::Element(empty)),
                    None => return empty,
                }
                continue;
            }
            Event::End(_) => {
                let closed = open.pop().expect("tags are balanced");
                match open.last_mut() {
                    Some(parent) => parent.content.push(Node::Element(closed)),
                    None => return closed,
                }
                continue;
            }
            Event::Text(text) => text.xml10_content().into_owned(),
            Event::CData(text) => text.xml10_content().into_owned(),
            Event::GeneralRef(reference) => {
                if reference.is_char_ref() {
                    reference
                        .resolve_char_ref()
                        .expect("character references are valid")
                        .expect("references name a character")
                        .to_string()
                } else {
                    resolve_predefined_entity(&reference.xml10_content())
                        .expect("entities are predefined")
                        .to_owned()
                }
            }
            Event::Eof => panic!("the document ends before its root element closes"),
            _ => continue,
        };
        if let Some(parent) = open.last_mut() {
            if let Some(Node::Text(previous)) = parent.content.last_mut() {
                previous.push_str(&text);
            } else {
                parent.content.push(Node::Text(text));
            }
        }
    }
}

/// The local names of the elements whose declared type has mixed content.
fn mixed_elements() -> &'static HashSet<String> {
    static MIXED: OnceLock<HashSet<String>> = OnceLock::new();
    MIXED.get_or_init(|| {
        let schema = parse(&fs::read_to_string(qti_xsd()).expect("the QTI XSD reads"));
        let mut named_types = HashMap::new();
        for node in &schema.content {
            if let Node::Element(child) = node
                && child.name.local == "complexType"
                && let Some(type_name) = attribute(child, "name")
            {
                named_types.insert(type_name, has_mixed_content(child));
            }
        }
        let mut mixed = HashSet::new();
        let mut pending: Vec<&Element> = vec![&schema];
        while let Some(element) = pending.pop() {
            if element.name.local == "element"
                && let Some(element_name) = attribute(element, "name")
            {
                let inline = element.content.iter().find_map(|node| match node {
                    Node::Element(child) if child.name.local == "complexType" => {
                        Some(has_mixed_content(child))
                    }
                    _ => None,
                });
                let declared = attribute(element, "type")
                    .and_then(|type_name| named_types.get(&type_name).copied());
                if inline.or(declared) == Some(true) {
                    mixed.insert(element_name);
                }
            }
            pending.extend(element.content.iter().filter_map(|node| match node {
                Node::Element(child) => Some(child),
                Node::Text(_) => None,
            }));
        }
        mixed
    })
}

/// The value of the attribute `local` of a schema element.
fn attribute(element: &Element, local: &str) -> Option<String> {
    element
        .attributes
        .iter()
        .find(|(name, _)| name.local == local)
        .map(|(_, value)| value.clone())
}

/// Whether a `complexType` declares mixed content, itself or in its
/// `complexContent`.
fn has_mixed_content(complex_type: &Element) -> bool {
    let mixed = |element: &Element| attribute(element, "mixed").as_deref() == Some("true");
    mixed(complex_type)
        || complex_type.content.iter().any(|node| match node {
            Node::Element(child) => child.name.local == "complexContent" && mixed(child),
            Node::Text(_) => false,
        })
}

fn significant(element: &Element) -> Vec<&Node> {
    let mixed = mixed_elements().contains(&element.name.local);
    let has_elements = element
        .content
        .iter()
        .any(|node| matches!(node, Node::Element(_)));
    element
        .content
        .iter()
        .filter(|node| {
            mixed || !has_elements || !matches!(node, Node::Text(text) if is_whitespace(text))
        })
        .collect()
}

/// Whether `text` is XML whitespace only: space, tab, carriage return, and
/// line feed.
fn is_whitespace(text: &str) -> bool {
    text.chars()
        .all(|character| matches!(character, ' ' | '\t' | '\r' | '\n'))
}

fn compare(expected: &Element, actual: &Element, path: &str) -> Result<(), String> {
    let path = format!("{path}/{}", expected.name.local);
    if expected.name != actual.name {
        return Err(format!(
            "{path}: expected element {:?}, found {:?}",
            expected.name, actual.name
        ));
    }
    if expected.attributes != actual.attributes {
        return Err(format!(
            "{path}: expected attributes {:?}, found {:?}",
            expected.attributes, actual.attributes
        ));
    }
    let (expected_content, actual_content) = (significant(expected), significant(actual));
    if expected_content.len() != actual_content.len() {
        return Err(format!(
            "{path}: expected {} content nodes, found {}",
            expected_content.len(),
            actual_content.len()
        ));
    }
    for (expected_node, actual_node) in expected_content.into_iter().zip(actual_content) {
        match (expected_node, actual_node) {
            (Node::Element(expected_child), Node::Element(actual_child)) => {
                compare(expected_child, actual_child, &path)?;
            }
            (Node::Text(expected_text), Node::Text(actual_text))
                if expected_text == actual_text => {}
            (expected_node, actual_node) => {
                return Err(format!(
                    "{path}: expected {expected_node:?}, found {actual_node:?}"
                ));
            }
        }
    }
    Ok(())
}
