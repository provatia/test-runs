//! Values: those of the base types, and the `qti-value` element that holds
//! one.

use std::fmt;

use super::BaseType;
use crate::diagnostics::excerpt;
use crate::element::read::{self, Attributes, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::simple_types::{self, Canonical, FromText, Identifier, Lexical, Sealed};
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

impl Sealed for Point {}

impl Canonical for Point {
    fn canonical(&self) -> String {
        format!("{} {}", self.x, self.y)
    }
}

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

impl Sealed for Pair {}

impl Canonical for Pair {
    fn canonical(&self) -> String {
        format!("{} {}", self.first, self.second)
    }
}

/// A value of one base type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseValue {
    /// A truth value, written `true`, `false`, `1`, or `0`.
    Boolean(Lexical<bool>),
    /// A pair of identifiers from a source to a destination.
    DirectedPair(Lexical<Pair>),
    /// A length of time in seconds.
    Duration(Lexical<f64>),
    /// A double-precision number.
    Float(Lexical<f64>),
    /// An identifier, such as a choice's.
    Identifier(Lexical<Identifier>),
    /// A whole number.
    Integer(Lexical<i64>),
    /// An unordered pair of identifiers.
    Pair(Lexical<Pair>),
    /// A point of a graphic.
    Point(Lexical<Point>),
    /// Text. Its value is the text as written, or in a value whose type is
    /// an `xs:normalizedString` the text with each tab, line feed, and
    /// carriage return a space (XML Schema Part 2, section 4.3.6).
    String(Lexical<String>),
    /// A URI, whose value is read as a string's.
    Uri(Lexical<String>),
}

impl BaseValue {
    /// Reads the text of a value of `base_type`, as a `qti-value` or the
    /// `map-key` of a `qti-map-entry` writes it: both are
    /// `xs:normalizedString`, so a string's value has each tab, line feed,
    /// and carriage return a space. A file cannot be written as text, so a
    /// `file` value is never read.
    ///
    /// # Errors
    ///
    /// Returns the form a value of `base_type` takes, completing "expected
    /// ...", when `text` is not one.
    pub fn parse(base_type: BaseType, text: &str) -> Result<Self, &'static str> {
        Self::parse_with(base_type, text, Whitespace::Replace)
    }

    /// Reads the text of a value of `base_type` whose type is an
    /// `xs:string`, as a `qti-base-value` or a lookup table's
    /// `target-value` and `default-value` write it: a string's value is the
    /// text as written.
    ///
    /// # Errors
    ///
    /// Returns the form a value of `base_type` takes, completing "expected
    /// ...", when `text` is not one.
    pub fn parse_as_written(base_type: BaseType, text: &str) -> Result<Self, &'static str> {
        Self::parse_with(base_type, text, Whitespace::Preserve)
    }

    /// Reads the text of a value of `base_type`, a string's whitespace
    /// handled as `whitespace` says.
    fn parse_with(
        base_type: BaseType,
        text: &str,
        whitespace: Whitespace,
    ) -> Result<Self, &'static str> {
        fn lexical<T: FromText>(text: &str) -> Result<Lexical<T>, &'static str> {
            Lexical::from_text(text).ok_or(T::EXPECTED)
        }
        let string = || {
            Lexical::read_as(
                text,
                match whitespace {
                    Whitespace::Preserve => text.to_owned(),
                    Whitespace::Replace => text.replace(['\t', '\n', '\r'], " "),
                },
            )
        };
        match base_type {
            BaseType::Boolean => lexical(text).map(BaseValue::Boolean),
            BaseType::DirectedPair => lexical(text).map(BaseValue::DirectedPair),
            BaseType::Duration => lexical(text).map(BaseValue::Duration),
            BaseType::File => Err(
                "no value: a file cannot be written as the text of a value (interpretation INT-022)",
            ),
            BaseType::Float => lexical(text).map(BaseValue::Float),
            BaseType::Identifier => lexical(text).map(BaseValue::Identifier),
            BaseType::Integer => lexical(text).map(BaseValue::Integer),
            BaseType::Pair => lexical(text).map(BaseValue::Pair),
            BaseType::Point => lexical(text).map(BaseValue::Point),
            BaseType::String => Ok(BaseValue::String(string())),
            BaseType::Uri => Ok(BaseValue::Uri(string())),
        }
    }

    /// Reads `text`, the content of `element`, as a value of `base_type`
    /// whose whitespace is handled as `whitespace` says.
    pub(crate) fn read_text(
        reporter: &mut Reporter,
        element: &Element,
        base_type: BaseType,
        text: &str,
        whitespace: Whitespace,
    ) -> Read<Self> {
        Self::parse_with(base_type, text, whitespace).or_else(|expected| {
            reporter.reject(
                element.position,
                format!(
                    "{} of base type {base_type} is \"{}\"; expected {expected}",
                    element.qualified,
                    excerpt(text)
                ),
            )
        })
    }

    /// The base type of the value.
    #[must_use]
    pub fn base_type(&self) -> BaseType {
        match self {
            BaseValue::Boolean(_) => BaseType::Boolean,
            BaseValue::DirectedPair(_) => BaseType::DirectedPair,
            BaseValue::Duration(_) => BaseType::Duration,
            BaseValue::Float(_) => BaseType::Float,
            BaseValue::Identifier(_) => BaseType::Identifier,
            BaseValue::Integer(_) => BaseType::Integer,
            BaseValue::Pair(_) => BaseType::Pair,
            BaseValue::Point(_) => BaseType::Point,
            BaseValue::String(_) => BaseType::String,
            BaseValue::Uri(_) => BaseType::Uri,
        }
    }

    /// The text the value is written as.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            BaseValue::Boolean(value) => value.text(),
            BaseValue::DirectedPair(value) | BaseValue::Pair(value) => value.text(),
            BaseValue::Duration(value) | BaseValue::Float(value) => value.text(),
            BaseValue::Identifier(value) => value.text(),
            BaseValue::Integer(value) => value.text(),
            BaseValue::Point(value) => value.text(),
            BaseValue::String(value) | BaseValue::Uri(value) => value.text(),
        }
    }
}

impl fmt::Display for BaseValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}

/// How the text of a string value is read: the `whiteSpace` facet of its
/// type in the binding (XML Schema Part 2, section 4.3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Whitespace {
    /// As written: an `xs:string`.
    Preserve,
    /// Each tab, line feed, and carriage return a space: an
    /// `xs:normalizedString`.
    Replace,
}

/// A `qti-value`: one value, and for a record the field it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// The field of a record the value belongs to.
    pub field_identifier: Option<Identifier>,
    /// The base type as written on the value, which a record's values need
    /// since a record declaration has none.
    pub base_type: Option<BaseType>,
    /// The value, read in the lexical space of its base type.
    pub value: BaseValue,
}

impl Value {
    /// Reads a value whose base type is `declared` unless the value states
    /// its own.
    pub(crate) fn read(
        reporter: &mut Reporter,
        element: &Element,
        declared: Option<BaseType>,
    ) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let field_identifier = attributes.optional(reporter, "field-identifier");
        let base_type = attributes.optional(reporter, "base-type");
        attributes.finish(reporter);
        let text = read::text_content(reporter, element);
        let base_type = base_type?;
        let Some(effective) = base_type.or(declared) else {
            return reporter.reject(
                element.position,
                "qti-value needs a base-type attribute, since its declaration has none",
            );
        };
        let value = BaseValue::read_text(reporter, element, effective, &text, Whitespace::Replace)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_base_type_reads_its_lexical_form() {
        let cases = [
            (BaseType::Boolean, "1"),
            (BaseType::DirectedPair, "A B"),
            (BaseType::Duration, "12.5"),
            (BaseType::Float, "0.0"),
            (BaseType::Identifier, "ChoiceA"),
            (BaseType::Integer, "-7"),
            (BaseType::Pair, "A B"),
            (BaseType::Point, "10 20"),
            (BaseType::String, "any text"),
            (BaseType::Uri, "https://example.org/a"),
        ];
        for (base_type, text) in cases {
            let value =
                BaseValue::parse(base_type, text).expect("the text is a value of its base type");
            assert_eq!((value.base_type(), value.text()), (base_type, text));
        }
    }

    /// qti/item-processing#String base value kept as written
    /// qti/item-processing#String value with its whitespace replaced
    #[test]
    fn a_string_keeps_or_replaces_whitespace_as_its_type_states() {
        let value = |value: BaseValue| match value {
            BaseValue::String(value) => (value.text().to_owned(), value.value().clone()),
            other => panic!("{other:?} is not a string"),
        };
        let text = "a\tb\nc\rd";
        assert_eq!(
            value(BaseValue::parse(BaseType::String, text).expect("any text is a string")),
            (text.to_owned(), "a b c d".to_owned())
        );
        assert_eq!(
            value(
                BaseValue::parse_as_written(BaseType::String, text).expect("any text is a string")
            ),
            (text.to_owned(), text.to_owned())
        );
    }

    #[test]
    fn invalid_values_name_what_was_expected() {
        assert_eq!(
            BaseValue::parse(BaseType::Point, "10"),
            Err(Point::EXPECTED)
        );
        assert_eq!(
            BaseValue::parse(BaseType::Pair, "A 1B"),
            Err(Pair::EXPECTED)
        );
        assert_eq!(
            BaseValue::parse(BaseType::Integer, "1.5"),
            Err(i64::EXPECTED)
        );
        assert_eq!(
            BaseValue::parse(BaseType::File, "x"),
            Err(
                "no value: a file cannot be written as the text of a value (interpretation INT-022)"
            )
        );
    }
}
