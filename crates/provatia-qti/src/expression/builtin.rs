//! The built-in general expressions that read variables and constants
//! (QTI 3.0.1 information model, section 2.11.1).

use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, qti_enumeration};
use crate::write::WrittenAttributes;
use crate::xml::Element;

qti_enumeration! {
    /// A mathematical constant `qti-math-constant` names.
    MathConstant {
        /// π.
        Pi = "pi",
        /// e, the base of the natural logarithm.
        E = "e",
    }
}

/// A `qti-variable`: the value of a variable. In outcome processing the
/// identifier may name an item variable through its item reference, as
/// `Q01.SCORE`, and an instance of an item selected more than once, as
/// `Q01.2.SCORE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// The variable.
    pub identifier: Identifier,
    /// In outcome processing, the weight of the item reference applied to an
    /// item variable's value.
    pub weight_identifier: Option<Identifier>,
    /// Where it was read from.
    pub location: Location,
}

impl Variable {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        let weight_identifier = attributes.optional(reporter, "weight-identifier");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            weight_identifier: weight_identifier?,
            location: Location::of(element),
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with("identifier", &self.identifier)
            .with_optional("weight-identifier", self.weight_identifier.as_ref())
    }
}

/// The variable whose declaration or value `qti-default`, `qti-correct`,
/// `qti-map-response`, or `qti-map-response-point` looks up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableReference {
    /// The variable, named as [`Variable::identifier`] names one.
    pub identifier: Identifier,
    /// Where it was read from.
    pub location: Location,
}

impl VariableReference {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let identifier = attributes.required(reporter, "identifier");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            identifier: identifier?,
            location: Location::of(element),
        })
    }

    pub(super) fn attributes(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new().with("identifier", &self.identifier)
    }
}

pub(super) fn read_math_constant(reporter: &mut Reporter, element: &Element) -> Read<MathConstant> {
    let mut attributes = Attributes::new(element);
    let name = attributes.required(reporter, "name");
    attributes.finish(reporter);
    Children::new(reporter, element).finish(reporter);
    name
}
