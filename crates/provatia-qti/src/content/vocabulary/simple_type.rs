//! The simple types of the attributes and text of MathML and SSML, and the
//! check of a value against one, as XML Schema Part 2 defines it.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use crate::pattern::RegularExpression;
use crate::read::FromText;
use crate::simple_types::{self, Decimal};
use crate::validate::element_ids::IdType;

/// A simple type.
pub(super) enum SimpleType {
    /// A value that `admits` accepts.
    Checked {
        /// What a valid value is, completing "expected ...".
        expected: &'static str,
        admits: fn(&str) -> bool,
    },
    /// An `xs:string` that a pattern matches.
    Pattern {
        expected: &'static str,
        pattern: &'static LazyLock<RegularExpression>,
    },
    /// One of the values named, separated by single spaces, whitespace
    /// around the value left out, as of an `xs:token`.
    Token(&'static str),
    /// One of the values named, separated by single spaces, written
    /// exactly, as of an `xs:string`.
    Text(&'static str),
    /// `xs:ID` or `xs:IDREF`.
    Identity(IdType),
    /// As many items as the bounds allow, separated by whitespace.
    List {
        item: &'static SimpleType,
        min: usize,
        max: usize,
    },
    /// A value of any of its members.
    Union(&'static [&'static SimpleType]),
}

/// Text of any type that has no facet to break: `xs:string`, `xs:token`,
/// `xs:anySimpleType`, and `xs:anyURI`, which the library's readers of QTI's
/// own `anyURI` attributes take as any text too.
pub(super) static ANY: SimpleType = SimpleType::checked("any text", |_| true);

/// `xs:ID`. That it is unique in the document is checked once the document
/// is read.
pub(super) static ID: SimpleType = SimpleType::Identity(IdType::Id);

/// `xs:IDREF`. That it names an ID of the document is checked once the
/// document is read.
pub(super) static IDREF: SimpleType = SimpleType::Identity(IdType::Reference);

pub(super) static NCNAME: SimpleType =
    SimpleType::checked("a value of the XML Schema type NCName", |value| {
        simple_types::is_ncname(simple_types::trimmed(value))
    });

/// `xs:QName`, whose prefix is not checked to be declared.
pub(super) static QNAME: SimpleType =
    SimpleType::checked("a value of the XML Schema type QName", |value| {
        let name = simple_types::trimmed(value);
        let (prefix, local) = name.split_once(':').unwrap_or((name, name));
        simple_types::is_ncname(prefix) && simple_types::is_ncname(local)
    });

pub(super) static NMTOKEN: SimpleType =
    SimpleType::checked("a value of the XML Schema type NMTOKEN", |value| {
        let token = simple_types::trimmed(value);
        !token.is_empty()
            && token
                .chars()
                .all(|character| character == ':' || simple_types::is_name_continuation(character))
    });

pub(super) static NMTOKENS: SimpleType = SimpleType::list(&NMTOKEN, 1);

/// `xs:language`, or the empty string, the type of `xml:lang`.
pub(super) static LANGUAGE: SimpleType =
    SimpleType::checked("a language tag or the empty string", |value| {
        value.is_empty() || simple_types::is_language_tag(simple_types::trimmed(value))
    });

pub(super) static DECIMAL: SimpleType =
    SimpleType::checked("a value of the XML Schema type decimal", |value| {
        Decimal::from_text(value).is_some()
    });

pub(super) static INTEGER: SimpleType =
    SimpleType::checked("a value of the XML Schema type integer", |value| {
        simple_types::signed_digits(value).is_some()
    });

pub(super) static NON_NEGATIVE_INTEGER: SimpleType = SimpleType::checked(
    "a value of the XML Schema type nonNegativeInteger",
    |value| {
        simple_types::signed_digits(value)
            .is_some_and(|(negative, digits)| !negative || is_zero(digits))
    },
);

pub(super) static POSITIVE_INTEGER: SimpleType =
    SimpleType::checked("a value of the XML Schema type positiveInteger", |value| {
        simple_types::signed_digits(value)
            .is_some_and(|(negative, digits)| !negative && !is_zero(digits))
    });

pub(super) static UNSIGNED_LONG: SimpleType =
    SimpleType::checked("a value of the XML Schema type unsignedLong", |value| {
        u64::from_text(value).is_some()
    });

/// `xs:base64Binary`, by the grammar of XML Schema Part 2, section 3.2.16:
/// groups of four characters of the base64 alphabet, the last of which may
/// end in padding, after a character whose bits beyond the data are 0.
pub(super) static BASE64_BINARY: SimpleType =
    SimpleType::checked("a value of the XML Schema type base64Binary", |value| {
        let characters: Vec<u8> = value
            .bytes()
            .filter(|byte| !crate::xml::is_whitespace(char::from(*byte)))
            .collect();
        let data = characters
            .strip_suffix(b"==")
            .or_else(|| characters.strip_suffix(b"="))
            .unwrap_or(&characters);
        let before_padding: &[u8] = match characters.len() - data.len() {
            0 => b"",
            1 => b"AEIMQUYcgkosw048",
            _ => b"AQgw",
        };
        characters.len().is_multiple_of(4)
            && data
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
            && (before_padding.is_empty()
                || data
                    .last()
                    .is_some_and(|last| before_padding.contains(last)))
    });

/// The type of the strings that a regular expression of XML Schema matches,
/// given after what they are, completing "expected ...". The expression is
/// read when a value is first matched.
macro_rules! pattern {
    ($expected:literal, $source:literal $(,)?) => {
        SimpleType::Pattern {
            expected: $expected,
            pattern: {
                static PATTERN: ::std::sync::LazyLock<$crate::pattern::RegularExpression> =
                    ::std::sync::LazyLock::new(|| {
                        $source.parse().expect("the schema's pattern is one")
                    });
                &PATTERN
            },
        }
    };
}

pub(super) use pattern;

impl SimpleType {
    pub(super) const fn checked(expected: &'static str, admits: fn(&str) -> bool) -> Self {
        Self::Checked { expected, admits }
    }

    /// The type of the lists of `min` items or more.
    pub(super) const fn list(item: &'static SimpleType, min: usize) -> Self {
        Self::List {
            item,
            min,
            max: usize::MAX,
        }
    }

    /// Whether `value`, as written, is in the type.
    pub(super) fn admits(&self, value: &str) -> bool {
        match self {
            Self::Checked { admits, .. } => admits(value),
            Self::Pattern { pattern, .. } => {
                let text: Vec<char> = value.chars().collect();
                ends(pattern, &text, BTreeSet::from([0])).contains(&text.len())
            }
            Self::Token(values) => {
                let value = simple_types::trimmed(value);
                values.split(' ').any(|named| named == value)
            }
            Self::Text(values) => values.split(' ').any(|named| named == value),
            Self::Identity(_) => NCNAME.admits(value),
            Self::List { item, min, max } => {
                let count = simple_types::tokens(value).count();
                (*min..=*max).contains(&count)
                    && simple_types::tokens(value).all(|value| item.admits(value))
            }
            Self::Union(members) => members.iter().any(|member| member.admits(value)),
        }
    }
}

/// What a valid value is, completing "expected ...".
impl fmt::Display for SimpleType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checked { expected, .. } | Self::Pattern { expected, .. } => {
                f.write_str(expected)
            }
            Self::Token(values) | Self::Text(values) => {
                let values: Vec<&str> = values.split(' ').collect();
                if values.len() > 1 {
                    f.write_str("one of ")?;
                }
                f.write_str(&series(&values))
            }
            Self::Identity(IdType::Id) => f.write_str("a value of the XML Schema type ID"),
            Self::Identity(_) => f.write_str("a value of the XML Schema type IDREF"),
            Self::List { item, min, max } => {
                f.write_str("a list of ")?;
                match (min, max) {
                    (min, max) if min == max => write!(f, "{min} values")?,
                    (0, _) => f.write_str("values")?,
                    _ => f.write_str("one or more values")?,
                }
                write!(f, ", each {item}")
            }
            Self::Union(members) => f.write_str(&series(members)),
        }
    }
}

/// The offsets in `text` at which a match of `pattern` that starts at one
/// of `starts` ends. Each part of the pattern follows an offset once, so the
/// work grows with the length of the text and not with the number of ways
/// to match it.
fn ends(pattern: &RegularExpression, text: &[char], starts: BTreeSet<usize>) -> BTreeSet<usize> {
    match pattern {
        RegularExpression::Class(class) => starts
            .into_iter()
            .filter(|&start| {
                text.get(start).is_some_and(|character| {
                    class
                        .ranges()
                        .any(|(first, last)| (first..=last).contains(character))
                })
            })
            .map(|start| start + 1)
            .collect(),
        RegularExpression::Sequence(pieces) => pieces
            .iter()
            .fold(starts, |starts, piece| ends(piece, text, starts)),
        RegularExpression::Choice(branches) => branches
            .iter()
            .flat_map(|branch| ends(branch, text, starts.clone()))
            .collect(),
        RegularExpression::Repeat {
            expression,
            min,
            max,
        } => {
            let mut reached = (0..*min).fold(starts, |starts, _| ends(expression, text, starts));
            let mut last = reached.clone();
            let mut count = *min;
            while !last.is_empty() && max.is_none_or(|max| count < max) {
                last = &ends(expression, text, last) - &reached;
                reached.extend(&last);
                count += 1;
            }
            reached
        }
    }
}

/// Whether an integer of these digits is zero.
fn is_zero(digits: &str) -> bool {
    digits.bytes().all(|digit| digit == b'0')
}

/// `items` as a series: `a`, `a or b`, or `a, b, or c`.
pub(super) fn series(items: &[impl fmt::Display]) -> String {
    let mut series = String::new();
    for (index, item) in items.iter().enumerate() {
        series += match (index, items.len() - index) {
            (0, _) => "",
            (1, 1) => " or ",
            (_, 1) => ", or ",
            _ => ", ",
        };
        series += &item.to_string();
    }
    series
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `xmllint`, by which `schema_tests` checks the other values of
    /// these types, is laxer or stricter than XML Schema Part 2.
    #[test]
    fn a_value_is_in_the_lexical_space_that_xml_schema_gives_its_type() {
        for (name, value_type, admitted, rejected) in [
            (
                "base64Binary",
                &BASE64_BINARY,
                ["", "TWFu", "TWE=", "TQ==", " TW F\nu "].as_slice(),
                ["TWF", "TQ=A", "TR==", "TWF=", "====", "TW_u"].as_slice(),
            ),
            (
                "unsignedLong",
                &UNSIGNED_LONG,
                &["+1", "-0", " 1 "],
                &["-1", "1.0", ""],
            ),
            ("NMTOKENS", &NMTOKENS, &["a", " a  1:b "], &["", " ", "a ,"]),
            (
                "QName",
                &QNAME,
                &["w", "ssml:w"],
                &["a:b:c", ":w", "a:", "1a"],
            ),
        ] {
            for value in admitted {
                assert!(value_type.admits(value), "{value:?} is of type {name}");
            }
            for value in rejected {
                assert!(!value_type.admits(value), "{value:?} is not of type {name}");
            }
        }
    }
}
