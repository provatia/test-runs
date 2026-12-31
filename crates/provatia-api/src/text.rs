//! Text that a client gives, such as a name, a title, or a comment, bounded
//! in characters and without the control characters its kind does not hold,
//! nor the two others that no XML document holds.

use thiserror::Error;

/// Why a text is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TextError {
    /// It has no character, or more than its bound.
    #[error("must have 1 to {max_characters} characters")]
    Length {
        /// The characters the text holds at most.
        max_characters: usize,
    },
    /// It holds this character.
    #[error("must not hold the character U+{:04X}", u32::from(*.0))]
    Character(char),
}

/// `text`, of one line, such as a name or a title, [`trimmed`], when it then
/// has 1 to `max_characters` characters, none of them a control character, one
/// of Unicode's general category Cc, of which PostgreSQL stores no U+0000, nor
/// U+FFFE or U+FFFF, which no XML document holds.
///
/// # Errors
///
/// Refuses text of another length, or that holds a control character.
pub fn bounded(text: &str, max_characters: usize) -> Result<String, TextError> {
    let text = trimmed(text);
    check_length(text, max_characters)?;
    check_one_line(text)?;
    Ok(text.to_owned())
}

/// The characters without a width that shape the letters beside them.
const JOINERS: [char; 2] = ['\u{200C}', '\u{200D}'];

/// The control characters that a text of several lines holds.
const OF_LINES: [char; 3] = ['\t', '\n', '\r'];

/// `text` without what shows nothing at its ends, so that two names that look
/// alike are one: white space, and the characters without a width that a copy
/// from a page or a spreadsheet brings. A control character stays, to be
/// refused, and so does a joiner, which shapes the letter before it, unless
/// nothing else stands there.
#[must_use]
pub fn trimmed(text: &str) -> &str {
    without_ends(text, shows_nothing)
}

/// `text` without the characters at its ends that `are_nothing`, and empty
/// where joiners alone are left of it.
fn without_ends(text: &str, are_nothing: impl Fn(char) -> bool) -> &str {
    let shown = text.trim_matches(are_nothing);
    if shown.trim_matches(JOINERS).is_empty() {
        ""
    } else {
        shown
    }
}

/// Whether `character` is white space, but for a control character, or has no
/// width and shapes no letter, of what Unicode names
/// `Default_Ignorable_Code_Point`.
fn shows_nothing(character: char) -> bool {
    (character.is_whitespace() && !character.is_control())
        || matches!(
            character,
            '\u{AD}'
                | '\u{61C}'
                | '\u{200B}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
        )
}

/// `text`, which may have several lines, such as a comment, [`trimmed`] and
/// without tabs and line breaks at its ends, when it then has 1 to
/// `max_characters` characters, none of them a control character but tabs, line
/// feeds, and carriage returns, nor U+FFFE or U+FFFF.
///
/// # Errors
///
/// Refuses text of another length, or that holds another control
/// character.
pub fn bounded_lines(text: &str, max_characters: usize) -> Result<String, TextError> {
    let is_nothing = |character| shows_nothing(character) || OF_LINES.contains(&character);
    let text = without_ends(text, is_nothing);
    check_length(text, max_characters)?;
    check_controls(text, &OF_LINES)?;
    Ok(text.to_owned())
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

/// Refuses `text` when it holds a control character that is none of `held`,
/// or U+FFFE or U+FFFF.
fn check_controls(text: &str, held: &[char]) -> Result<(), TextError> {
    let is_refused = |character: &char| {
        (character.is_control() && !held.contains(character))
            || matches!(character, '\u{FFFE}' | '\u{FFFF}')
    };
    match text.chars().find(is_refused) {
        Some(character) => Err(TextError::Character(character)),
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
    fn a_text_of_one_line_loses_what_shows_nothing_at_its_ends_and_is_refused_without_more() {
        for written in [
            "C-1 ",
            " C-1",
            "\u{A0}C-1",
            "C-1\u{200B}",
            "\u{202A}C-1\u{202C}",
        ] {
            assert_eq!(bounded(written, 3), Ok("C-1".to_owned()), "{written:?}");
        }
        for blank in ["   ", "\u{200B}", "\u{FEFF} \u{200D}"] {
            let refused = Err(TextError::Length { max_characters: 3 });
            assert_eq!(bounded(blank, 3), refused, "{blank:?}");
        }
        // A joiner makes the last letter another in Malayalam.
        let name = "\u{D05}\u{D28}\u{D3F}\u{D32}\u{D4D}\u{200D}";
        assert_eq!(bounded(name, 200), Ok(name.to_owned()));
        assert_eq!(bounded("Year 12", 200), Ok("Year 12".to_owned()));
        let refused = Err(TextError::Character('\n'));
        assert_eq!(bounded(" C-1\n", 200), refused);
    }

    #[test]
    fn a_text_of_several_lines_loses_the_line_breaks_at_its_ends_and_is_refused_without_more() {
        let text = "Phone under the desk.\n\n\tTaken at 9:20.";
        assert_eq!(
            bounded_lines(&format!("\n {text} \r\n"), 200),
            Ok(text.to_owned())
        );
        let refused = Err(TextError::Length {
            max_characters: 200,
        });
        for blank in [" ", "\r\n", "\n\u{200B}\t\u{200D}"] {
            assert_eq!(bounded_lines(blank, 200), refused, "{blank:?}");
        }
    }

    #[test]
    fn only_text_of_several_lines_holds_tabs_and_line_breaks_and_none_another_control_character() {
        for character in ['\0', '\u{1B}', '\u{7F}', '\u{85}', '\u{FFFE}', '\u{FFFF}'] {
            let text = format!("Budi{character}Santoso");
            let refused = Err(TextError::Character(character));
            assert_eq!(bounded(&text, 200), refused);
            assert_eq!(bounded_lines(&text, 200), refused);
            assert_eq!(check_one_line(&text), refused.map(drop));
        }
        for character in OF_LINES {
            let text = format!("Budi{character}Santoso");
            assert_eq!(bounded(&text, 200), Err(TextError::Character(character)));
            assert_eq!(bounded_lines(&text, 200), Ok(text));
        }
        assert_eq!(
            TextError::Character('\0').to_string(),
            "must not hold the character U+0000"
        );
    }
}
