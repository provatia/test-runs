//! The check of a tree of MathML or SSML against the declarations of its
//! schema, which reports each violation at the element, attribute, or text
//! that breaks it, as a validator of XML Schema would find it, with the
//! reading of QTI content in such a tree that interpretation INT-079 gives.

use super::grammar::{self, Attributes, Content, Declaration, Namespaces, Particle, Process, Rest};
use super::simple_type::{SimpleType, series};
use super::{mathml, ssml};
use crate::content::{self, HtmlInline, Kind, Recognized};
use crate::content_inspection::carries_reference;
use crate::diagnostics::excerpt;
use crate::element::read::{self, Reporter};
use crate::xml::{self, Attribute, Element, Name, Node, XSI};

/// The number of elements a diagnostic names as expected before it gives
/// their count instead.
const MAX_NAMED_EXPECTED: usize = 3;

/// Checks `element`, which `declaration` declares, and everything inside it.
pub(super) fn element(
    reporter: &mut Reporter,
    element: &Element,
    declaration: &'static Declaration,
) {
    attributes(reporter, element, declaration);
    match declaration.content {
        Content::Elements(model) => children(reporter, element, model, false),
        Content::Mixed(model) => children(reporter, element, model, true),
        Content::Text(value) => {
            let text = read::text_content(reporter, element);
            if !value.admits(&text) {
                reporter.report(
                    element.position,
                    format!(
                        "{} is \"{}\"; expected {value}",
                        element.qualified,
                        excerpt(&text)
                    ),
                );
            }
        }
    }
}

/// Checks the attributes of `element` against `declaration`. Attributes
/// of the XML Schema instance namespace are left to the reading of the
/// tree as written, which rejects them.
fn attributes(reporter: &mut Reporter, element: &Element, declaration: &'static Declaration) {
    for attribute in &element.attributes {
        if attribute.name.namespace.as_deref() == Some(XSI) {
            continue;
        }
        if let Some(value) = declaration
            .attributes()
            .find_map(|declared| declared.value(&attribute.name))
        {
            attribute_value(reporter, element, attribute, value);
            continue;
        }
        let wildcard = declaration
            .attributes()
            .find_map(|declared| match declared {
                Attributes::Other {
                    namespaces,
                    process,
                } if namespaces.admit(&attribute.name) => Some(*process),
                _ => None,
            });
        match wildcard {
            Some(process) => other_attribute(reporter, element, attribute, process),
            None => reporter.report(
                attribute.position,
                format!(
                    "{} does not allow the attribute {}",
                    element.qualified, attribute.qualified
                ),
            ),
        }
    }
    for declared in declaration.attributes() {
        if let Attributes::Declared {
            names,
            required: true,
            ..
        } = declared
        {
            for name in names.split(' ') {
                let present = element
                    .attributes
                    .iter()
                    .any(|attribute| grammar::is_named(&attribute.name, name));
                if !present {
                    reporter.add(xml::missing_attribute(element, name));
                }
            }
        }
    }
}

/// Checks an attribute that a wildcard of `element` admits.
fn other_attribute(
    reporter: &mut Reporter,
    element: &Element,
    attribute: &Attribute,
    process: Process,
) {
    match (process, super::global_attribute(&attribute.name)) {
        (Process::Skip, _) | (Process::Lax, None) => {}
        (Process::Strict | Process::Lax, Some(value)) => {
            attribute_value(reporter, element, attribute, value);
        }
        (Process::Strict, None) => reporter.report(
            attribute.position,
            format!(
                "{} does not allow the attribute {}: its schema declares no such attribute",
                element.qualified, attribute.qualified
            ),
        ),
    }
}

/// Checks the value of `attribute`, whose declaration gives it the type
/// `value`, and records it when the type is one whose values the whole
/// document constrains.
fn attribute_value(
    reporter: &mut Reporter,
    element: &Element,
    attribute: &Attribute,
    value: &SimpleType,
) {
    if !value.admits(&attribute.value) {
        reporter.report(
            attribute.position,
            format!(
                "attribute {} of {} is \"{}\"; expected {value}",
                attribute.qualified,
                element.qualified,
                excerpt(&attribute.value)
            ),
        );
    } else if let SimpleType::Identity(id_type) = value {
        reporter.record_id(*id_type, element, attribute);
    }
}

/// Checks the content of `parent` against `model`, which admits text
/// other than whitespace where `mixed`.
fn children(reporter: &mut Reporter, parent: &Element, model: &'static Particle, mixed: bool) {
    let mut rest = vec![model];
    for node in &parent.content {
        match node {
            Node::Text { text, position } => {
                if !mixed && !text.chars().all(xml::is_whitespace) {
                    reporter.report(
                        *position,
                        format!("{} does not allow text content", parent.qualified),
                    );
                }
            }
            Node::Element(child) => {
                let mut admitted = Vec::new();
                grammar::next(rest.clone(), &mut admitted);
                let Some((admitted, after)) = admitted.into_iter().find_map(|(particle, after)| {
                    Some((
                        admits(particle, parent.name.namespace.as_deref(), &child.name)?,
                        after,
                    ))
                }) else {
                    read::report_not_allowed(reporter, child, parent);
                    continue;
                };
                match admitted {
                    Admitted::Declared(declaration) => element(reporter, child, declaration),
                    Admitted::Wildcard => lax(reporter, parent, child),
                }
                rest = after;
            }
        }
    }
    let mut admitted = Vec::new();
    if !grammar::next(rest, &mut admitted) {
        reporter.report(
            parent.position,
            format!(
                "{} ends before the content its schema requires; expected {}",
                parent.qualified,
                expected(&admitted)
            ),
        );
    }
}

/// Checks `child`, which a wildcard of `parent` admits, laxly, as XML
/// Schema defines it: against its declaration if it has one, and
/// otherwise each attribute and each child of it in the same way.
fn lax(reporter: &mut Reporter, parent: &Element, child: &Element) {
    if qti_content(reporter, parent, child) {
        return;
    }
    if let Some((_, declaration)) = super::global_element(&child.name) {
        element(reporter, child, declaration);
        return;
    }
    if super::is_abstract(&child.name) {
        reporter.report(
            child.position,
            format!(
                "{} is not allowed here in {}: its schema declares it abstract, for other \
                 elements to stand in its place",
                child.qualified, parent.qualified
            ),
        );
        return;
    }
    for attribute in &child.attributes {
        other_attribute(reporter, child, attribute, Process::Lax);
    }
    for inner in child.elements() {
        lax(reporter, child, inner);
    }
}

/// Checks `child` of `parent` when it is an element of the QTI namespace,
/// which a wildcard of MathML or SSML admits (interpretation INT-079):
/// inline HTML that holds no element of QTI's own vocabulary and no
/// reference to a file is checked against its declaration, as XML
/// Schema checks laxly an element it declares, and any other element is
/// rejected. Returns whether `child` is in the QTI namespace.
fn qti_content(reporter: &mut Reporter, parent: &Element, child: &Element) -> bool {
    if child.name.namespace.as_deref() != Some(xml::QTI) {
        return false;
    }
    let model = content::ContentModel::PHRASING.with(content::ContentModel::OBSOLETE);
    let is_inline_html = !outside_inline_html(child)
        && matches!(
            HtmlInline::recognize(reporter, child, model),
            Recognized::Read(_)
        );
    if !is_inline_html {
        reporter.report(
            child.position,
            format!(
                "{} is not allowed here in {}: MathML and SSML hold of QTI content only \
                 inline HTML that names no file",
                child.qualified, parent.qualified
            ),
        );
    }
    true
}

/// Whether `element` or an element inside it is an element of QTI's own
/// vocabulary, named `qti-`, or an element that may name a file.
fn outside_inline_html(element: &Element) -> bool {
    let own = element.name.namespace.as_deref() == Some(xml::QTI)
        && (element.name.local.starts_with("qti-") || carries_reference(&element.name));
    own || element.elements().any(outside_inline_html)
}

/// How a content model admits a child.
enum Admitted {
    Declared(&'static Declaration),
    Wildcard,
}

/// How `particle`, of the content model of an element in `namespace`, admits
/// a child named `child`, if it does.
fn admits(particle: &'static Particle, namespace: Option<&str>, child: &Name) -> Option<Admitted> {
    if let Particle::Any(namespaces) = particle {
        return namespaces.admit(child).then_some(Admitted::Wildcard);
    }
    if child.namespace.as_deref() != namespace {
        return None;
    }
    let local = child.local.as_str();
    if let Particle::Local(declaration) = particle {
        let declaration = declaration();
        return (declaration.names == local).then_some(Admitted::Declared(declaration));
    }
    let (group, declaration) = super::global_element(child)?;
    let admitted = match particle {
        Particle::Element(name) => *name == local,
        Particle::Group(admitted) => *admitted == group,
        _ => false,
    };
    admitted.then_some(Admitted::Declared(declaration))
}

/// What the particles of `admitted` admit, completing "expected ...".
fn expected(admitted: &[(&Particle, Rest)]) -> String {
    let mut names = Vec::new();
    let mut wildcards = Vec::new();
    for (particle, _) in admitted {
        match particle {
            Particle::Element(name) => names.push(*name),
            Particle::Local(declaration) => names.push(declaration().names),
            Particle::Group(group) => names.extend(
                super::members(mathml::ELEMENTS)
                    .chain(super::members(ssml::ELEMENTS))
                    .filter(|(_, (member, _))| member == group)
                    .map(|(name, _)| name),
            ),
            Particle::Any(Namespaces::Any) => wildcards.push("any element".to_owned()),
            Particle::Any(Namespaces::Other(_)) => {
                wildcards.push("an element of another namespace".to_owned());
            }
            _ => {}
        }
    }
    let mut parts = if names.len() > MAX_NAMED_EXPECTED {
        vec![format!("one of {} elements", names.len())]
    } else {
        names.into_iter().map(str::to_owned).collect()
    };
    parts.extend(wildcards);
    series(&parts)
}
