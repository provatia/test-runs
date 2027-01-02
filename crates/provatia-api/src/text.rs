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

/// `text`, of one line, such as a name or a title, [`as_seen`], when it then
/// has 1 to `max_characters` characters, none of them a control character, one
/// of Unicode's general category Cc, of which PostgreSQL stores no U+0000, nor
/// U+FFFE or U+FFFF, which no XML document holds.
///
/// # Errors
///
/// Refuses text of another length, or that holds such a character.
pub fn bounded(text: &str, max_characters: usize) -> Result<String, TextError> {
    let text = as_seen(text);
    check_length(&text, max_characters)?;
    check_one_line(&text)?;
    Ok(text)
}

/// The characters without a width that shape the letters beside them.
const JOINERS: [char; 2] = ['\u{200C}', '\u{200D}'];

/// The control characters that a text of several lines holds.
const OF_LINES: [char; 3] = ['\t', '\n', '\r'];

/// `text`, of one line, as a reader sees it, so that two names that look alike
/// are one: without the characters without a width that a copy from a page or
/// a spreadsheet brings, without white space at its ends, and with one plain
/// space for that between two words, but for the ideographic space, which is
/// as wide as a letter. A joiner stays behind a letter that joins, and a mark
/// of direction between two others, since both change the look of some
/// scripts, and a control character stays, to be refused.
#[must_use]
pub fn as_seen(text: &str) -> String {
    let mut seen = String::with_capacity(text.len());
    for character in text.chars() {
        if is_blank(character) && character != '\u{3000}' {
            if !seen.ends_with(' ') {
                seen.push(' ');
            }
        } else if JOINERS.contains(&character) {
            if seen.ends_with(is_joined) {
                seen.push(character);
            }
        } else if !is_unseen(character) || directs(character) {
            seen.push(character);
        }
    }
    seen.trim_matches(shows_nothing).to_owned()
}

/// Whether `letter` is of a script without capitals: that of Persian or Hindi
/// joins its letters, and none with capitals does. An accent is of any script.
fn is_joined(letter: char) -> bool {
    !letter.is_ascii()
        && !letter.is_lowercase()
        && !letter.is_uppercase()
        && !matches!(letter, '\u{300}'..='\u{36F}')
}

/// Whether `character` shows nothing at the end of a text.
fn shows_nothing(character: char) -> bool {
    is_blank(character) || is_unseen(character)
}

/// Whether `character` is white space, but for a control character.
fn is_blank(character: char) -> bool {
    character.is_whitespace() && !character.is_control()
}

/// Whether `character` has no width and shapes no letter, of what Unicode
/// names `Default_Ignorable_Code_Point`.
fn is_unseen(character: char) -> bool {
    directs(character)
        || matches!(
            character,
            '\u{AD}' | '\u{200B}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
        )
}

/// Whether `character` is a mark of direction, of Unicode's `Bidi_Control`.
fn directs(character: char) -> bool {
    matches!(
        character,
        '\u{61C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// `text`, which may have several lines, such as a comment, without what shows
/// nothing at its ends, tabs and line breaks included, when it then has 1 to
/// `max_characters` characters, none of them a control character but tabs, line
/// feeds, and carriage returns, nor U+FFFE or U+FFFF.
///
/// # Errors
///
/// Refuses text of another length, or that holds such a character.
pub fn bounded_lines(text: &str, max_characters: usize) -> Result<String, TextError> {
    let is_nothing = |character| shows_nothing(character) || OF_LINES.contains(&character);
    let text = text.trim_matches(is_nothing);
    // A joiner shapes the letter before it, and alone shows nothing.
    let text = if text.trim_matches(JOINERS).is_empty() {
        ""
    } else {
        text
    };
    check_length(text, max_characters)?;
    check_controls(text, &OF_LINES)?;
    Ok(text.to_owned())
}

/// Checks that `text`, of one line, holds no character that [`bounded`]
/// refuses.
///
/// # Errors
///
/// Refuses text that holds one.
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
        let refused = Err(TextError::Character('\n'));
        assert_eq!(bounded(" C-1\n", 200), refused);
    }

    #[test]
    fn a_text_of_one_line_is_kept_as_a_reader_sees_it() {
        for (written, seen) in [
            ("Year 12", "Year 12"),
            ("Year\u{A0}12", "Year 12"),
            ("Year \u{200B}\u{2009} 12", "Year 12"),
            ("Ye\u{AD}ar\u{2060} 1\u{FEFF}2", "Year 12"),
            ("Year\u{200D} 12", "Year 12"),
            // As wide as the letters beside it.
            ("山田\u{3000}花子", "山田\u{3000}花子"),
            // Persian parts a word with the one joiner, and Sinhala and Bengali
            // join letters with the other.
            (
                "\u{645}\u{6CC}\u{200C}\u{631}\u{648}\u{645}",
                "\u{645}\u{6CC}\u{200C}\u{631}\u{648}\u{645}",
            ),
            (
                "\u{DC1}\u{DCA}\u{200D}\u{DBB}\u{DD3}",
                "\u{DC1}\u{DCA}\u{200D}\u{DBB}\u{DD3}",
            ),
            (
                "\u{9B0}\u{200D}\u{9CD}\u{9AF}\u{9BE}",
                "\u{9B0}\u{200D}\u{9CD}\u{9AF}\u{9BE}",
            ),
            // Its place is that of the letters before it, right to left.
            ("\u{5D0} C++\u{200E} \u{5D1}", "\u{5D0} C++\u{200E} \u{5D1}"),
        ] {
            assert_eq!(as_seen(written), seen, "{written:?}");
            assert_eq!(as_seen(seen), seen, "{seen:?}");
        }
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
