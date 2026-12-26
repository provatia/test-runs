//! The attributes whose schema gives them the XML Schema type `ID`,
//! `IDREF`, or `IDREFS`: each ID of a document differs from every other,
//! whichever schema types it, and each reference names an ID of the
//! document. The reader records these attributes as it reads them, those
//! of QTI by the declarations of the QTI 3.0.1 XSD and those of MathML and
//! SSML by the declarations of their schemas, and checks them once the
//! document is read.

use std::collections::HashMap;

use crate::diagnostics::{Diagnostic, Position, excerpt};
use crate::simple_types;
use crate::xml::{Attribute, Element, QTI};

/// The attributes of QTI elements whose type is `IDREF`, a type the QTI
/// 3.0.1 XSD gives them directly or through `UniqueIdentifierRefDType`.
const QTI_REFERENCES: [&str; 4] = [
    "aria-activedescendant",
    "aria-details",
    "aria-errormessage",
    "data-catalog-idref",
];

/// The attributes of QTI elements whose type is `IDREFS`.
const QTI_REFERENCE_LISTS: [&str; 5] = [
    "aria-controls",
    "aria-describedby",
    "aria-flowto",
    "aria-labelledby",
    "aria-owns",
];

/// The type an attribute's schema gives it among those this module checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdType {
    /// `ID`: a name unique in the document.
    Id,
    /// `IDREF`: a reference to an ID.
    Reference,
    /// `IDREFS`: references to IDs, separated by whitespace.
    References,
}

/// The attributes of these types a document holds, in the order read.
#[derive(Default)]
pub(crate) struct ElementIds {
    ids: Vec<Occurrence>,
    references: Vec<Occurrence>,
}

impl ElementIds {
    /// Records `attribute` of `element`, whose type is `id_type`.
    pub(crate) fn record(&mut self, id_type: IdType, element: &Element, attribute: &Attribute) {
        let occurrence = Occurrence {
            value: attribute.value.clone(),
            element: element.qualified.clone(),
            attribute: attribute.qualified.clone(),
            position: attribute.position,
        };
        match id_type {
            IdType::Id => self.ids.push(occurrence),
            IdType::Reference | IdType::References => self.references.push(occurrence),
        }
    }

    /// Leaves each reference recorded unchecked.
    pub(crate) fn leave_references(&mut self) {
        self.references.clear();
    }

    /// Passes to `report` the diagnostic of each ID that repeats an earlier
    /// one, and of each reference that names no ID of the document. Two
    /// response variables of one ID, and a reference to a response variable,
    /// are left to the checks of the item, which know its variables.
    pub(crate) fn check(&self, mut report: impl FnMut(Diagnostic)) {
        let mut first: HashMap<&str, &Occurrence> = HashMap::new();
        for id in &self.ids {
            let value = simple_types::trimmed(&id.value);
            match first.get(value) {
                None => {
                    first.insert(value, id);
                }
                Some(earlier) if id.names_variable() && earlier.names_variable() => {}
                Some(earlier) => report(Diagnostic::new(
                    id.position,
                    format!(
                        "attribute {} of {} repeats the ID {} of the {} at {}; the IDs of a \
                         document differ",
                        id.attribute,
                        id.element,
                        excerpt(value),
                        earlier.element,
                        earlier.position
                    ),
                )),
            }
        }
        let references = self.references.iter();
        for reference in references.filter(|reference| !reference.names_variable()) {
            for name in simple_types::tokens(&reference.value) {
                if !first.contains_key(name) {
                    report(Diagnostic::new(
                        reference.position,
                        format!(
                            "attribute {} of {} refers to the ID {}, which no element of the \
                             document has",
                            reference.attribute,
                            reference.element,
                            excerpt(name)
                        ),
                    ));
                }
            }
        }
    }
}

/// The type the QTI 3.0.1 XSD gives `attribute` of `element`, a QTI element
/// read against its declaration, if it is one of those this module checks.
/// `id` is an `ID` on every element that declares it but
/// `qti-interaction-module`, whose `id` is an `NCName`; the `identifier` of
/// a response declaration is an `ID` too, and the references of a text
/// entry interaction and of an outcome declaration are `IDREF`s.
pub(crate) fn qti_type(element: &Element, attribute: &Attribute) -> Option<IdType> {
    if element.name.namespace.as_deref() != Some(QTI) || attribute.name.namespace.is_some() {
        return None;
    }
    let local = attribute.name.local.as_str();
    match (element.name.local.as_str(), local) {
        ("qti-interaction-module", "id") => None,
        (_, "id") | ("qti-response-declaration", "identifier") => Some(IdType::Id),
        ("qti-text-entry-interaction", "response-identifier" | "string-identifier")
        | ("qti-outcome-declaration", "variable-identifier-ref") => Some(IdType::Reference),
        _ if QTI_REFERENCES.contains(&local) => Some(IdType::Reference),
        _ if QTI_REFERENCE_LISTS.contains(&local) => Some(IdType::References),
        _ => None,
    }
}

/// An attribute value of one of these types, where it was read.
struct Occurrence {
    /// The value as written: one name, or a list of them.
    value: String,
    /// The qualified name of the element that carries it.
    element: String,
    /// The qualified name of the attribute.
    attribute: String,
    position: Position,
}

impl Occurrence {
    /// Whether it is the identifier of a response variable.
    fn names_variable(&self) -> bool {
        let attribute = self.attribute.as_str();
        ["identifier", "response-identifier", "string-identifier"].contains(&attribute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml;

    const XSD: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd"
    );

    const XS: &str = "http://www.w3.org/2001/XMLSchema";

    /// Adds to `found` each attribute declaration below `element`, with the
    /// name of the complex type that holds it, if one does.
    fn attributes<'x>(
        element: &'x Element,
        complex_type: Option<&'x str>,
        found: &mut Vec<(Option<&'x str>, &'x Element)>,
    ) {
        let complex_type = if element.name.is(Some(XS), "complexType") {
            element
                .attribute(None, "name")
                .map(|name| name.value.as_str())
        } else {
            complex_type
        };
        if element.name.is(Some(XS), "attribute") {
            found.push((complex_type, element));
        }
        for child in element.elements() {
            attributes(child, complex_type, found);
        }
    }

    /// Adds to `found` the elements below `element` that are declared with
    /// a named type, by that type.
    fn elements_of_types<'x>(element: &'x Element, found: &mut HashMap<&'x str, Vec<&'x str>>) {
        if element.name.is(Some(XS), "element")
            && let (Some(name), Some(declared)) = (
                element.attribute(None, "name"),
                element.attribute(None, "type"),
            )
        {
            found
                .entry(declared.value.as_str())
                .or_default()
                .push(name.value.as_str());
        }
        for child in element.elements() {
            elements_of_types(child, found);
        }
    }

    #[test]
    fn the_types_of_qti_attributes_are_those_the_xsd_gives() {
        let text =
            std::fs::read_to_string(XSD).expect("conformance/fetch-sources.sh fetched the XSD");
        let schema = xml::parse(&text).expect("the XSD reads");
        let mut holders_of_type = HashMap::new();
        elements_of_types(&schema, &mut holders_of_type);
        let mut declarations = Vec::new();
        attributes(&schema, None, &mut declarations);
        let mut checked = 0;
        for (complex_type, declaration) in declarations {
            let (Some(name), Some(declared)) = (
                declaration.attribute(None, "name"),
                declaration.attribute(None, "type"),
            ) else {
                continue;
            };
            let expected = match declared.value.as_str() {
                "xs:ID" | "UniqueIdentifierDType" => Some(IdType::Id),
                "xs:IDREF" | "UniqueIdentifierRefDType" => Some(IdType::Reference),
                "xs:IDREFS" => Some(IdType::References),
                _ => None,
            };
            // An attribute of a type no element is declared with, such as a
            // base type, is checked on a `div`.
            let holders = complex_type
                .and_then(|complex_type| holders_of_type.get(complex_type))
                .map_or_else(|| vec!["div"], Clone::clone);
            for holder in holders {
                let element =
                    xml::parse(&format!("<{holder} xmlns=\"{QTI}\" {}=\"\"/>", name.value))
                        .expect("the element reads");
                let attribute = &element.attributes[0];
                assert_eq!(
                    qti_type(&element, attribute),
                    expected,
                    "{} of {holder}",
                    name.value
                );
                checked += 1;
            }
        }
        assert!(checked > 1000, "{checked} attributes were checked");
    }
}
