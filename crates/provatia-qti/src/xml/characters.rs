//! The characters and names that XML 1.0 and XML Namespaces 1.0 admit.

use std::borrow::Cow;

use super::MAX_NAME_CHARACTERS;
use super::position::advanced;
use crate::diagnostics::{Diagnostic, Position};
use crate::simple_types::is_ncname;

/// The XML characters, from the first to the last of each range: production 2
/// of XML 1.0, `Char`, which its second and fifth editions give alike.
pub(crate) const CHARACTERS: [(char, char); 5] = [
    ('\u{9}', '\u{A}'),
    ('\u{D}', '\u{D}'),
    ('\u{20}', '\u{D7FF}'),
    ('\u{E000}', '\u{FFFD}'),
    ('\u{10000}', '\u{10FFFF}'),
];

/// Whether `character` is an XML character, one of production 2 of XML 1.0,
/// `Char`.
#[must_use]
pub fn is_char(character: char) -> bool {
    CHARACTERS
        .iter()
        .any(|&(first, last)| (first..=last).contains(&character))
}

/// `text` with U+FFFD in the place of each character that XML does not
/// admit, such as one a candidate pasted into an answer, which no document
/// can hold, escaped or not.
///
/// ```
/// use provatia_qti::xml::replace_inadmissible;
///
/// assert_eq!(replace_inadmissible("Io\u{B}Europa"), "Io\u{FFFD}Europa");
/// ```
#[must_use]
pub fn replace_inadmissible(text: &str) -> Cow<'_, str> {
    if text.chars().all(is_char) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.replace(|character| !is_char(character), "\u{FFFD}"))
    }
}

/// Whether `text` has more than `limit` characters, read no further than
/// that.
pub(crate) fn has_more_characters_than(text: &str, limit: usize) -> bool {
    text.chars().nth(limit).is_some()
}

/// Whether `character` is XML whitespace: space, tab, carriage return, or
/// line feed (XML 1.0, production 3).
pub(crate) fn is_whitespace(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n')
}

/// The diagnostic of a violation of a well-formedness constraint.
pub(super) fn not_well_formed(position: Position, violation: &str) -> Diagnostic {
    Diagnostic::new(
        position,
        format!("the document is not well-formed XML: {violation}"),
    )
}

/// Checks that `text`, which begins at `position`, holds only characters
/// that match `Char` (XML 1.0, production 2), locating the first that does
/// not.
pub(super) fn characters(text: &str, position: Position) -> Result<(), Diagnostic> {
    match text
        .char_indices()
        .find(|(_, character)| !is_char(*character))
    {
        Some((index, character)) => Err(not_well_formed(
            advanced(position, &text[..index]),
            &format!("U+{:04X} is not an XML character", u32::from(character)),
        )),
        None => Ok(()),
    }
}

/// Checks character data as written, which begins at `position`: its
/// characters, and the absence of `]]>`, which production 14 of XML 1.0,
/// `CharData`, excludes.
pub(super) fn character_data(text: &str, position: Position) -> Result<(), Diagnostic> {
    characters(text, position)?;
    match text.find("]]>") {
        Some(index) => Err(not_well_formed(
            advanced(position, &text[..index]),
            "character data holds ]]>",
        )),
        None => Ok(()),
    }
}

/// Checks that the name of an element or attribute as written is a
/// `QName` of XML Namespaces 1.0 (production 7): an `NCName`, or two
/// joined by `:`, within [`MAX_NAME_CHARACTERS`].
pub(super) fn qualified_name(name: &str, kind: &str, position: Position) -> Result<(), Diagnostic> {
    within_limit(name, &format!("an {kind}"), position)?;
    let mut parts = name.splitn(2, ':');
    if parts.all(is_ncname) {
        Ok(())
    } else {
        Err(not_well_formed(
            position,
            &format!("the {kind} name {name} is not an XML qualified name"),
        ))
    }
}

/// Checks that `name`, the name of `what`, is within
/// [`MAX_NAME_CHARACTERS`].
pub(super) fn within_limit(name: &str, what: &str, position: Position) -> Result<(), Diagnostic> {
    if has_more_characters_than(name, MAX_NAME_CHARACTERS) {
        return Err(Diagnostic::new(
            position,
            format!("the name of {what} has more than {MAX_NAME_CHARACTERS} characters"),
        ));
    }
    Ok(())
}
