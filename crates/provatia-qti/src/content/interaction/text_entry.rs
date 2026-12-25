//! The text entry and extended text interactions, through which the
//! candidate types a response.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical, qti_enumeration};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl TextEntryInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let base = attributes.optional(reporter, "base");
        let string_identifier = attributes.optional(reporter, "string-identifier");
        let expected_length = attributes.optional(reporter, "expected-length");
        let pattern_mask = attributes.optional(reporter, "pattern-mask");
        let placeholder_text = attributes.optional(reporter, "placeholder-text");
        let format = attributes.optional(reporter, "format");
        let data_patternmask_message = attributes.optional(reporter, "data-patternmask-message");
        let common = CommonAttributes::read(reporter, attributes);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            base: base?,
            string_identifier: string_identifier?,
            expected_length: expected_length?,
            pattern_mask: pattern_mask?,
            placeholder_text: placeholder_text?,
            format: format?,
            data_patternmask_message: data_patternmask_message?,
            attributes: common?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TextEntryInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("base", self.base.as_ref())
            .with_optional("string-identifier", self.string_identifier.as_ref())
            .with_optional("expected-length", self.expected_length.as_ref())
            .with_optional("pattern-mask", self.pattern_mask.as_ref())
            .with_optional("placeholder-text", self.placeholder_text.as_ref())
            .with_optional("format", self.format.as_ref())
            .with_optional(
                "data-patternmask-message",
                self.data_patternmask_message.as_ref(),
            );
        writer.empty(
            "qti-text-entry-interaction",
            self.attributes.written(attributes),
        );
    }
}

walk_fields!(part TextEntryInteraction {});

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

impl ExtendedTextInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let base = attributes.optional(reporter, "base");
        let string_identifier = attributes.optional(reporter, "string-identifier");
        let expected_length = attributes.optional(reporter, "expected-length");
        let pattern_mask = attributes.optional(reporter, "pattern-mask");
        let placeholder_text = attributes.optional(reporter, "placeholder-text");
        let max_strings = attributes.optional(reporter, "max-strings");
        let min_strings = attributes.optional(reporter, "min-strings");
        let expected_lines = attributes.optional(reporter, "expected-lines");
        let format = attributes.optional(reporter, "format");
        let data_patternmask_message = attributes.optional(reporter, "data-patternmask-message");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            base: base?,
            string_identifier: string_identifier?,
            expected_length: expected_length?,
            pattern_mask: pattern_mask?,
            placeholder_text: placeholder_text?,
            max_strings: max_strings?,
            min_strings: min_strings?,
            expected_lines: expected_lines?,
            format: format?,
            data_patternmask_message: data_patternmask_message?,
            attributes: common?,
            prompt: prompt?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ExtendedTextInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("base", self.base.as_ref())
            .with_optional("string-identifier", self.string_identifier.as_ref())
            .with_optional("expected-length", self.expected_length.as_ref())
            .with_optional("pattern-mask", self.pattern_mask.as_ref())
            .with_optional("placeholder-text", self.placeholder_text.as_ref())
            .with_optional("max-strings", self.max_strings.as_ref())
            .with_optional("min-strings", self.min_strings.as_ref())
            .with_optional("expected-lines", self.expected_lines.as_ref())
            .with_optional("format", self.format)
            .with_optional(
                "data-patternmask-message",
                self.data_patternmask_message.as_ref(),
            );
        writer.elements(
            "qti-extended-text-interaction",
            self.attributes.written(attributes),
            |writer| write::each(writer, self.prompt.as_slice()),
        );
    }
}

walk_fields!(part ExtendedTextInteraction { prompt });
