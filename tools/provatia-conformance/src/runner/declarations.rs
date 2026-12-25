//! The variables a runtime fixture's documents declare with multiple
//! cardinality. The JSON binding writes a multiple and an ordered container
//! alike, as a `list`, so the comparison reads the declarations to compare
//! a multiple container as a multiset and an ordered one in order.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use provatia_qti::xml::{self, Element};
use serde_json::Value;

use super::matching::{Location, Unordered};
use crate::{QTI, Result};

/// The namespace of XML Inclusions.
const XINCLUDE: &str = "http://www.w3.org/2001/XInclude";

/// The elements that declare a variable.
const DECLARATIONS: [&str; 4] = [
    "qti-context-declaration",
    "qti-outcome-declaration",
    "qti-response-declaration",
    "qti-template-declaration",
];

/// The variables declared with multiple cardinality: those of the subject,
/// an item or a test, and, for a test, those of the item each item
/// reference refers to, by the reference's identifier.
pub(crate) struct Declarations {
    subject: BTreeSet<String>,
    items: BTreeMap<String, BTreeSet<String>>,
}

impl Declarations {
    /// Reads the declarations of the item or test at `document`; for a
    /// test, also those of its items, through the sections it references
    /// or includes, each document read once.
    pub(crate) fn read(document: &Path) -> Result<Self> {
        let root = parse(document)?;
        let mut declarations = Declarations {
            subject: multiple(&root),
            items: BTreeMap::new(),
        };
        if root.name.is(Some(QTI), "qti-assessment-test") {
            let mut read = BTreeSet::from([document.to_owned()]);
            declarations.read_references(&root, document, &mut read)?;
        }
        Ok(declarations)
    }

    /// The places of `expected`, an expectation, at which it states the
    /// value of a variable of multiple cardinality.
    pub(crate) fn unordered(&self, expected: &Value) -> Unordered {
        let mut unordered = Unordered::default();
        let root = Location::default();
        if let Some(item) = expected.get("item") {
            insert_values(&mut unordered, &root.member("item"), item, &self.subject);
        }
        if let Some(test) = expected.get("test") {
            let test_location = root.member("test");
            if let Some(Value::Object(variables)) = test.get("variables") {
                for name in variables.keys().filter(|name| self.subject.contains(*name)) {
                    unordered.insert(test_location.member("variables").member(name));
                }
            }
            if let Some(Value::Object(items)) = test.get("items") {
                for (key, item) in items {
                    // An item key is a reference identifier, followed by
                    // `[n]` for an instance selected with replacement.
                    let reference = key.split('[').next().unwrap_or(key);
                    if let Some(multiple) = self.items.get(reference) {
                        let item_location = test_location.member("items").member(key);
                        insert_values(&mut unordered, &item_location, item, multiple);
                    }
                }
            }
        }
        unordered
    }

    fn read_references(
        &mut self,
        element: &Element,
        document: &Path,
        read: &mut BTreeSet<PathBuf>,
    ) -> Result<()> {
        for child in element.elements() {
            let href = child
                .attribute(None, "href")
                .map(|href| resolve(document, &href.value));
            match href {
                Some(item) if child.name.is(Some(QTI), "qti-assessment-item-ref") => {
                    let identifier = child
                        .required_attribute("identifier")
                        .map_err(|diagnostic| format!("{}: {diagnostic}", document.display()))?
                        .value
                        .clone();
                    self.items.insert(identifier, multiple(&parse(&item)?));
                }
                Some(section)
                    if child.name.is(Some(QTI), "qti-assessment-section-ref")
                        || child.name.is(Some(XINCLUDE), "include") =>
                {
                    if read.insert(section.clone()) {
                        let root = parse(&section)?;
                        self.read_references(&root, &section, read)?;
                    }
                }
                _ => self.read_references(child, document, read)?,
            }
        }
        Ok(())
    }
}

/// Records the variables of `multiple` that the item expectation `item`, at
/// `location`, states among its variables or its solution.
fn insert_values(
    unordered: &mut Unordered,
    location: &Location,
    item: &Value,
    multiple: &BTreeSet<String>,
) {
    for member in ["variables", "solution"] {
        if let Some(Value::Object(values)) = item.get(member) {
            for name in values.keys().filter(|name| multiple.contains(*name)) {
                unordered.insert(location.member(member).member(name));
            }
        }
    }
}

/// The identifiers of the variables `root` declares with multiple
/// cardinality.
fn multiple(root: &Element) -> BTreeSet<String> {
    root.elements()
        .filter(|child| {
            DECLARATIONS
                .iter()
                .any(|declaration| child.name.is(Some(QTI), declaration))
                && child
                    .attribute(None, "cardinality")
                    .is_some_and(|cardinality| cardinality.value == "multiple")
        })
        .filter_map(|declaration| declaration.attribute(None, "identifier"))
        .map(|identifier| identifier.value.clone())
        .collect()
}

/// The document `href` names, relative to `document`.
fn resolve(document: &Path, href: &str) -> PathBuf {
    document
        .parent()
        .map_or_else(|| PathBuf::from(href), |directory| directory.join(href))
}

fn parse(document: &Path) -> Result<Element> {
    let text = crate::read(document)?;
    xml::parse(&text).map_err(|error| format!("{}: {error}", document.display()).into())
}
