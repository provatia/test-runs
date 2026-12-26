//! The points and pairs of variables, and the `qti-value` element that holds
//! a value.

use std::fmt;

use super::BaseType;
use crate::element::read::{self, Attributes, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::simple_types::{self, Canonical, FromText, Identifier, Lexical};
use crate::variable_value::Single;
use crate::xml::Element;

/// A point of a graphic: horizontal then vertical position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Point {
    /// The horizontal position.
    pub x: i64,
    /// The vertical position.
    pub y: i64,
}

impl FromText for Point {
    const EXPECTED: &'static str = "two integers separated by a space";

    fn from_text(text: &str) -> Option<Self> {
        let (x, y) = two_parts(text)?;
        Some(Self {
            x: i64::from_text(x)?,
            y: i64::from_text(y)?,
        })
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.x, self.y)
    }
}

impl Canonical for Point {}

/// Two identifiers: for a pair, in no particular order; for a directed pair,
/// the source and then the destination.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pair {
    /// The first identifier, or the source of a directed pair.
    pub first: Identifier,
    /// The second identifier, or the destination of a directed pair.
    pub second: Identifier,
}

impl FromText for Pair {
    const EXPECTED: &'static str = "two identifiers separated by a space";

    fn from_text(text: &str) -> Option<Self> {
        let (first, second) = two_parts(text)?;
        Some(Self {
            first: Identifier::from_text(first)?,
            second: Identifier::from_text(second)?,
        })
    }
}

impl fmt::Display for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.first, self.second)
    }
}

impl Canonical for Pair {}

/// A `qti-value`: one value, and for a record the field it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// The field of a record the value belongs to.
    pub field_identifier: Option<Identifier>,
    /// The base type as written on the value, which a record's values need
    /// since a record declaration has none.
    pub base_type: Option<BaseType>,
    /// The value, read in the lexical space of its base type.
    pub value: Lexical<Single>,
}

impl Value {
    /// Reads a value whose base type is that `declared`, if one is, unless
    /// the value states its own.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        declared: Read<Option<BaseType>>,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let field_identifier = attributes.optional(reporter, "field-identifier");
        let base_type = attributes.optional(reporter, "base-type");
        attributes.finish(reporter);
        let text = read::text_content(reporter, element);
        let base_type = base_type?;
        let Some(effective) = base_type.map_or(declared, |own| Ok(Some(own)))? else {
            return reporter.reject(
                element.position,
                "qti-value needs a base-type attribute, since its declaration has none",
            );
        };
        let value = Single::read(reporter, element, effective, &text, Single::parse)?;
        Ok(Self {
            field_identifier: field_identifier?,
            base_type,
            value,
        })
    }
}

impl WriteXml for Value {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with_optional("field-identifier", self.field_identifier.as_ref())
            .with_optional("base-type", self.base_type);
        writer.text_element("qti-value", attributes, self.value.text());
    }
}

/// Two space-separated parts of a value.
fn two_parts(text: &str) -> Option<(&str, &str)> {
    let mut parts = simple_types::tokens(text);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(first), Some(second), None) => Some((first, second)),
        _ => None,
    }
}
