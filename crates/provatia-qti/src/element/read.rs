//! The reading framework: each model type reads itself from an element, as
//! the statement of [`element`](crate::element) that binds it says,
//! reporting every violation it finds to a shared [`Reporter`] and yielding
//! [`Reported`] when it cannot be built, so that one pass reports all of
//! them.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::iter;

use crate::capped_list::CappedList;
use crate::content_inspection;
use crate::diagnostics::{Diagnostic, DocumentError, MAX_DIAGNOSTICS_REPORTED, Position, excerpt};
use crate::element::extension_naming;
use crate::element::ids::{self, ElementIds, IdType};
use crate::element::unsafe_markup::{self, Reading};
use crate::simple_types::{ExtensionAttribute, FromText};
use crate::xml::{self, Attribute, Element, Name, QTI, XML, XSI};

/// The thing read violates the binding, and every violation has been
/// reported.
#[derive(Clone, Copy, PartialEq, Eq)]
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
    /// The position of each element with an attribute that was reported in
    /// place of being read into the model.
    partly_read: HashSet<Position>,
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
            partly_read: HashSet::new(),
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

    /// Records each of `diagnostics`.
    pub(crate) fn add_all(&mut self, diagnostics: impl Iterator<Item = Diagnostic>) {
        diagnostics.for_each(|diagnostic| self.add(diagnostic));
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

    /// Whether an attribute of the element at `position` was reported in
    /// place of being read, so that what the model lacks of the element, the
    /// document may have under another name.
    pub(crate) fn is_partly_read(&self, position: Position) -> bool {
        self.partly_read.contains(&position)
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

/// The maximum number of characters of the title of a document or a section.
/// A list of content holds the titles of as many documents as it shows.
const MAX_TITLE_CHARACTERS: usize = 1_024;

/// The attributes of one element, each to be taken at most once. What is
/// left is either reported as undeclared or kept as extension attributes,
/// as the element's declaration permits.
///
/// An attribute is named as it is written: unqualified, or in the XML
/// namespace, such as `xml:lang`.
///
/// Every model type ends reading its element with [`Attributes::finish`] or
/// [`Attributes::finish_with_extensions`], so a recording [`Reporter`]
/// learns from them which elements and attributes the model reads. Only the
/// first of them does anything.
pub(crate) struct Attributes<'e> {
    element: &'e Element,
    taken: Vec<bool>,
    finished: bool,
}

impl<'e> Attributes<'e> {
    pub(crate) fn new(element: &'e Element) -> Self {
        Self {
            element,
            taken: vec![false; element.attributes.len()],
            finished: false,
        }
    }

    /// The element whose attributes these are.
    pub(crate) fn element(&self) -> &'e Element {
        self.element
    }

    /// An optional attribute.
    pub(crate) fn optional<T: FromText>(
        &mut self,
        reporter: &mut Reporter,
        name: &str,
    ) -> Read<Option<T>> {
        let Some(attribute) = self.take(name) else {
            return Ok(None);
        };
        let what = format!(
            "attribute {} of {}",
            attribute.qualified, self.element.qualified
        );
        let value = parse_text(reporter, attribute.position, &what, &attribute.value)?;
        if let Some(id_type) = ids::qti_type(self.element, attribute) {
            reporter.record_id(id_type, self.element, attribute);
        }
        Ok(Some(value))
    }

    /// A required attribute; its absence is reported.
    pub(crate) fn required<T: FromText>(&mut self, reporter: &mut Reporter, name: &str) -> Read<T> {
        let value = self.optional(reporter, name)?;
        value.ok_or_else(|| {
            reporter.add(xml::missing_attribute(self.element, name));
            Reported
        })
    }

    /// The required title of a document or a section, of at most
    /// [`MAX_TITLE_CHARACTERS`].
    pub(crate) fn document_title(&mut self, reporter: &mut Reporter) -> Read<String> {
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

    /// Ends reading for an element whose declaration admits no further
    /// attributes: each attribute not taken is reported.
    pub(crate) fn finish(&mut self, reporter: &mut Reporter) {
        self.finish_keeping(reporter, |_| false, Reading::Declared);
    }

    /// Ends reading for an element whose declaration admits any further
    /// attribute: those not taken are kept, except those
    /// [`extension_naming`] or [`unsafe_markup`] rejects, which are reported
    /// instead.
    pub(crate) fn finish_with_extensions(
        &mut self,
        reporter: &mut Reporter,
    ) -> Vec<ExtensionAttribute> {
        self.finish_keeping(reporter, |_| true, Reading::Declared)
    }

    /// Ends reading for an element of content kept as written, which the
    /// model does not read against its declaration: every attribute is
    /// kept, as [`Attributes::finish_with_extensions`] keeps an extension,
    /// except that [`unsafe_markup`] rejects a `data` URL too, and
    /// [`extension_naming`] does not apply, since the model cannot tell the
    /// attributes the XSD declares on the element from the others.
    pub(crate) fn finish_as_written(&mut self, reporter: &mut Reporter) -> Vec<ExtensionAttribute> {
        self.finish_keeping(reporter, |_| true, Reading::AsWritten)
    }

    /// Ends reading for an element whose declaration admits further
    /// attributes of other namespaces only (`##other`), those of a namespace
    /// other than `own`, the namespace of the schema that declares it: those
    /// not taken that are in such a namespace are kept, as
    /// [`Attributes::finish_with_extensions`] keeps them, and the others are
    /// reported, as [`Attributes::finish`] reports them.
    pub(crate) fn finish_with_namespaced_extensions(
        &mut self,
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
        &mut self,
        reporter: &mut Reporter,
        kept: impl Fn(&Name) -> bool,
        reading: Reading,
    ) -> Vec<ExtensionAttribute> {
        let mut extensions = Vec::new();
        if std::mem::replace(&mut self.finished, true) {
            return extensions;
        }
        reporter.record_read(self.element, &self.taken);
        let found = reporter.found;
        let attributes = self.element.attributes.iter().zip(&self.taken);
        for (index, (attribute, &taken)) in attributes.enumerate() {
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
                    None => reporter.add(self.element.undeclared(attribute)),
                }
                continue;
            }
            if !kept(&attribute.name) {
                reporter.add(self.element.undeclared(attribute));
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
        if reporter.found > found {
            reporter.partly_read.insert(self.element.position);
        }
        extensions
    }

    fn take(&mut self, name: &str) -> Option<&'e Attribute> {
        let (namespace, local) = match name.strip_prefix("xml:") {
            Some(local) => (Some(XML), local),
            None => (None, name),
        };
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
/// against its content model. Each field in turn takes the children that are
/// its own, wherever they stand, and [`Children::finish`] reports those out
/// of place, so that one of them hides neither itself nor the others.
pub(crate) struct Children<'e> {
    parent: &'e Element,
    /// Each child, with the number of the field that took it.
    elements: Vec<(&'e Element, Option<usize>)>,
    /// The number of fields that took theirs.
    fields: usize,
}

impl<'e> Children<'e> {
    /// Takes the content of `parent`, reporting any text other than
    /// whitespace, which this content model does not allow.
    pub(crate) fn new(reporter: &mut Reporter, parent: &'e Element) -> Self {
        reporter.add_all(parent.stray_text());
        Self {
            parent,
            elements: parent.elements().map(|child| (child, None)).collect(),
            fields: 0,
        }
    }

    /// The children of `parent`, whose type is empty: none.
    pub(crate) fn none(reporter: &mut Reporter, parent: &'e Element) -> Self {
        empty_content(reporter, parent);
        Self {
            parent,
            elements: Vec::new(),
            fields: 0,
        }
    }

    /// The element whose children these are.
    pub(crate) fn parent(&self) -> &'e Element {
        self.parent
    }

    /// The children of one field: what `read` makes of each child that no
    /// field has taken, if it makes something of it. A child is read, and
    /// taken, when the iterator comes to it.
    pub(crate) fn take<T>(
        &mut self,
        mut read: impl FnMut(&'e Element) -> Option<T>,
    ) -> impl Iterator<Item = T> {
        self.fields += 1;
        let field = self.fields;
        self.elements
            .iter_mut()
            .filter(|(_, taken)| taken.is_none())
            .filter_map(move |(child, taken)| {
                let read = read(child)?;
                *taken = Some(field);
                Some(read)
            })
    }

    /// The name of the first child that has one of `names` and the parent's
    /// namespace: where the content model admits either of two contents, the
    /// one that the parent begins.
    pub(crate) fn first_of(&self, names: &[&'static str]) -> Option<&'static str> {
        self.elements.iter().find_map(|(child, _)| {
            let is_named = |name: &&str| child.name.is(self.parent.name.namespace.as_deref(), name);
            names.iter().copied().find(is_named)
        })
    }

    /// Reports the first child that no field has taken and whose name `is`
    /// accepts, if there is one, as not allowed.
    pub(crate) fn reject_first(
        &mut self,
        reporter: &mut Reporter,
        is: impl Fn(&Name) -> bool,
    ) -> Read<()> {
        let mut children = self.elements.iter();
        match children.position(|(child, taken)| taken.is_none() && is(&child.name)) {
            Some(first) => not_allowed(reporter, self.elements.remove(first).0, self.parent),
            None => Ok(()),
        }
    }

    /// Reports what is `wrong` with the parent, completing a sentence that
    /// begins with its name.
    pub(crate) fn reject_parent<T>(&self, reporter: &mut Reporter, wrong: &str) -> Read<T> {
        reporter.reject(
            self.parent.position,
            format!("{} {wrong}", self.parent.qualified),
        )
    }

    /// `read`, a list of the children named `names`, of which the content
    /// model requires at least one: its absence is reported.
    pub(crate) fn non_empty<T>(
        &self,
        reporter: &mut Reporter,
        read: Vec<T>,
        names: &str,
    ) -> Read<Vec<T>> {
        if read.is_empty() {
            return self.reject_parent(reporter, &format!("needs at least one {names}"));
        }
        Ok(read)
    }

    /// The children that are the QTI element named `local`.
    fn named(&mut self, local: &str) -> impl Iterator<Item = &'e Element> {
        self.take(move |child| child.name.is(Some(QTI), local).then_some(child))
    }

    /// The child that is the QTI element named `local`, if there is one.
    pub(crate) fn optional(&mut self, local: &str) -> Option<&'e Element> {
        self.named(local).next()
    }

    /// The child that is the QTI element named `local`, read with `read`,
    /// which the content model requires: its absence is reported.
    pub(crate) fn required<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<T> {
        match self.optional(local) {
            Some(child) => read(reporter, child),
            None => self.reject_parent(reporter, &format!("lacks the required element {local}")),
        }
    }

    /// The child that is the QTI element named `local`, read with `read`,
    /// which the content model admits once or not at all.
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

    /// The children that are the QTI element named `local`, each read with
    /// `read`.
    pub(crate) fn each<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<Vec<T>> {
        all(self.named(local).map(|child| read(reporter, child)))
    }

    /// The children that are the QTI element named `local`, each read with
    /// `read`, where the content model requires at least one: its absence is
    /// reported.
    pub(crate) fn at_least_one<T>(
        &mut self,
        reporter: &mut Reporter,
        local: &str,
        read: impl Fn(&mut Reporter, &'e Element) -> Read<T>,
    ) -> Read<Vec<T>> {
        let read = self.each(reporter, local, read)?;
        self.non_empty(reporter, read, local)
    }

    /// Reports each child that no field took, without which the parent
    /// cannot be built, and each that was read though it stands out of the
    /// order of the fields.
    pub(crate) fn finish(&mut self, reporter: &mut Reporter) -> Read<()> {
        let mut whole = Ok(());
        self.elements.retain(|(child, field)| {
            if field.is_none() {
                whole = not_allowed(reporter, child, self.parent);
            }
            field.is_some()
        });
        for child in out_of_order(&self.elements) {
            reporter.add(child.not_allowed_in(self.parent));
        }
        whole
    }
}

/// Those of `children`, each with its place, that stand out of order: the
/// fewest without which the others are in order, and the later of two that
/// have each other's place.
pub(crate) fn out_of_order<T, P: Ord>(children: &[(T, P)]) -> Vec<&T> {
    if children.is_sorted_by_key(|(_, place)| place) {
        return Vec::new();
    }
    // The longest row of children in order, from the last child to the
    // first: `rows` holds, for each length, the child of the latest place
    // that begins a row of it, and `next` what follows each child in its row.
    let mut rows: Vec<usize> = Vec::new();
    let mut next = vec![None; children.len()];
    for (index, (_, place)) in children.iter().enumerate().rev() {
        let length = rows.partition_point(|&first| children[first].1 >= *place);
        next[index] = length.checked_sub(1).map(|shorter| rows[shorter]);
        match rows.get_mut(length) {
            Some(first) => *first = index,
            None => rows.push(index),
        }
    }
    let mut in_order = vec![false; children.len()];
    for index in iter::successors(rows.last().copied(), |&index| next[index]) {
        in_order[index] = true;
    }
    let placed = children.iter().zip(in_order);
    placed
        .filter_map(|((child, _), in_order)| (!in_order).then_some(child))
        .collect()
}

/// Reports the content of an element whose type admits none, whitespace
/// included, as XML Schema's empty content type does.
pub(crate) fn empty_content(reporter: &mut Reporter, element: &Element) {
    if !element.content.is_empty() {
        reporter.report(
            element.position,
            format!("{} allows no content", element.qualified),
        );
    }
}

/// Reads the text content of a simple element, which must contain no
/// element.
pub(crate) fn text_content(reporter: &mut Reporter, element: &Element) -> String {
    reporter.add_all(element.stray_elements());
    element.text()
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
    reporter.add(element.not_allowed_in(parent));
    Err(Reported)
}

/// Collects the results of reading repeated children, which is reported
/// when any child is. The list is as long as it can be from the first item,
/// since one that grows holds its items twice while it does, and a hostile
/// document has many. The room it does not need is given back: a table of
/// one cell a row took twice the memory with it.
pub(crate) fn all<T>(mut read: impl Iterator<Item = Read<T>>) -> Read<Vec<T>> {
    let Some(first) = read.next() else {
        return Ok(Vec::new());
    };
    let mut all = Vec::with_capacity(1 + read.size_hint().1.unwrap_or_default());
    all.push(first);
    all.extend(read);
    let mut all: Vec<T> = all.into_iter().collect::<Read<_>>()?;
    all.shrink_to_fit();
    Ok(all)
}

/// Reads a document from its tree, `element`, whose root is to be the
/// element `root` in `namespace`, with `read`, checks the assets it refers
/// to, then checks the model with `validate` once it has been built. Until
/// then, what a reference names may stand in what could not be read.
pub(crate) fn tree<T>(
    element: &Element,
    namespace: &str,
    root: &str,
    read: fn(&mut Reporter, &Element) -> Read<T>,
    validate: impl FnOnce(&mut Reporter, &T, Position),
) -> Result<T, DocumentError> {
    let mut reporter = Reporter::new(element);
    if !element.name.is(Some(namespace), root) {
        reporter.add(element.unexpected_root(root, namespace));
        return Err(reporter.into_error());
    }
    let model = read(&mut reporter, element);
    if model.is_err() {
        reporter.leave_references();
    }
    reporter.check_ids();
    content_inspection::check_assets(&mut reporter, element);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_few_children_as_can_be_are_out_of_order() {
        for length in 0..=6 {
            for row in 0..3_usize.pow(length) {
                let children: Vec<_> = (0..length)
                    .map(|child| (child, row / 3_usize.pow(child) % 3))
                    .collect();
                let is_in_order = |out: &dyn Fn(u32) -> bool| {
                    let others = children.iter().filter(|(child, _)| !out(*child));
                    others.is_sorted_by_key(|(_, place)| place)
                };
                let found = out_of_order(&children);
                assert!(
                    is_in_order(&|child| found.contains(&&child)),
                    "{children:?}"
                );
                let fewest = (0..1_u32 << length)
                    .filter(|set| is_in_order(&|child| set >> child & 1 == 1))
                    .map(u32::count_ones)
                    .min();
                assert_eq!(
                    Some(found.len()),
                    fewest.map(|it| it as usize),
                    "{children:?}"
                );
            }
        }
        assert_eq!(out_of_order(&[("a", 2), ("b", 1), ("c", 3)]), [&"b"]);
    }

    #[test]
    fn each_field_looks_once_at_each_child_no_other_has_taken() {
        let looks = |pairs: usize| {
            let text = format!("<a>{}</a>", "<c/><b/>".repeat(pairs));
            let parent = xml::parse(&text).expect("the document is well-formed");
            let mut children = Children::new(&mut Reporter::new(&parent), &parent);
            let mut looks = 0;
            for name in ["b", "c"] {
                let taken = children.take(|child| {
                    looks += 1;
                    (child.name.local == name).then_some(())
                });
                assert_eq!(taken.count(), pairs);
            }
            looks
        };
        assert_eq!((looks(100), looks(200)), (300, 600));
    }
}
