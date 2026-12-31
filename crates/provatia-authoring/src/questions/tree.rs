//! The elements a document of a question is built from and read back by,
//! in the names QTI gives them, and what of one document another lacks.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::iter;

use provatia_qti::{
    AssetHref, DocumentError, StandardTemplate, as_seen, case_folded, parse_boolean, xml,
};
use thiserror::Error;

use super::direction::is_right_to_left;
use super::typed::{TAKES_NUMBER, as_typed, without_stop};
use super::{catalogs, spoken};

/// The namespace of the documents.
pub(super) const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/// An element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Element {
    /// Its name, in the namespace that its attribute `xmlns` declares, or
    /// that of the element around it.
    pub(super) name: String,
    /// Its attributes, namespace declarations included.
    pub(super) attributes: Vec<(String, String)>,
    pub(super) content: Vec<Node>,
}

/// A part of an element's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Node {
    /// An element.
    Element(Element),
    /// Text, white space included.
    Text(String),
}

impl Element {
    /// The element `name`, empty.
    pub(super) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            attributes: Vec::new(),
            content: Vec::new(),
        }
    }

    /// The element with the attribute `name`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a value is mostly made for the call"
    )]
    pub(super) fn with(mut self, name: &str, value: impl ToString) -> Self {
        self.attributes.push((name.to_owned(), value.to_string()));
        self
    }

    /// The element with the attribute `name` where there is a `value`.
    pub(super) fn with_optional(self, name: &str, value: Option<impl ToString>) -> Self {
        match value {
            Some(value) => self.with(name, value),
            None => self,
        }
    }

    /// The element with `child` after its content.
    pub(super) fn child(mut self, child: Self) -> Self {
        self.content.push(Node::Element(child));
        self
    }

    /// The element with `content` after its content.
    pub(super) fn children(mut self, content: impl IntoIterator<Item = Node>) -> Self {
        self.content.extend(content);
        self
    }

    /// The element with `text` after its content.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a value is mostly made for the call"
    )]
    pub(super) fn text(mut self, text: impl ToString) -> Self {
        self.content.push(Node::Text(text.to_string()));
        self
    }

    /// The root element of `document`.
    ///
    /// # Errors
    ///
    /// Returns the diagnostic of a document that is not well-formed.
    pub(super) fn parse(document: &str) -> Result<Self, DocumentError> {
        xml::parse(document).map(|root| Self::of(root, None))
    }

    /// The nodes of `markup`, the content of an element of a document.
    ///
    /// # Errors
    ///
    /// Returns the diagnostic of markup that is not well-formed.
    pub(super) fn parse_content(markup: &str) -> Result<Vec<Node>, DocumentError> {
        let root = Self::parse(&format!("<root xmlns=\"{QTI}\">{markup}</root>"))?;
        Ok(root.content)
    }

    /// The element that `element` holds, inside an element of the namespace
    /// `around`. Each element is written without a prefix, and declares its
    /// namespace where that is not the one around it, as HTML has it.
    fn of(element: xml::Element, around: Option<&str>) -> Self {
        let namespace = element.name.namespace;
        let mut attributes = Vec::new();
        if namespace.as_deref() != around {
            let declared = namespace.as_deref().unwrap_or_default().to_owned();
            attributes.push(("xmlns".to_owned(), declared));
        }
        for attribute in element.attributes {
            let prefix = attribute
                .qualified
                .split_once(':')
                .map(|(prefix, _)| prefix);
            if let (Some(prefix), Some(name)) = (prefix, &attribute.name.namespace)
                && prefix != "xml"
            {
                let declaration = (format!("xmlns:{prefix}"), name.to_string());
                if !attributes.contains(&declaration) {
                    attributes.push(declaration);
                }
            }
            attributes.push((attribute.qualified, attribute.value));
        }
        Self {
            name: element.name.local,
            attributes,
            content: element
                .content
                .into_iter()
                .map(|node| match node {
                    xml::Node::Element(element) => {
                        Node::Element(Self::of(element, namespace.as_deref()))
                    }
                    xml::Node::Text { text, .. } => Node::Text(text),
                })
                .collect(),
        }
    }

    /// The value of its attribute `name`.
    pub(super) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find_map(|(held, value)| (held == name).then_some(value.as_str()))
    }

    /// Its child elements.
    pub(super) fn elements(&self) -> impl Iterator<Item = &Self> {
        self.content.iter().filter_map(Node::element)
    }

    /// Its child elements `name`.
    pub(super) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.elements().filter(move |child| child.name == name)
    }

    /// Its first child element `name`.
    pub(super) fn first(&self, name: &str) -> Option<&Self> {
        self.elements().find(|child| child.name == name)
    }

    /// Its first descendant `name`.
    pub(super) fn find(&self, name: &str) -> Option<&Self> {
        every(&self.content).find(|element| element.name == name)
    }

    /// Its text, and that of its descendants.
    pub(super) fn characters(&self) -> String {
        let texts = self.content.iter().map(|node| match node {
            Node::Text(text) => text.clone(),
            Node::Element(element) => element.characters(),
        });
        texts.collect()
    }
}

impl Node {
    /// The element, if it is one.
    pub(super) fn element(&self) -> Option<&Element> {
        match self {
            Self::Element(element) => Some(element),
            Self::Text(_) => None,
        }
    }

    /// The same, to be changed.
    pub(super) fn element_mut(&mut self) -> Option<&mut Element> {
        match self {
            Self::Element(element) => Some(element),
            Self::Text(_) => None,
        }
    }

    /// Whether it is white space between elements.
    pub(super) fn is_white_space(&self) -> bool {
        matches!(self, Self::Text(text) if text.trim().is_empty())
    }
}

/// Every element of `nodes`, at any depth, in the order of the document.
pub(super) fn every(nodes: &[Node]) -> Box<dyn Iterator<Item = &Element> + '_> {
    let elements = nodes.iter().filter_map(Node::element);
    Box::new(elements.flat_map(|element| iter::once(element).chain(every(&element.content))))
}

/// `nodes` with each element among them, at any depth, replaced by what
/// `replacement` gives for it, if anything.
pub(super) fn replaced(
    nodes: Vec<Node>,
    replacement: &mut dyn FnMut(&Element) -> Option<Element>,
) -> Vec<Node> {
    let replaced = nodes.into_iter().map(|node| match node {
        Node::Text(_) => node,
        Node::Element(mut element) => {
            if let Some(other) = replacement(&element) {
                return Node::Element(other);
            }
            element.content = replaced(element.content, replacement);
            Node::Element(element)
        }
    });
    replaced.collect()
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}", self.name)?;
        for (name, value) in &self.attributes {
            write!(f, " {name}=\"")?;
            escape(value, true, f)?;
            f.write_char('"')?;
        }
        if self.content.is_empty() {
            return f.write_str("/>");
        }
        f.write_char('>')?;
        for node in &self.content {
            node.fmt(f)?;
        }
        write!(f, "</{}>", self.name)
    }
}

impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Element(element) => element.fmt(f),
            Self::Text(text) => escape(text, false, f),
        }
    }
}

/// Writes `text` with what XML would read as markup escaped, and in the
/// value of an `attribute` its quotation marks and the white space that
/// reading would turn into spaces.
fn escape(text: &str, attribute: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for character in text.chars() {
        match character {
            '&' => f.write_str("&amp;")?,
            '<' => f.write_str("&lt;")?,
            '>' => f.write_str("&gt;")?,
            '\r' => f.write_str("&#13;")?,
            '"' if attribute => f.write_str("&quot;")?,
            '\n' if attribute => f.write_str("&#10;")?,
            '\t' if attribute => f.write_str("&#9;")?,
            _ => f.write_char(character)?,
        }
    }
    Ok(())
}

/// What keeps an item from being read as a question: something of it that
/// the question would lose, or something it lacks that every question
/// states.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Obstacle {
    /// The document is no item that `provatia-qti` reads.
    #[error("the document cannot be read: {0}")]
    Unreadable(String),
    /// An outcome with a value of its own, such as a parameter of item
    /// response theory.
    #[error(
        "the item holds the weight {0}, measured for it as candidates were given it, which a change of it would make false"
    )]
    Weight(String),
    /// An element that a question does not hold, or not there.
    #[error("{0} is nothing a question of the assessment platform holds there")]
    Element(String),
    /// An attribute that a question does not hold, or not with that value.
    #[error("{name} of {element} is nothing a question of the assessment platform states so")]
    Attribute {
        /// The element.
        element: String,
        /// The name of its attribute.
        name: String,
    },
    /// The text of an element, where a question holds another.
    #[error("the text of {0} is not that of a question of the assessment platform")]
    Text(String),
    /// An element or attribute that the item lacks.
    #[error("{0} is missing, which a question of the assessment platform states")]
    Missing(String),
    /// More of something than a question states.
    #[error(
        "the {things} are more than {most}, the most that a question of the assessment platform states"
    )]
    TooMany {
        /// What the item has too many of, such as options.
        things: &'static str,
        /// How many of them a question states at most.
        most: usize,
    },
}

impl From<DocumentError> for Obstacle {
    fn from(error: DocumentError) -> Self {
        Self::Unreadable(first_diagnostic(&error))
    }
}

/// What is wrong with a document, by the first diagnostic of `error`, without
/// its position, which counts the characters of what is written around the
/// words of an author.
pub(super) fn first_diagnostic(error: &DocumentError) -> String {
    let first = error.diagnostics().first();
    first.map_or_default(|diagnostic| diagnostic.message().to_owned())
}

/// The attributes that mean the same absent as with the value the XSD gives
/// them where they are, one value on whatever element, and that value.
const DEFAULTS: [(&str, &str); 22] = [
    ("adaptive", "false"),
    ("base", "10"),
    ("case-sensitive", "false"),
    ("default", "false"),
    ("default-value", "0"),
    ("dir", "auto"),
    ("fixed", "false"),
    ("format", "plain"),
    ("loop", "false"),
    ("match-min", "0"),
    ("max-associations", "1"),
    ("max-choices", "1"),
    ("max-plays", "0"),
    ("min-associations", "0"),
    ("min-choices", "0"),
    ("min-plays", "0"),
    ("min-strings", "0"),
    ("normal-minimum", "0"),
    ("orientation", "vertical"),
    ("required", "false"),
    ("show-hide", "show"),
    ("shuffle", "false"),
];

/// The attributes by which a tool signs what it wrote, and those that say
/// where the schema is. A question that is changed here is written by the
/// assessment platform.
const SIGNATURE: [&str; 4] = [
    "tool-name",
    "tool-version",
    "xmlns:xsi",
    "xsi:schemaLocation",
];

/// What names a file in the place of a reference: the name that `renamed` has
/// for it, or itself.
pub(super) fn renamed(
    renamed: &BTreeMap<String, String>,
) -> impl FnMut(AssetHref<'_>) -> String + '_ {
    |file| {
        let name = renamed.get(file.href).map_or(file.href, String::as_str);
        name.to_owned()
    }
}

/// The document of the root `element` as `read` gives it back, or as it is
/// where `read` finds it not valid.
pub(super) fn written(
    element: &Element,
    read: impl Fn(&str) -> Result<String, DocumentError>,
) -> String {
    let document = element.to_string();
    read(&document).unwrap_or(document)
}

/// What was `read` from the document `held`, unless something of it is
/// `exceeded`, or the document `written` of it lacks something of that one.
pub(super) fn unless_lost<T>(
    read: T,
    exceeded: Vec<Obstacle>,
    held: &Element,
    written: &str,
) -> Result<T, Vec<Obstacle>> {
    let written = Element::parse(written).map_err(|error| vec![error.into()])?;
    let found = [exceeded, obstacles(held, &written)].concat();
    if found.is_empty() {
        Ok(read)
    } else {
        Err(found)
    }
}

/// What of the item `held` the item `written`, of the question read from
/// it, does not hold, and what it holds beside it, each once.
///
/// `platform/questions` lists what makes no difference, under "Documents
/// that say the same", "What an item need not state", and "Field for a number
/// with decimals".
fn obstacles(held: &Element, written: &Element) -> Vec<Obstacle> {
    let [mut held, mut written] = [held, written].map(Element::clone);
    for item in [&mut held, &mut written] {
        simplify(item);
        sort_unordered(item);
        direct(item);
    }
    let mut found = Vec::new();
    compare(&held, &written, &mut found);
    found
}

/// Puts the responses that `item` declares, the entries of the mapping of
/// each, the right values of one without an order, the catalogs, and the
/// cards of each, in one order.
fn sort_unordered(item: &mut Element) {
    let is_response = |node: &Node| {
        let element = node.element();
        element.is_some_and(|element| element.name == "qti-response-declaration")
    };
    let mut responses: Vec<_> = item
        .content
        .extract_if(.., |node| is_response(node))
        .collect();
    responses.sort_by_cached_key(|node| {
        let identifier = node
            .element()
            .and_then(|element| element.attribute("identifier"));
        identifier.map(ToOwned::to_owned)
    });
    item.content.splice(..0, responses);
    let sort = |element: &mut Element| {
        element.content.retain(|node| !node.is_white_space());
        element.content.sort_by_cached_key(ToString::to_string);
    };
    for node in &mut item.content {
        let Node::Element(declaration) = node else {
            continue;
        };
        if declaration.name == catalogs::INFO {
            for catalog in &mut declaration.content {
                if let Node::Element(catalog) = catalog {
                    sort(catalog);
                }
            }
            sort(declaration);
            continue;
        }
        let is_unordered = declaration.name == "qti-response-declaration"
            && declaration.attribute("cardinality") == Some("multiple");
        for node in &mut declaration.content {
            if let Node::Element(part) = node
                && (part.name == "qti-mapping"
                    || (is_unordered && part.name == "qti-correct-response"))
            {
                sort(part);
            }
        }
    }
}

/// Leaves out of `element`, at any depth, what says nothing: a paragraph
/// without attributes around all words of a prompt, an entry of a mapping
/// that gives what a value without one does, or another way to type the key
/// of one before it, and the bound of a statement or a column that nothing
/// can reach.
fn simplify(element: &mut Element) {
    match element.name.as_str() {
        "qti-prompt" => {
            let mut nodes = element.content.iter().filter(|node| !node.is_white_space());
            let only = nodes.next().filter(|_| nodes.next().is_none());
            if let Some(Node::Element(paragraph)) = only
                && paragraph.name == "p"
                && paragraph.attributes.is_empty()
            {
                element.content = paragraph.content.clone();
            }
            return;
        }
        "qti-response-declaration" if element.attribute("base-type") == Some("string") => {
            let parts = element.content.iter_mut().filter_map(Node::element_mut);
            let entries = parts.flat_map(|part| &mut part.content);
            let attributes = entries
                .filter_map(Node::element_mut)
                .flat_map(|entry| &mut entry.attributes);
            for (_, key) in attributes.filter(|(name, _)| name == "map-key") {
                *key = case_folded(without_stop(&as_typed(key)));
            }
        }
        "qti-mapping" => {
            let default = element.attribute("default-value").unwrap_or("0").to_owned();
            let mut entries = BTreeSet::new();
            element.content.retain(|node| {
                let entry = node.element();
                let points = entry.and_then(|entry| entry.attribute("mapped-value"));
                !points.is_some_and(|points| same_value(points, &default))
                    && entries.insert(node.to_string())
            });
        }
        "qti-match-interaction" => {
            let sets = element.content.iter_mut().filter_map(Node::element_mut);
            let mut sets = sets.filter(|set| set.name == "qti-simple-match-set");
            if let (Some(statements), Some(columns)) = (sets.next(), sets.next()) {
                let [taken, takers] = [&*statements, &*columns].map(|set| set.elements().count());
                for (set, others) in [(statements, takers), (columns, taken)] {
                    set.content
                        .iter_mut()
                        .filter_map(Node::element_mut)
                        .for_each(|choice| unbind(choice, others));
                }
            }
        }
        _ => {}
    }
    let children = element.content.iter_mut().filter_map(Node::element_mut);
    children.for_each(simplify);
}

/// States on the body of `item` the direction in which the language of the
/// item is written, where the body states none.
fn direct(item: &mut Element) {
    let language = item.attribute("xml:lang").and_then(|tag| tag.parse().ok());
    let direction = match language {
        Some(language) if is_right_to_left(&language) => "rtl",
        _ => "ltr",
    };
    let parts = item.content.iter_mut().filter_map(Node::element_mut);
    for body in parts.filter(|part| part.name.ends_with("-body")) {
        match body.attributes.iter_mut().find(|(name, _)| name == "dir") {
            Some((_, stated)) if stated == "auto" => direction.clone_into(stated),
            Some(_) => {}
            None => body
                .attributes
                .push(("dir".to_owned(), direction.to_owned())),
        }
    }
}

/// Lets `choice` be matched as often as may be where its bound is not below
/// the number of `others` it may be matched with.
fn unbind(choice: &mut Element, others: usize) {
    for (name, value) in &mut choice.attributes {
        let most = value.trim().parse::<usize>();
        if name == "match-max" && most.is_ok_and(|most| most >= others) {
            "0".clone_into(value);
        }
    }
}

/// Adds `obstacle` to `found` unless it is there.
pub(super) fn add(obstacle: Obstacle, found: &mut Vec<Obstacle>) {
    if !found.contains(&obstacle) {
        found.push(obstacle);
    }
}

/// Adds to `found` what differs in `held` and `written`, two elements of
/// one name.
fn compare(held: &Element, written: &Element, found: &mut Vec<Obstacle>) {
    compare_attributes(held, written, found);
    let (held_nodes, written_nodes) = (significant(held), significant(written));
    let mut rest = written_nodes.as_slice();
    for node in held_nodes {
        // What of the written element comes before the node's counterpart
        // stands in the way itself.
        match rest.iter().position(|other| counterparts(node, other)) {
            Some(position) => {
                for skipped in &rest[..position] {
                    missing(skipped, written, found);
                }
                if let (Node::Element(held), Node::Element(written)) = (node, rest[position]) {
                    compare(held, written, found);
                } else if !same_text(held, node, rest[position]) {
                    add(Obstacle::Text(held.name.clone()), found);
                }
                rest = &rest[position + 1..];
            }
            None => add(
                match node {
                    Node::Element(element) if is_weight(element) => Obstacle::Weight(
                        element
                            .attribute("identifier")
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                    Node::Element(element) => Obstacle::Element(label(element)),
                    Node::Text(_) => Obstacle::Text(held.name.clone()),
                },
                found,
            ),
        }
    }
    for node in rest {
        missing(node, written, found);
    }
}

/// Whether `element` declares an outcome that is a number stated for the
/// item, not the score of a candidate.
fn is_weight(element: &Element) -> bool {
    element.name == "qti-outcome-declaration"
        && matches!(element.attribute("base-type"), Some("float" | "integer"))
        && element.first("qti-default-value").is_some()
}

/// Whether two URLs name one template of QTI.
fn same_template(value: &str, other: &str) -> bool {
    let template = StandardTemplate::from_uri(value);
    template.is_some() && template == StandardTemplate::from_uri(other)
}

/// Whether two lists of classes hold the same ones.
fn same_set(value: &str, other: &str) -> bool {
    let [value, other] =
        [value, other].map(|classes| classes.split_whitespace().collect::<BTreeSet<_>>());
    value == other
}

/// How an obstacle names `element`: by its name, and a declaration by what
/// it declares as well.
pub(super) fn label(element: &Element) -> String {
    match element.attribute("identifier") {
        Some(identifier) if element.name.ends_with("-declaration") => {
            format!("{} {identifier}", element.name)
        }
        _ => element.name.clone(),
    }
}

/// Adds `node` of the element `parent`, which the item lacks, to `found`.
fn missing(node: &Node, parent: &Element, found: &mut Vec<Obstacle>) {
    let obstacle = match node {
        Node::Element(element) => Obstacle::Missing(label(element)),
        Node::Text(_) => Obstacle::Text(parent.name.clone()),
    };
    add(obstacle, found);
}

/// Adds to `found` the attributes in which `held` and `written` differ.
fn compare_attributes(held: &Element, written: &Element, found: &mut Vec<Obstacle>) {
    let default = |name: &str| {
        DEFAULTS
            .iter()
            .find(|(attribute, _)| *attribute == name)
            .map(|(_, value)| *value)
    };
    for (name, value) in &held.attributes {
        if SIGNATURE.contains(&name.as_str()) {
            continue;
        }
        let other = written.attribute(name).or_else(|| default(name));
        let is_same = |other| {
            same_value(value, other)
                || (name == "class" && same_set(value, other))
                || (name == "template" && same_template(value, other))
                || (name == "primary-path" && spoken::is_module(value) && spoken::is_module(other))
        };
        if !other.is_some_and(is_same) {
            let element = held.name.clone();
            let name = name.clone();
            add(Obstacle::Attribute { element, name }, found);
        }
    }
    for (name, value) in &written.attributes {
        if held.attribute(name).is_some()
            || default(name).is_some_and(|default| same_value(value, default))
            || (held.name == "qti-outcome-declaration" && name == "normal-maximum")
            // The patterns that score its response say the same.
            || name == TAKES_NUMBER.0
        {
            continue;
        }
        add(Obstacle::Missing(format!("{name} of {}", held.name)), found);
    }
}

/// The content of `element` but white space and a default that says no more
/// than its absence: an outcome that is a number is 0 until it is set.
fn significant(element: &Element) -> Vec<&Node> {
    let is_number = element.name == "qti-outcome-declaration"
        && matches!(element.attribute("base-type"), Some("float" | "integer"));
    element
        .content
        .iter()
        .filter(|node| !node.is_white_space())
        .filter(|node| {
            !(is_number
                && node.element().is_some_and(|child| {
                    child.name == "qti-default-value" && same_value(child.characters().trim(), "0")
                }))
        })
        .collect()
}

/// Whether `held` and `written` are the same part of two documents: two
/// texts, or two elements of one name that declare the same thing.
fn counterparts(held: &Node, written: &Node) -> bool {
    match (held, written) {
        (Node::Text(_), Node::Text(_)) => true,
        (Node::Element(held), Node::Element(written)) => {
            held.name == written.name
                && (!held.name.ends_with("-declaration")
                    || held.attribute("identifier") == written.attribute("identifier"))
        }
        _ => false,
    }
}

/// Whether the texts `held` and `written` of the element `parent` say the
/// same: but for the length of white space and that at the ends of the
/// element, or as numbers where the element holds one.
fn same_text(parent: &Element, held: &Node, written: &Node) -> bool {
    let (Node::Text(held), Node::Text(written)) = (held, written) else {
        return false;
    };
    let is_number = matches!(parent.attribute("base-type"), Some("float" | "integer"));
    let apart = |text: &str| {
        (
            text.starts_with(char::is_whitespace),
            text.ends_with(char::is_whitespace),
        )
    };
    let is_alone = parent.content.len() == 1;
    (as_seen(held) == as_seen(written) && (is_alone || apart(held) == apart(written)))
        || (is_number && same_value(held.trim(), written.trim()))
}

/// Whether two values of an attribute say the same, as numbers and truth
/// values may be written in several ways.
fn same_value(one: &str, other: &str) -> bool {
    if one == other {
        return true;
    }
    let number = |text: &str| {
        // A word such as "infinity" is no number that a document writes.
        let digits = text.trim_start_matches(['+', '-', '.']);
        let starts_with_digit = digits.starts_with(|first: char| first.is_ascii_digit());
        text.parse::<f64>().ok().filter(|_| starts_with_digit)
    };
    match (number(one), number(other)) {
        (Some(one), Some(other)) => one.partial_cmp(&other) == Some(Ordering::Equal),
        _ => parse_boolean(one).is_some_and(|one| parse_boolean(other) == Some(one)),
    }
}
