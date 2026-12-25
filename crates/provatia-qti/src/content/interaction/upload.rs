//! The upload interaction, through which the candidate responds with a
//! file.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::content::walk::walk_fields;
use crate::diagnostics::Location;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical, MimeType};
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

/// A `qti-upload-interaction`: the candidate uploads a file they have
/// prepared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadInteraction {
    /// The response variable that holds the file uploaded.
    pub response_identifier: Identifier,
    /// The media types the file is expected to have, written as `type`.
    pub mime_types: Option<Lexical<Vec<MimeType>>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction on what file to upload.
    pub prompt: Option<Prompt>,
    /// Where it was read from.
    pub location: Location,
}

impl UploadInteraction {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let response_identifier = attributes.required(reporter, "response-identifier");
        let mime_types = attributes.optional(reporter, "type");
        let common = CommonAttributes::read(reporter, attributes);
        let mut children = Children::new(reporter, element);
        let prompt = children.read_optional(reporter, "qti-prompt", Prompt::read);
        children.finish(reporter);
        Ok(Self {
            response_identifier: response_identifier?,
            mime_types: mime_types?,
            attributes: common?,
            prompt: prompt?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for UploadInteraction {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("response-identifier", &self.response_identifier)
            .with_optional("type", self.mime_types.as_ref());
        writer.elements(
            "qti-upload-interaction",
            self.attributes.written(attributes),
            |writer| write::each(writer, self.prompt.as_slice()),
        );
    }
}

walk_fields!(part UploadInteraction { prompt });
