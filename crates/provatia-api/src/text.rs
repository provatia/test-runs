//! Text that a client gives, such as a name, a title, or a comment, bounded
//! in characters and without the control characters its kind does not hold.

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
    /// It holds this control character.
    #[error("must not hold the control character U+{:04X}", u32::from(*.0))]
    ControlCharacter(char),
}

/// `text`, of one line, such as a name or a title, when it has 1 to
/// `max_characters` characters, none of them a control character: one of
/// Unicode's general category Cc, of which PostgreSQL stores no U+0000.
///
/// # Errors
///
/// Refuses text of another length, or that holds a control character.
///
/// # Examples
///
/// ```
/// use provatia_api::text::{TextError, bounded};
///
/// assert_eq!(bounded("Physics", 200), Ok("Physics".to_owned()));
/// assert_eq!(bounded("Physics\n", 200), Err(TextError::ControlCharacter('\n')));
/// ```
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
///
/// # Examples
///
/// ```
/// use provatia_api::text::bounded_lines;
///
/// assert!(bounded_lines("Left at 09:14.\nBack at 09:20.", 1000).is_ok());
/// ```
pub fn bounded_lines(text: &str, max_characters: usize) -> Result<String, TextError> {
    check_length(text, max_characters)?;
    check_controls(text, &['\t', '\n', '\r'])?;
    Ok(text.to_owned())
}

/// Checks that `text`, of one line, holds no control character, as a text
/// searched for among texts [`bounded`] accepted.
///
/// # Errors
///
/// Refuses text that holds a control character.
///
/// # Examples
///
/// ```
/// assert!(provatia_api::text::check_one_line("Budi\tSantoso").is_err());
/// ```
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
}
