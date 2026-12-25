//! The reading framework: each model type reads itself from an element,
//! reporting every violation it finds to a shared [`Reporter`] and yielding
//! [`Reported`] when it cannot be built, so that one pass reports all of
//! them.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::capped_list::CappedList;
use crate::diagnostics::{Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, Position, excerpt};
use crate::simple_types::ExtensionAttribute;
use crate::validate::element_ids::{self, ElementIds, IdType};
use crate::validate::extension_naming;
use crate::validate::unsafe_markup::{self, Reading};
use crate::xml::{self, Attribute, Element, Name, Node, QTI, XML, XSI};

/// The thing read violates the binding, and every violation has been
/// reported.
#[derive(Clone, Copy)]
pub(crate) struct Reported;

/// The result of reading: the value, or [`Reported`].
pub(crate) type Read<T> = Result<T, Reported>;

/// Collects the diagnostics of one document, and, when recording, which
/// elements and attributes the model read. Diagnostics are found out of
/// document order, as validation follows reading, so it keeps the
/// [`MAX_DIAGNOSTICS_REPORTED`] earliest in the document and counts the
/// others.
pub(crate) struct Reporter {
    /// The earliest diagnostics found, the latest of them on top.
    earliest: BinaryHeap<Found>,
    /// The number of diagnostics found later in the document than those
    /// kept.
    omitted: usize,
    /// The number of diagnostics found, which orders those at one position
    /// as they were found.
    found: usize,
    /// The position of the document's root element, the one element that
    /// may carry `xsi:schemaLocation`.
    root: Position,
    /// The attributes of type `ID`, `IDREF`, and `IDREFS` read.
    ids: ElementIds,
    /// When recording, each element read, by the position of its start tag,
    /// with whether each of its attributes was read into the model.
    record: Option<HashMap<Position, Vec<bool>>>,
}

impl Reporter {
    fn new(root: &Element) -> Self {
        Self {
            earliest: BinaryHeap::new(),
            omitted: 0,
            found: 0,
            root: root.position,
            ids: ElementIds::default(),
            record: None,
        }
    }

    /// A reporter for the document whose root element is `root` that also
    /// records each element read and which of its attributes were read into
    /// the model.
    pub(crate) fn recording(root: &Element) -> Self {
        Self {
            record: Some(HashMap::new()),
            ..Self::new(root)
        }
    }

    /// What a recording reporter recorded: each element read, by the
    /// position of its start tag, with whether each of its attributes was
    /// read into the model.
    pub(crate) fn into_record(self) -> HashMap<Position, Vec<bool>> {
        self.record.unwrap_or_default()
    }

    /// Records a violation at `position`.
    pub(crate) fn report(&mut self, position: Position, message: impl Into<String>) {
        self.add(Diagnostic::new(position, message));
    }

    /// Records a violation that prevents the thing read from being built.
    pub(crate) fn reject<T>(&mut self, position: Position, message: impl Into<String>) -> Read<T> {
        self.report(position, message);
        Err(Reported)
    }

    /// Records a diagnostic found by another layer.
    pub(crate) fn add(&mut self, diagnostic: Diagnostic) {
        let found = Found {
            order: (diagnostic.position(), self.found),
            diagnostic,
        };
        self.found += 1;
        self.earliest.push(found);
        if self.earliest.len() > MAX_DIAGNOSTICS_REPORTED {
            self.earliest.pop();
            self.omitted += 1;
        }
    }

    /// Records `attribute` of `element`, whose schema gives it `id_type`.
    pub(crate) fn record_id(&mut self, id_type: IdType, element: &Element, attribute: &Attribute) {
        self.ids.record(id_type, element, attribute);
    }

    /// Leaves the references recorded to who knows the document that will
    /// hold what was read, and the IDs they may name.
    pub(crate) fn leave_references(&mut self) {
        self.ids.leave_references();
    }

    /// Reports each ID recorded that repeats another, and each reference
    /// recorded that names no ID.
    fn check_ids(&mut self) {
        let ids = std::mem::take(&mut self.ids);
        ids.check(|diagnostic| self.add(diagnostic));
    }

    /// Whether no diagnostic has been recorded.
    pub(crate) fn is_empty(&self) -> bool {
        self.earliest.is_empty()
    }

    /// The error of the diagnostics recorded.
    fn into_error(self) -> DocumentError {
        let mut diagnostics = CappedList::new(MAX_DIAGNOSTICS_REPORTED);
        for found in self.earliest.into_sorted_vec() {
            diagnostics.push(found.diagnostic);
        }
        diagnostics.add_omitted(self.omitted);
        DocumentError::new(diagnostics)
    }

    /// Records, when recording, that `element` was read, with `taken`
    /// telling which of its attributes were read into the model.
    fn record_read(&mut self, element: &Element, taken: &[bool]) {
        if let Some(record) = &mut self.record {
            record.insert(element.position, taken.to_vec());
        }
    }
}

/// A value read from the text of an attribute or of a simple element.
pub(crate) trait FromText: Sized {
    /// What a valid text looks like, completing "expected ...".
    const EXPECTED: &'static str;

    fn from_text(text: &str) -> Option<Self>;
}

/// The maximum number of characters of the title of a document or a section.
/// A list of content holds the titles of as many documents as it shows.
const MAX_TITLE_CHARACTERS: usize = 1_024;

/// The attributes of one element, each to be taken at most once. What is
/// left is either reported as undeclared or kept as extension attributes,
/// as the element's declaration permits.
///
/// Every model type ends reading its element with [`Attributes::finish`] or
/// [`Attributes::finish_with_extensions`], so a recording [`Reporter`]
/// learns from them which elements and attributes the model reads.
pub(crate) struct Attributes<'e> {
    element: &'e Element,
    taken: Vec<bool>,
}

impl<'e> Attributes<'e> {
    pub(crate) fn new(element: &'e Element) -> Self {
        Self {
            element,
            taken: vec![false; element.attributes.len()],
        }
    }

    /// The element whose attributes these are.
    pub(crate) fn element(&self) -> &'e Element {
        self.element
    }

    /// An optional unqualified attribute.
    pub(crate) fn optional<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
    ) -> Read<Option<T>> {
        self.optional_in(reporter, None, local)
    }

    /// An optional attribute in the XML namespace, such as `xml:lang`.
    pub(crate) fn optional_xml<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
    ) -> Read<Option<T>> {
        self.optional_in(reporter, Some(XML), local)
    }

    /// A required unqualified attribute; its absence is reported.
    pub(crate) fn required<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
    ) -> Read<T> {
        let value = self.optional(reporter, local)?;
        value.ok_or_else(|| {
            reporter.add(xml::missing_attribute(self.element, local));
            Reported
        })
    }

    /// The required title of a document or a section, of at most
    /// [`MAX_TITLE_CHARACTERS`].
    pub(crate) fn title(&mut self, reporter: &mut Reporter) -> Read<String> {
        let title: String = self.required(reporter, "title")?;
        if xml::has_more_characters_than(&title, MAX_TITLE_CHARACTERS) {
            return reporter.reject(
                self.element.position,
                format!(
                    "the title of {} has more than {MAX_TITLE_CHARACTERS} characters",
                    self.element.qualified
                ),
            );
        }
        Ok(title)
    }

    /// A required attribute in the XML namespace; its absence is reported.
    pub(crate) fn required_xml<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
    ) -> Read<T> {
        let value = self.optional_xml(reporter, local)?;
        value.ok_or_else(|| {
            reporter.add(xml::missing_attribute(
                self.element,
                &format!("xml:{local}"),
            ));
            Reported
        })
    }

    /// Ends reading for an element whose declaration admits no further
    /// attributes: each attribute not taken is reported.
    pub(crate) fn finish(self, reporter: &mut Reporter) {
        self.finish_keeping(reporter, |_| false, Reading::Declared);
    }

    /// Ends reading for an element whose declaration admits any further
    /// attribute: those not taken are kept, except those
    /// [`extension_naming`] or [`unsafe_markup`] rejects, which are reported
    /// instead.
    pub(crate) fn finish_with_extensions(self, reporter: &mut Reporter) -> Vec<ExtensionAttribute> {
        self.finish_keeping(reporter, |_| true, Reading::Declared)
    }

    /// Ends reading for an element of content kept as written, which the
    /// model does not read against its declaration: every attribute is
    /// kept, as [`Attributes::finish_with_extensions`] keeps an extension,
    /// except that [`unsafe_markup`] rejects a `data` URL too, and
    /// [`extension_naming`] does not apply, since the model cannot tell the
    /// attributes the XSD declares on the element from the others.
    pub(crate) fn finish_as_written(self, reporter: &mut Reporter) -> Vec<ExtensionAttribute> {
        self.finish_keeping(reporter, |_| true, Reading::AsWritten)
    }

    /// Ends reading for an element whose declaration admits further
    /// attributes of other namespaces only (`##other`), those of a namespace
    /// other than `own`, the namespace of the schema that declares it: those
    /// not taken that are in such a namespace are kept, as
    /// [`Attributes::finish_with_extensions`] keeps them, and the others are
    /// reported, as [`Attributes::finish`] reports them.
    pub(crate) fn finish_with_namespaced_extensions(
        self,
        reporter: &mut Reporter,
        own: &str,
    ) -> Vec<ExtensionAttribute> {
        self.finish_keeping(reporter, |name| is_outside(name, own), Reading::Declared)
    }

    /// Ends reading: of the attributes not taken, each whose name `kept`
    /// accepts is kept unless [`extension_naming`], for an element read
    /// against its declaration, or [`unsafe_markup`] rejects it, and the rest
    /// are reported. An attribute of the XML Schema instance namespace is
    /// reported wherever it is (interpretation INT-013), except
    /// `xsi:schemaLocation` on the root element, which addresses a validator
    /// and is dropped.
    fn finish_keeping(
        self,
        reporter: &mut Reporter,
        kept: impl Fn(&Name) -> bool,
        reading: Reading,
    ) -> Vec<ExtensionAttribute> {
        reporter.record_read(self.element, &self.taken);
        let mut extensions = Vec::new();
        let attributes = self.element.attributes.iter().zip(self.taken);
        for (index, (attribute, taken)) in attributes.enumerate() {
            if taken {
                continue;
            }
            // The rules number an element's attributes from 1.
            let naming = (reading == Reading::Declared)
                .then(|| extension_naming::rejection(self.element, attribute, index + 1))
                .flatten();
            let schema_instance = attribute.name.namespace.as_deref() == Some(XSI);
            if schema_instance {
                match naming {
                    Some(diagnostic) => reporter.add(diagnostic),
                    None if attribute.name.local == "schemaLocation"
                        && self.element.position == reporter.root => {}
                    None => report_undeclared(reporter, self.element, attribute),
                }
                continue;
            }
            if !kept(&attribute.name) {
                report_undeclared(reporter, self.element, attribute);
                continue;
            }
            let unsafe_markup = unsafe_markup::rejection(self.element, attribute, reading);
            if unsafe_markup.is_none() && naming.is_none() {
                extensions.push(ExtensionAttribute {
                    namespace: attribute.name.namespace.clone(),
                    name: attribute.name.local.clone(),
                    value: attribute.value.clone(),
                });
            }
            for diagnostic in unsafe_markup.into_iter().chain(naming) {
                reporter.add(diagnostic);
            }
        }
        extensions
    }

    fn optional_in<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        namespace: Option<&str>,
        local: &str,
    ) -> Read<Option<T>> {
        match self.take(namespace, local) {
            None => Ok(None),
            Some(attribute) => {
                let what = format!(
                    "attribute {} of {}",
                    attribute.qualified, self.element.qualified
                );
                let value = parse_text(reporter, attribute.position, &what, &attribute.value)?;
                if let Some(id_type) = element_ids::qti_type(self.element, attribute) {
                    reporter.record_id(id_type, self.element, attribute);
                }
                Ok(Some(value))
            }
        }
    }

    fn take(&mut self, namespace: Option<&str>, local: &str) -> Option<&'e Attribute> {
        let index = self
            .element
            .attributes
            .iter()
            .position(|attribute| attribute.name.is(namespace, local))?;
        self.taken[index] = true;
        Some(&self.element.attributes[index])
    }
}

/// The child elements of an element whose content is elements only, matched
/// in order against its content model.
pub(crate) struct Children<'e> {
    parent: &'e Element,
    elements: Vec<&'e Element>,
    next: usize,
}

impl<'e> Children<'e> {
    /// Takes the content of `parent`, reporting any text other than
    /// whitespace, which this content model does not allow.
    pub(crate) fn new(reporter: &mut Reporter, parent: &'e Element) -> Self {
        let mut elements = Vec::new();
        for node in &parent.content {
            match node {
                Node::Element(element) => elements.push(element),
                Node::Text { text, position } if !text.chars().all(xml::is_whitespace) => reporter
                    .report(
                        *position,
                        format!("{} does not allow text content", parent.qualified),
                    ),
                Node::Text { .. } => {}
            }
        }
        Self {
            parent,
            elements,
            next: 0,
        }
    }

    /// The next child, if it is the QTI element named `local`.
    pub(crate) fn optional(&mut self, local: &str) -> Option<&'e Element> {
        self.next_if(|name| name.is(Some(QTI), local))
    }

    /// The next child, read with `read`, where the content model requires
    /// the QTI element named `local`: its absence is reported.
    pub(crate) fn required<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<T> {
        match self.optional(local) {
            Some(child) => read(reporter, child),
            None => reporter.reject(
                self.parent.position,
                format!(
                    "{} lacks the required element {local}",
                    self.parent.qualified
                ),
            ),
        }
    }

    /// The next child, read with `read`, where the content model admits
    /// the QTI element named `local` once or not at all.
    pub(crate) fn read_optional<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<Option<T>> {
        self.optional(local)
            .map(|child| read(reporter, child))
            .transpose()
    }

    /// The consecutive children that are the QTI element named `local`.
    pub(crate) fn repeated(&mut self, local: &str) -> Vec<&'e Element> {
        std::iter::from_fn(|| self.optional(local)).collect()
    }

    /// The consecutive children that are the QTI element named `local`, each
    /// read with `read`.
    pub(crate) fn each<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<Vec<T>> {
        let read: Vec<Read<T>> = self
            .repeated(local)
            .into_iter()
            .map(|child| read(reporter, child))
            .collect();
        all(read)
    }

    /// The consecutive children that are the QTI element named `local`, each
    /// read with `read`, where the content model requires at least one: its
    /// absence is reported.
    pub(crate) fn at_least_one<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<Vec<T>> {
        let read = self.each(reporter, local, read)?;
        if read.is_empty() {
            return reporter.reject(
                self.parent.position,
                format!("{} needs at least one {local}", self.parent.qualified),
            );
        }
        Ok(read)
    }

    /// The next child, if its name satisfies `accepts`.
    pub(crate) fn next_if(&mut self, accepts: impl Fn(&Name) -> bool) -> Option<&'e Element> {
        let element = *self.elements.get(self.next)?;
        accepts(&element.name).then(|| {
            self.next += 1;
            element
        })
    }

    /// The next child with what `read` makes of its name, if `read` makes
    /// something of it.
    pub(crate) fn next_with<T>(
        &mut self,
        read: impl Fn(&Name) -> Option<T>,
    ) -> Option<(&'e Element, T)> {
        let element = *self.elements.get(self.next)?;
        let value = read(&element.name)?;
        self.next += 1;
        Some((element, value))
    }

    /// The next child, whatever it is.
    pub(crate) fn next_element(&mut self) -> Option<&'e Element> {
        self.next_if(|_| true)
    }

    /// Reports every child not matched.
    pub(crate) fn finish(self, reporter: &mut Reporter) {
        for element in &self.elements[self.next..] {
            report_not_allowed(reporter, element, self.parent);
        }
    }
}

/// Reads the text content of a simple element, which must contain no
/// element.
pub(crate) fn text_content(reporter: &mut Reporter, element: &Element) -> String {
    let mut text = String::new();
    for node in &element.content {
        match node {
            Node::Text { text: part, .. } => text.push_str(part),
            Node::Element(child) => reporter.report(
                child.position,
                format!(
                    "{} allows text only, not {}",
                    element.qualified, child.qualified
                ),
            ),
        }
    }
    text
}

/// Reads the text content of an element with a simple type as a value,
/// reporting the element when the text is invalid.
pub(crate) fn text_value<T: FromText>(reporter: &mut Reporter, element: &Element) -> Read<T> {
    let text = text_content(reporter, element);
    parse_text(reporter, element.position, &element.qualified, &text)
}

/// Reads the value of an element with a simple type, which has no
/// attributes.
pub(crate) fn simple_value<T: FromText>(reporter: &mut Reporter, element: &Element) -> Read<T> {
    Attributes::new(element).finish(reporter);
    text_value(reporter, element)
}

/// The local name of `name` when it is in the QTI namespace.
pub(crate) fn qti_local(name: &Name) -> Option<&str> {
    (name.namespace.as_deref() == Some(QTI)).then_some(name.local.as_str())
}

/// Whether `name` is in a namespace other than `own`, as `##other` in the
/// schema of the namespace `own` admits: in some namespace, and not in
/// `own`.
pub(crate) fn is_outside(name: &Name, own: &str) -> bool {
    name.namespace
        .as_deref()
        .is_some_and(|namespace| namespace != own)
}

/// Reports `element` as not allowed where it is, in `parent`.
pub(crate) fn not_allowed<T>(
    reporter: &mut Reporter,
    element: &Element,
    parent: &Element,
) -> Read<T> {
    report_not_allowed(reporter, element, parent);
    Err(Reported)
}

/// Collects the results of reading repeated children, which is reported
/// when any child is. The room a list reserves beyond its items, four for
/// the first, is given back: a table of one cell a row took twice the memory
/// with it.
pub(crate) fn all<T>(read: Vec<Read<T>>) -> Read<Vec<T>> {
    let mut all: Vec<T> = read.into_iter().collect::<Read<_>>()?;
    all.shrink_to_fit();
    Ok(all)
}

/// Reads a document from its tree, `element`, whose root is to be the
/// element `root` in `namespace`, with `read`, then checks the model with
/// `validate` once it has been built.
pub(crate) fn tree<T>(
    element: &Element,
    namespace: &str,
    root: &str,
    read: fn(&mut Reporter, &Element) -> Read<T>,
    validate: impl FnOnce(&mut Reporter, &T, Position),
) -> Result<T, DocumentError> {
    let mut reporter = Reporter::new(element);
    if !element.name.is(Some(namespace), root) {
        reporter.report(
            element.position,
            format!(
                "the root element is {}; expected {root} in the namespace {namespace}",
                element.qualified
            ),
        );
        return Err(reporter.into_error());
    }
    let model = read(&mut reporter, element);
    reporter.check_ids();
    if let Ok(model) = &model {
        validate(&mut reporter, model, element.position);
    }
    match model {
        Ok(model) if reporter.is_empty() => Ok(model),
        _ => Err(reporter.into_error()),
    }
}

/// Reads one value from text, reporting `what` when it is invalid.
pub(crate) fn parse_text<T: FromText>(
    reporter: &mut Reporter,
    position: Position,
    what: &str,
    text: &str,
) -> Read<T> {
    match T::from_text(text) {
        Some(value) => Ok(value),
        None => reporter.reject(
            position,
            format!("{what} is \"{}\"; expected {}", excerpt(text), T::EXPECTED),
        ),
    }
}

/// Reports `element` as not allowed where it is, in `parent`, when reading
/// goes on past it.
pub(crate) fn report_not_allowed(reporter: &mut Reporter, element: &Element, parent: &Element) {
    reporter.report(
        element.position,
        format!(
            "{} is not allowed here in {}",
            element.qualified, parent.qualified
        ),
    );
}

/// Reports `attribute` as one `element` does not allow.
fn report_undeclared(reporter: &mut Reporter, element: &Element, attribute: &Attribute) {
    reporter.report(
        attribute.position,
        format!(
            "{} does not allow the attribute {}",
            element.qualified, attribute.qualified
        ),
    );
}

/// A diagnostic a [`Reporter`] keeps, ordered by its position, then by when
/// it was found.
struct Found {
    order: (Position, usize),
    diagnostic: Diagnostic,
}

impl PartialEq for Found {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order
    }
}

impl Eq for Found {}

impl PartialOrd for Found {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Found {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order.cmp(&other.order)
    }
}
