//! The vocabularies QTI embeds in content, MathML 3 and SSML 1.1, whose
//! trees the model keeps as written once they are checked against the
//! declarations of the schemas the QTI 3.0.1 XSD imports for them. `mathml`
//! and `ssml` hold those declarations, and a test compares them with the
//! schemas by `xmllint`.

mod grammar;
mod mathml;
#[cfg(test)]
mod schema_tests;
mod simple_type;
mod ssml;
mod validation;

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::content::ContentModel;
use crate::element::read::Reporter;
use crate::extension::ExtensionElement;
use crate::xml::{Element, Name};
use grammar::{Declaration, Group};
pub(crate) use mathml::NAMESPACE as MATHML;
use simple_type::SimpleType;
pub(crate) use ssml::NAMESPACE as SSML;

/// The elements of SSML that the XSD admits in QTI content, each of which
/// may begin a tree of SSML.
const SSML_IN_CONTENT: [&str; 12] = [
    "audio", "break", "emphasis", "mark", "p", "phoneme", "prosody", "s", "say-as", "speak", "sub",
    "voice",
];

/// The root of a tree of MathML or SSML, read.
pub(crate) enum Vocabulary {
    Math(ExtensionElement),
    Ssml(ExtensionElement),
}

/// Reads `element` as the root of a tree of MathML or SSML if it is one and
/// `model` admits it.
pub(crate) fn recognize(
    reporter: &mut Reporter,
    element: &Element,
    model: ContentModel,
) -> Option<Vocabulary> {
    if let Some(math) = recognize_math(reporter, element, model) {
        return Some(Vocabulary::Math(math));
    }
    let name = &element.name;
    (name.namespace.as_deref() == Some(ssml::NAMESPACE)
        && model.admits(ContentModel::SSML)
        && SSML_IN_CONTENT.contains(&name.local.as_str()))
    .then(|| Vocabulary::Ssml(read(reporter, element)))
}

/// Reads `element` as the root of a tree of MathML if it is one and `model`
/// admits it, for content in which no SSML may stand.
pub(crate) fn recognize_math(
    reporter: &mut Reporter,
    element: &Element,
    model: ContentModel,
) -> Option<ExtensionElement> {
    (element.name.is(Some(mathml::NAMESPACE), "math") && model.admits(ContentModel::MATH))
        .then(|| read(reporter, element))
}

/// Reads `element`, the root of a tree of MathML or SSML, after checking it
/// against its schema. Every element and attribute is kept as written, and
/// elements of other vocabularies that the schema admits through a
/// wildcard are kept as [`ExtensionElement::read`] keeps them, except those
/// of the QTI namespace, of which only inline HTML that names no file is
/// admitted, read against its declaration (interpretation INT-079).
fn read(reporter: &mut Reporter, element: &Element) -> ExtensionElement {
    if let Some((_, declaration)) = global_element(&element.name) {
        validation::element(reporter, element, declaration);
    }
    ExtensionElement::read_vocabulary(reporter, element)
}

/// The top-level declaration of the element named `name` in MathML or SSML,
/// and its group.
fn global_element(name: &Name) -> Option<(Group, &'static Declaration)> {
    type ByName = HashMap<&'static str, (Group, &'static Declaration)>;
    static MATHML: LazyLock<ByName> = LazyLock::new(|| members(mathml::ELEMENTS).collect());
    static SSML: LazyLock<ByName> = LazyLock::new(|| members(ssml::ELEMENTS).collect());
    let declared = match name.namespace.as_deref()? {
        mathml::NAMESPACE => &MATHML,
        ssml::NAMESPACE => &SSML,
        _ => return None,
    };
    declared.get(name.local.as_str()).copied()
}

/// Whether MathML or SSML declares the element named `name` abstract, for
/// others to stand in its place.
fn is_abstract(name: &Name) -> bool {
    let declared = match name.namespace.as_deref() {
        Some(mathml::NAMESPACE) => mathml::ABSTRACT,
        Some(ssml::NAMESPACE) => ssml::ABSTRACT,
        _ => return false,
    };
    declared.split(' ').any(|it| it == name.local)
}

/// The elements of `groups`, each by its name.
fn members(
    groups: &'static [(Group, &'static [Declaration])],
) -> impl Iterator<Item = (&'static str, (Group, &'static Declaration))> {
    groups.iter().flat_map(|&(group, declarations)| {
        declarations.iter().flat_map(move |declaration| {
            declaration
                .names
                .split(' ')
                .map(move |name| (name, (group, declaration)))
        })
    })
}

/// The type of the attribute named `name` by its top-level declaration,
/// which the XML namespace's schema alone gives of the schemas MathML and
/// SSML import.
fn global_attribute(name: &Name) -> Option<&'static SimpleType> {
    ssml::XML_ATTRIBUTES
        .iter()
        .find_map(|attribute| attribute.value(name))
}
