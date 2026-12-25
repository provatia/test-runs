//! Text in one spelling, times as the API writes them, and text that an
//! exported file writes in a cell, which no spreadsheet program reads as a
//! formula.

use std::borrow::Cow;

use provatia_api::text::{TextError, bounded, trimmed};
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

/// Reads a query's parameter that is compared with names, [`trimmed`] and
/// [`composed`] as they are held.
///
/// # Errors
///
/// Returns the error of a parameter that is no text.
pub(crate) fn deserialize_composed<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.map(|text| composed(trimmed(&text)).into_owned()))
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

/// `text`, [`composed`], when [`bounded`] accepts it and it does not start as a formula,
/// as `specs/platform/candidates` "Names and references are not formulas"
/// lists the characters one starts with.
///
/// # Errors
///
/// Refuses what [`bounded`] refuses, and text that starts as a formula.
pub(crate) fn cell(text: &str, max_characters: usize) -> Result<String, CellError> {
    let bounded = bounded(&composed(text), max_characters)?;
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
        assert_eq!(composed("Ren\u{e9}e"), composed("Rene\u{301}e"));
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
                Err(TextError::ControlCharacter(start).into())
            );
        }
        assert_eq!(cell("2027-0042", 100), Ok("2027-0042".to_owned()));
        assert_eq!(cell("Ani = Budi", 200), Ok("Ani = Budi".to_owned()));
    }
}
