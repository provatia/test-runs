//! Text in one spelling, times as the API writes them, and text that an
//! exported file writes in a cell, which no spreadsheet program reads as a
//! formula.

use std::borrow::Cow;

use provatia_api::text::{TextError, as_seen, bounded};
use serde::{Deserialize, Deserializer};
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use unicode_normalization::{UnicodeNormalization, is_nfc};

/// The characters a spreadsheet program reads a cell that starts with as
/// a formula, but for the tab, the carriage return, and the line feed,
/// which no cell holds: `=`, `+`, `-`, `@`, and their full-width forms
/// (U+FF1D, U+FF0B, U+FF0D, U+FF20).
const FORMULA_STARTS: [char; 8] = [
    '=', '+', '-', '@', '\u{FF1D}', '\u{FF0B}', '\u{FF0D}', '\u{FF20}',
];

/// Why a text is not written in a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CellError {
    /// It is no text of one line within its bound.
    #[error(transparent)]
    Text(#[from] TextError),
    /// It starts as a spreadsheet program's formula does.
    #[error(
        "must not start with =, +, -, or @, or the full-width form of one, which a \
                 spreadsheet program reads as a formula"
    )]
    Formula,
}

/// `text` in Unicode Normalization Form C, in which characters that are
/// written in several ways, such as an accented letter as one code point or
/// as two, are written in one.
pub(crate) fn composed(text: &str) -> Cow<'_, str> {
    if is_nfc(text) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// `text` as names are held, [`as_seen`] and [`composed`].
pub(crate) fn name(text: &str) -> String {
    composed(&as_seen(text)).into_owned()
}

/// `text` as a candidate's reference and a staff member's email address are
/// held, by which one person is told from another: as a [`name`] is, without
/// any character that Unicode names `Default_Ignorable_Code_Point`, and with
/// a plain space for every other, so that two that look alike are one in
/// every script.
pub(crate) fn plain(text: &str) -> String {
    let spaced = |character: char| {
        if character.is_whitespace() && !character.is_control() {
            ' '
        } else {
            character
        }
    };
    let shown: String = text
        .chars()
        .filter(|&character| !is_ignorable(character))
        .map(spaced)
        .collect();
    name(&shown)
}

/// Whether `character` is one that Unicode 17.0 names
/// `Default_Ignorable_Code_Point` (`DerivedCoreProperties.txt`), which is
/// shown as nothing.
pub(crate) fn is_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{AD}'
            | '\u{34F}'
            | '\u{61C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Reads a query's parameter that is compared with names, as a [`name`] is
/// held.
///
/// # Errors
///
/// Returns the error of a parameter that is no text.
pub(crate) fn deserialize_name<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.as_deref().map(name))
}

/// Reads a query's parameter that is compared with references, as
/// [`plain`] text is held.
///
/// # Errors
///
/// Returns the error of a parameter that is no text.
pub(crate) fn deserialize_plain<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.as_deref().map(plain))
}

/// `time` as the API writes it.
///
/// # Panics
///
/// Panics when the year of `time` has more than four digits, which no time of
/// the database or the kernel has.
pub(crate) fn time(time: OffsetDateTime) -> String {
    time.format(&Rfc3339)
        .expect("a time of the database or the kernel has a year of four digits")
}

/// `text`, as a [`name`], when [`bounded`] accepts it and it does not start as
/// a formula, as `specs/platform/candidates` "Names and references are not
/// formulas" lists the characters one starts with.
///
/// # Errors
///
/// Refuses what [`bounded`] refuses, and text that starts as a formula.
pub(crate) fn cell(text: &str, max_characters: usize) -> Result<String, CellError> {
    let bounded = bounded(&name(text), max_characters)?;
    if starts_as_formula(&bounded) {
        Err(CellError::Formula)
    } else {
        Ok(bounded)
    }
}

/// Whether a spreadsheet program reads a cell that holds `text` as a
/// formula, for what it starts with.
pub(crate) fn starts_as_formula(text: &str) -> bool {
    text.starts_with(FORMULA_STARTS) || text.starts_with(['\t', '\r', '\n'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_held_in_one_spelling_and_bounded_in_it() {
        assert_eq!(cell("Rene\u{301}e", 5), Ok("Ren\u{e9}e".to_owned()));
        // What stands between a letter and its accent goes before they are
        // composed.
        assert_eq!(cell("Rene\u{200B}\u{301}e", 5), Ok("Ren\u{e9}e".to_owned()));
    }

    #[test]
    fn a_plain_text_holds_nothing_that_is_not_seen() {
        for written in [
            "80 02",
            " 80\u{A0}02\u{200B}",
            "8\u{200B}0 0\u{AD}2",
            "8\u{200D}0\u{200E} \u{202A}02\u{202C}",
            "80\u{3000}0\u{FE0E}2",
        ] {
            assert_eq!(plain(written), "80 02", "{written:?}");
        }
        assert_eq!(plain("e\u{200E}\u{301}"), "\u{e9}");
    }

    #[test]
    fn a_cell_starting_as_a_formula_is_refused_and_one_holding_its_characters_kept() {
        for formula in [
            "=HYPERLINK(\"https://elsewhere.example\")",
            "+1",
            "-1",
            "@SUM(A1)",
            "\u{FF1D}1",
            "\u{FF0B}1",
            "\u{FF0D}1",
            "\u{FF20}1",
            " =1+1",
        ] {
            assert_eq!(cell(formula, 200), Err(CellError::Formula), "{formula:?}");
        }
        for start in ['\t', '\r', '\n'] {
            assert_eq!(
                cell(&format!("{start}x"), 200),
                Err(TextError::Character(start).into())
            );
        }
        assert_eq!(cell("2027-0042", 100), Ok("2027-0042".to_owned()));
        assert_eq!(cell("Ani = Budi", 200), Ok("Ani = Budi".to_owned()));
    }
}
