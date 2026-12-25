//! The form in which `mathml` and `ssml` hold the declarations of MathML 3
//! and SSML 1.1: each element with the attributes it may carry and the
//! content it may have.

use super::simple_type::SimpleType;
use crate::xml::{self, Name};

/// The declaration of one or more elements alike.
pub(super) struct Declaration {
    /// The local names of the elements, separated by single spaces.
    pub(super) names: &'static str,
    pub(super) content: Content,
    /// The attributes, in groups that other declarations share.
    pub(super) attributes: &'static [&'static [Attributes]],
}

impl Declaration {
    /// Every entry of its groups of attributes.
    pub(super) fn attributes(&self) -> impl Iterator<Item = &'static Attributes> + use<> {
        self.attributes.iter().copied().flatten()
    }
}

/// The declaration of the elements `names`.
pub(super) const fn declare(
    names: &'static str,
    content: Content,
    attributes: &'static [&'static [Attributes]],
) -> Declaration {
    Declaration {
        names,
        content,
        attributes,
    }
}

/// The groups of elements that content models admit as one, the rest in
/// [`Group::Part`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    /// The expressions of content MathML: `ContExp`.
    ContentExpression,
    /// The expressions of presentation MathML: the members of the
    /// substitution group of `PresentationExpression`.
    PresentationExpression,
    /// The elements of SSML a sentence may hold: the members of the
    /// substitution group of `aws`.
    WithinSentence,
    /// The sentences and paragraphs of SSML: the members of the substitution
    /// group of `struct`.
    Structure,
    /// The root of a vocabulary, and the elements that stand only where a
    /// content model names them.
    Part,
}

/// Attributes an element may carry.
pub(super) enum Attributes {
    /// Those of the names given, separated by single spaces, each of the
    /// type `value`. A name in the XML namespace has the prefix `xml`, and
    /// any other is in no namespace.
    Declared {
        names: &'static str,
        value: &'static SimpleType,
        required: bool,
    },
    /// Any other attribute whose namespace `namespaces` admits.
    Other {
        namespaces: Namespaces,
        process: Process,
    },
}

impl Attributes {
    /// The type of the attribute `name`, if these declare it.
    pub(super) fn value(&self, name: &Name) -> Option<&'static SimpleType> {
        match self {
            Self::Declared { names, value, .. } => names
                .split(' ')
                .any(|declared| is_named(name, declared))
                .then_some(*value),
            Self::Other { .. } => None,
        }
    }
}

/// The attributes `names`, which an element may leave out.
pub(super) const fn optional(names: &'static str, value: &'static SimpleType) -> Attributes {
    Attributes::Declared {
        names,
        value,
        required: false,
    }
}

/// The attributes `names`, which an element must carry.
pub(super) const fn required(names: &'static str, value: &'static SimpleType) -> Attributes {
    Attributes::Declared {
        names,
        value,
        required: true,
    }
}

/// Whether `name` is the attribute name `declared`.
pub(super) fn is_named(name: &Name, declared: &str) -> bool {
    match declared.strip_prefix("xml:") {
        Some(local) => name.is(Some(xml::XML), local),
        None => name.is(None, declared),
    }
}

/// How the value of an attribute that a wildcard admits is checked, as its
/// `processContents` says.
#[derive(Clone, Copy)]
pub(super) enum Process {
    /// Against its declaration, which it must have.
    Strict,
    /// Against its declaration, if it has one.
    Lax,
    /// Not at all.
    Skip,
}

/// The namespaces a wildcard admits.
#[derive(Clone, Copy)]
pub(super) enum Namespaces {
    /// `##any`: every namespace, and none.
    Any,
    /// `##other`: a namespace other than the schema's own, which is given.
    Other(&'static str),
}

impl Namespaces {
    /// Whether these hold the namespace of `name`.
    pub(super) fn admit(self, name: &Name) -> bool {
        match self {
            Self::Any => true,
            Self::Other(own) => name
                .namespace
                .as_deref()
                .is_some_and(|namespace| namespace != own),
        }
    }
}

/// What an element may contain.
#[derive(Clone, Copy)]
pub(super) enum Content {
    /// Nothing, whitespace included.
    Empty,
    /// The children the particle admits, and no text but whitespace.
    Elements(&'static Particle),
    /// The children the particle admits, and text.
    Mixed(&'static Particle),
    /// Text of a simple type, and no element.
    Text(&'static SimpleType),
}

/// A part of a content model. Each child of an element is one that a single
/// part of the model can admit where it stands, as XML Schema requires
/// ("Unique Particle Attribution").
pub(super) enum Particle {
    /// The element of this name that the vocabulary declares.
    Element(&'static str),
    /// An element of the group that the vocabulary declares.
    Group(Group),
    /// An element declared here alone: elsewhere its name has another
    /// declaration, or none.
    Local(fn() -> &'static Declaration),
    /// An element of any name in these namespaces, checked against its
    /// declaration if it has one.
    Any(Namespaces),
    Sequence(&'static [Particle]),
    Choice(&'static [Particle]),
    Optional(&'static Particle),
    /// Any number of them, none included. What is repeated admits a child
    /// before it may end.
    Many(&'static Particle),
}

/// What is left of a content model once some children are read: the
/// particles still to come, the next one last.
pub(super) type Rest = Vec<&'static Particle>;

/// Adds to `admitted` each particle that can admit the next child, where
/// `rest` is what is left of the model, with what is left after it. Returns
/// whether the content may end instead.
pub(super) fn next(mut rest: Rest, admitted: &mut Vec<(&'static Particle, Rest)>) -> bool {
    let Some(particle) = rest.pop() else {
        return true;
    };
    let mut before_rest =
        |particles: &[&'static Particle]| next([rest.as_slice(), particles].concat(), admitted);
    match particle {
        Particle::Sequence(items) => before_rest(&items.iter().rev().collect::<Vec<_>>()),
        Particle::Choice(items) => items
            .iter()
            .fold(false, |ends, item| before_rest(&[item]) | ends),
        Particle::Optional(item) => before_rest(&[item]) | before_rest(&[]),
        Particle::Many(item) => before_rest(&[particle, item]) | before_rest(&[]),
        _ => {
            admitted.push((particle, rest));
            false
        }
    }
}
