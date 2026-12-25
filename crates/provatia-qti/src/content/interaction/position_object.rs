//! The position object interaction and the stage it places images on.

use super::Graphic;
use crate::content::CommonAttributes;
use crate::diagnostics::Location;
use crate::element::element;
use crate::simple_types::{ExtensionAttribute, Identifier, Lexical};

/// A `qti-position-object-stage`: an image on which the candidate places
/// the images of its position object interactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionObjectStage {
    /// Its identifier, unique in the document.
    pub id: Option<Identifier>,
    /// Its further attributes, such as `data-*` attributes, kept as written.
    pub extensions: Vec<ExtensionAttribute>,
    /// The image the images are placed on.
    pub graphic: Graphic,
    /// The interactions whose images are placed on the stage.
    pub interactions: Vec<PositionObjectInteraction>,
}

element!(part PositionObjectStage = "qti-position-object-stage" [
    id, ..extensions
] { graphic, #[non_empty] interactions });

/// A `qti-position-object-interaction`: the candidate places an image on
/// the image of its stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionObjectInteraction {
    /// The response variable the interaction sets, to the points of the
    /// stage where the image's centre is placed.
    pub response_identifier: Identifier,
    /// The point of the image treated as its centre, as horizontal and
    /// vertical offsets from its top left corner; absent means the centre of
    /// its bounding rectangle.
    pub center_point: Option<Lexical<Vec<i32>>>,
    /// The number of places a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of places the image may be put, 0 meaning no limit; absent
    /// means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The image the candidate places.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

element!(part PositionObjectInteraction at location = "qti-position-object-interaction" [
    response_identifier, center_point, min_choices, max_choices, ..attributes
] { graphic });

impl PositionObjectInteraction {
    /// The number of places the image may be put, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }
}
