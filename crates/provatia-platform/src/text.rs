//! Text a staff member gives, such as a name, a title, or a comment,
//! bounded in characters and without the control characters its kind does
//! not hold, and text an exported file writes in a cell, which no
//! spreadsheet program reads as a formula.

use std::borrow::Cow;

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

/// Text its kind does not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TextError {
    /// It has no character, or more than its bound.
    #[error("must have 1 to {max_characters} characters")]
    Length {
        /// The characters the text holds at most.
        max_characters: usize,
    },
    /// It holds this control character.
    #[error("must not hold the control character U+{:04X}", u32::from(*.0))]
    ControlCharacter(char),
    /// It starts as a spreadsheet program's formula does.
    #[error(
        "must not start with =, +, -, or @, or the full-width form of one, which a \
                 spreadsheet program reads as a formula"
    )]
    Formula,
}

/// `text`, of one line, such as a name or a title, when it has 1 to
/// `max_characters` characters, none of them a control character: one of
/// Unicode's general category Cc, of which PostgreSQL stores no U+0000.
///
/// # Errors
///
/// Refuses text of another length, or that holds a control character.
pub fn bounded(text: &str, max_characters: usize) -> Result<String, TextError> {
    check_length(text, max_characters)?;
    check_one_line(text)?;
    Ok(text.to_owned())
}

/// `text`, which may have several lines, such as a comment, when it has 1
/// to `max_characters` characters, none of them a control character but
/// tabs, line feeds, and carriage returns.
///
/// # Errors
///
/// Refuses text of another length, or that holds another control
/// character.
pub fn bounded_lines(text: &str, max_characters: usize) -> Result<String, TextError> {
    check_length(text, max_characters)?;
    check_controls(text, &['\t', '\n', '\r'])?;
    Ok(text.to_owned())
}

/// `text` in Unicode Normalization Form C, in which characters that are
/// written in several ways, such as an accented letter as one code point or
/// as two, are written in one.
#[must_use]
pub fn composed(text: &str) -> Cow<'_, str> {
    if is_nfc(text) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

/// Reads a query's parameter that is compared with text held [`composed`],
/// in that form.
///
/// # Errors
///
/// Returns the error of a parameter that is no text.
pub fn deserialize_composed<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.map(|text| composed(&text).into_owned()))
}

/// `time` as the API writes it.
///
/// # Panics
///
/// Panics when the year of `time` has more than four digits, which no time of
/// the database or the kernel has.
#[must_use]
pub fn time(time: OffsetDateTime) -> String {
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
pub fn cell(text: &str, max_characters: usize) -> Result<String, TextError> {
    let bounded = bounded(&composed(text), max_characters)?;
    if starts_as_formula(&bounded) {
        Err(TextError::Formula)
    } else {
        Ok(bounded)
    }
}

/// Whether a spreadsheet program reads a cell that holds `text` as a
/// formula, for what it starts with.
#[must_use]
pub fn starts_as_formula(text: &str) -> bool {
    text.starts_with(FORMULA_STARTS) || text.starts_with(['\t', '\r', '\n'])
}

/// Checks that `text`, of one line, holds no control character, as a text
/// searched for among texts [`bounded`] accepted.
///
/// # Errors
///
/// Refuses text that holds a control character.
pub fn check_one_line(text: &str) -> Result<(), TextError> {
    check_controls(text, &[])
}

/// Refuses `text` of no character, or of more than `max_characters`.
fn check_length(text: &str, max_characters: usize) -> Result<(), TextError> {
    if (1..=max_characters).contains(&text.chars().count()) {
        Ok(())
    } else {
        Err(TextError::Length { max_characters })
    }
}

/// Refuses `text` when it holds a control character that is none of
/// `held`.
fn check_controls(text: &str, held: &[char]) -> Result<(), TextError> {
    match text
        .chars()
        .find(|character| character.is_control() && !held.contains(character))
    {
        Some(character) => Err(TextError::ControlCharacter(character)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_has_1_character_to_its_bound_counted_in_characters() {
        let refused = TextError::Length { max_characters: 3 };
        assert_eq!(bounded("ééé", 3), Ok("ééé".to_owned()));
        assert_eq!(bounded("abcd", 3), Err(refused));
        assert_eq!(bounded("", 3), Err(refused));
        assert_eq!(bounded_lines("", 3), Err(refused));
        assert_eq!(refused.to_string(), "must have 1 to 3 characters");
    }

    #[test]
    fn a_cell_is_held_in_one_spelling_and_bounded_in_it() {
        assert_eq!(cell("Rene\u{301}e", 5), Ok("Ren\u{e9}e".to_owned()));
        assert_eq!(composed("Ren\u{e9}e"), composed("Rene\u{301}e"));
    }

    #[test]
    fn only_text_of_several_lines_holds_tabs_and_line_breaks_and_none_another_control_character() {
        for character in ['\0', '\u{1B}', '\u{7F}', '\u{85}'] {
            let text = format!("Budi{character}Santoso");
            let refused = Err(TextError::ControlCharacter(character));
            assert_eq!(bounded(&text, 200), refused);
            assert_eq!(bounded_lines(&text, 200), refused);
            assert_eq!(check_one_line(&text), refused.map(drop));
        }
        for character in ['\t', '\n', '\r'] {
            let text = format!("Budi{character}Santoso");
            assert_eq!(
                bounded(&text, 200),
                Err(TextError::ControlCharacter(character))
            );
            assert_eq!(bounded_lines(&text, 200), Ok(text));
        }
        assert_eq!(
            TextError::ControlCharacter('\0').to_string(),
            "must not hold the control character U+0000"
        );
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
        ] {
            assert_eq!(cell(formula, 200), Err(TextError::Formula), "{formula:?}");
        }
        for start in ['\t', '\r', '\n'] {
            assert_eq!(
                cell(&format!("{start}x"), 200),
                Err(TextError::ControlCharacter(start))
            );
        }
        assert_eq!(cell("2027-0042", 100), Ok("2027-0042".to_owned()));
        assert_eq!(cell("Ani = Budi", 200), Ok("Ani = Budi".to_owned()));
    }
}
