//! The text entry and extended text interactions, through which the
//! candidate types a response.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical, qti_enumeration};

qti_enumeration! {
    /// The format of the text an extended text interaction captures, which
    /// response processing reads its response in.
    TextFormat {
        /// Unstructured text.
        Plain = "plain",
        /// Text rendered as an HTML `pre` element renders it, whose
        /// whitespace must be preserved.
        Preformatted = "preformatted",
        /// Structured text, whose value is XHTML markup.
        Xhtml = "xhtml",
    }
}

/// A `qti-text-entry-interaction`: the candidate types a short text within a
/// line of content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEntryInteraction {
    /// The response variable that holds the text entered, or the number
    /// it is read as when the variable is numeric.
    pub response_identifier: Identifier,
    /// The number base in which a numeric response is entered; absent means
    /// 10.
    pub base: Option<Lexical<i32>>,
    /// A response variable of base type string that receives the text as
    /// entered, when `response_identifier` is numeric.
    pub string_identifier: Option<Identifier>,
    /// The length of the expected response in characters, a hint for the
    /// size of the entry box.
    pub expected_length: Option<Lexical<u64>>,
    /// An XML Schema regular expression a valid response matches.
    pub pattern_mask: Option<String>,
    /// The text the entry box presents while it is empty.
    pub placeholder_text: Option<String>,
    /// The format of the text, which response processing reads it in.
    pub format: Option<String>,
    /// The message shown when the response does not match `pattern_mask`.
    pub data_patternmask_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where it was read from.
    pub location: Location,
}

element!(part TextEntryInteraction at location = "qti-text-entry-interaction" [
    response_identifier, base, string_identifier, expected_length, pattern_mask, placeholder_text,
    format, data_patternmask_message, ..attributes
] {});

/// A `qti-extended-text-interaction`: the candidate types one or more
/// longer texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendedTextInteraction {
    /// The response variable that holds the text written, or the number
    /// it is read as when the variable is numeric.
    pub response_identifier: Identifier,
    /// The number base in which a numeric response is entered; absent means
    /// 10.
    pub base: Option<Lexical<i32>>,
    /// A response variable of base type string that receives the text as
    /// entered, when `response_identifier` is numeric.
    pub string_identifier: Option<Identifier>,
    /// The length of each expected text in characters, a hint for the size
    /// of the entry box.
    pub expected_length: Option<Lexical<u64>>,
    /// An XML Schema regular expression a valid response matches.
    pub pattern_mask: Option<String>,
    /// The text the entry box presents while it is empty.
    pub placeholder_text: Option<String>,
    /// The number of separate texts accepted, for a response variable that
    /// holds several.
    pub max_strings: Option<Lexical<u64>>,
    /// The number of non-empty texts a valid response needs; absent means
    /// 0.
    pub min_strings: Option<Lexical<u64>>,
    /// The number of lines of the expected response, a hint for the size of
    /// the entry box.
    pub expected_lines: Option<Lexical<u64>>,
    /// The format of the text; absent means plain text.
    pub format: Option<TextFormat>,
    /// The message shown when the response does not match `pattern_mask`.
    pub data_patternmask_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the text answers.
    pub prompt: Option<Prompt>,
    /// Where it was read from.
    pub location: Location,
}

element!(part ExtendedTextInteraction at location = "qti-extended-text-interaction" [
    response_identifier, base, string_identifier, expected_length, pattern_mask, placeholder_text,
    max_strings, min_strings, expected_lines, format, data_patternmask_message, ..attributes
] { prompt });
