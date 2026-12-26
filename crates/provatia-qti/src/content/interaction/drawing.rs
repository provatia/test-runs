//! The drawing interaction, through which the candidate draws on an image.

use super::{Graphic, Prompt};
use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::Identifier;

/// A `qti-drawing-interaction`: the candidate draws on an image, and the
/// response is a file of the image's format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawingInteraction {
    /// The response variable that holds the file of the drawing.
    pub response_identifier: Identifier,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction on what to draw.
    pub prompt: Option<Prompt>,
    /// The image drawn on.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

element!(part DrawingInteraction at location = "qti-drawing-interaction" [
    response_identifier, ..attributes
] { prompt, graphic });
