//! Identifiers, lists of them, and references to IDs.

use std::fmt;
use std::str::FromStr;
use thiserror::Error;

use super::number::{Canonical, Sealed};
use super::{list, trimmed, write_list};
use crate::read::FromText;

/// The maximum length of an [`Identifier`] in UTF-8. A diagnostic of one
/// element may name another by its identifier, and a test names an item's
/// variable by an identifier whose every period may end the item reference's,
/// so the limit bounds both by the number of elements. It counts bytes, as a
/// database bounds the key of an index.
const MAX_IDENTIFIER_BYTES: usize = 1_024;

/// A QTI identifier: an XML `NCName` of at most 1,024 bytes in UTF-8, such
/// as `RESPONSE` or `ChoiceA`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identifier(String);

impl Identifier {
    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// An identifier written in code, such as `RESPONSE`.
    ///
    /// ```
    /// assert_eq!(provatia_qti::Identifier::from_static("SCORE").as_str(), "SCORE");
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if `text` is not an identifier.
    #[must_use]
    pub fn from_static(text: &'static str) -> Self {
        text.parse()
            .unwrap_or_else(|error| panic!("{text:?}: {error}"))
    }

    /// The identifier an attribute value of type `xs:NCName` holds: the
    /// schema collapses the value's whitespace, so whitespace around the name
    /// is not part of it.
    ///
    /// # Errors
    ///
    /// Returns [`IdentifierError`] if the value without its surrounding
    /// whitespace is not an `NCName`.
    pub fn from_xml(value: &str) -> Result<Self, IdentifierError> {
        trimmed(value).parse()
    }

    /// This identifier followed by a hyphen and `number`, such as `item-1`,
    /// which is an `NCName` since an `NCName` may continue with both.
    ///
    /// ```
    /// let item = provatia_qti::Identifier::from_static("item");
    /// assert_eq!(item.numbered(1).as_str(), "item-1");
    /// ```
    #[must_use]
    pub fn numbered(&self, number: usize) -> Self {
        Self(format!("{}-{number}", self.0))
    }
}

impl FromStr for Identifier {
    type Err = IdentifierError;

    /// Accepts an `NCName` of XML Namespaces 1.0: a name of XML 1.0, fifth
    /// edition, without `:`. It starts with a letter or `_` and continues
    /// with letters, digits, combining marks, `.`, `-`, `_`, and `·`, to at
    /// most 1,024 bytes in UTF-8.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::try_from(text.to_owned())
    }
}

impl TryFrom<String> for Identifier {
    type Error = IdentifierError;

    /// Accepts what [`Identifier::from_str`] accepts, keeping `text`'s
    /// buffer.
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() <= MAX_IDENTIFIER_BYTES && is_ncname(&text) {
            Ok(Self(text))
        } else {
            Err(IdentifierError)
        }
    }
}

impl serde::Serialize for Identifier {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Identifier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|error| serde::de::Error::custom(format!("{text:?}: {error}")))
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromText for Identifier {
    const EXPECTED: &'static str = "an identifier, an XML NCName such as RESPONSE";

    fn from_text(text: &str) -> Option<Self> {
        // `IdentifierError` holds nothing; the caller reports the text with
        // what `EXPECTED` describes.
        Identifier::from_xml(text).ok()
    }
}

impl Sealed for Identifier {}

impl Canonical for Identifier {
    fn canonical(&self) -> String {
        self.0.clone()
    }
}

/// A space-separated list of identifiers, such as the categories of an item
/// reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identifiers(pub Vec<Identifier>);

impl FromText for Identifiers {
    const EXPECTED: &'static str = "a space-separated list of identifiers";

    fn from_text(text: &str) -> Option<Self> {
        list(text).map(Identifiers)
    }
}

impl fmt::Display for Identifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_list(f, &self.0)
    }
}

/// An `xs:IDREFS`: a space-separated list of one or more identifiers, each
/// the `id` of another element of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdReferences(pub Vec<Identifier>);

impl FromText for IdReferences {
    const EXPECTED: &'static str = "a space-separated list of one or more identifiers";

    fn from_text(text: &str) -> Option<Self> {
        Identifiers::from_text(text)
            .filter(|identifiers| !identifiers.0.is_empty())
            .map(|identifiers| IdReferences(identifiers.0))
    }
}

impl fmt::Display for IdReferences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_list(f, &self.0)
    }
}

/// The text is not a QTI identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a QTI identifier")]
pub struct IdentifierError;

/// Whether `text` is an `NCName`: an XML 1.0 name, fifth edition, without
/// `:` (XML Namespaces 1.0, production 4).
pub(crate) fn is_ncname(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(is_name_start) && characters.all(is_name_continuation)
}

/// Whether `character` may start an `NCName`: `NameStartChar` of XML 1.0,
/// fifth edition, production 4, other than `:`.
fn is_name_start(character: char) -> bool {
    matches!(character,
        'A'..='Z'
        | '_'
        | 'a'..='z'
        | '\u{C0}'..='\u{D6}'
        | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}'
        | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}'
        | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}'
        | '\u{FDF0}'..='\u{FFFD}'
        | '\u{10000}'..='\u{EFFFF}')
}

/// Whether `character` may continue an `NCName`: `NameChar` of XML 1.0,
/// fifth edition, production 4a, other than `:`.
pub(crate) fn is_name_continuation(character: char) -> bool {
    is_name_start(character)
        || matches!(
            character,
            '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_ncnames() {
        for name in ["A", "_a", "e\u{301}", "a·b", "a-b.c_d", "Ω", "a\u{203F}b"] {
            assert!(name.parse::<Identifier>().is_ok(), "{name:?}");
        }
        for name in [
            "", "ªb", "a²", "1a", "-a", ".a", "·a", "\u{301}e", "a:b", "a b", "a\u{A0}",
        ] {
            assert!(name.parse::<Identifier>().is_err(), "{name:?}");
        }
    }

    /// qti/content-model#Identifier too long
    #[test]
    fn an_identifier_has_at_most_1024_bytes() {
        let item = |identifier: &str| {
            crate::AssessmentItem::read(&format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"{identifier}\" title=\"t\" time-dependent=\"false\"/>"
            ))
        };
        let longest = "é".repeat(512);
        item(&longest).expect("the identifier is within the limit");
        let longer = format!("{longest}é");
        assert_eq!(
            item(&longer)
                .expect_err("the identifier is beyond the limit")
                .to_string(),
            format!(
                "1:74: attribute identifier of qti-assessment-item is \"{}\"; expected {}",
                crate::excerpt(&longer),
                Identifier::EXPECTED
            )
        );
    }
}
