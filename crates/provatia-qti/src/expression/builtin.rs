//! The built-in general expressions that read variables and constants
//! (QTI 3.0.1 information model, section 2.11.1).

use crate::diagnostics::Location;
use crate::element::read::{self, Attributes, Read, Reporter};
use crate::element::write::{Writer, WrittenAttributes};
use crate::element::{ElementType, element};
use crate::simple_types::{Identifier, Lexical, qti_enumeration};
use crate::variable_value::Single;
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

element!(Variable at location [identifier, weight_identifier] {});

/// The variable whose declaration or value `qti-default`, `qti-correct`,
/// `qti-map-response`, or `qti-map-response-point` looks up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableReference {
    /// The variable, named as [`Variable::identifier`] names one.
    pub identifier: Identifier,
    /// Where it was read from.
    pub location: Location,
}

element!(VariableReference at location [identifier] {});

/// A `qti-base-value`, whose text is an `xs:string`, and is kept as written.
impl ElementType for Lexical<Single> {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let base_type = attributes.required(reporter, "base-type");
        attributes.finish(reporter);
        let text = read::text_content(reporter, element);
        Single::read(
            reporter,
            element,
            base_type?,
            &text,
            Single::parse_as_written,
        )
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        let attributes = WrittenAttributes::new().with("base-type", &self.value().base_type());
        writer.text_element(name, attributes, self.text());
    }
}

/// A `qti-math-constant`.
impl ElementType for MathConstant {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let constant = attributes.required(reporter, "name");
        attributes.finish(reporter);
        read::empty_content(reporter, element);
        constant
    }

    fn write_as(&self, writer: &mut Writer, name: &str) {
        writer.empty(name, WrittenAttributes::new().with("name", self));
    }
}
