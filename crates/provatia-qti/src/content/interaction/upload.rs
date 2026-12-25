//! The upload interaction, through which the candidate responds with a
//! file.

use super::Prompt;
use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{Identifier, Lexical, MimeType};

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

element!(part UploadInteraction at location = "qti-upload-interaction" [
    response_identifier, mime_types = "type", ..attributes
] { prompt });
