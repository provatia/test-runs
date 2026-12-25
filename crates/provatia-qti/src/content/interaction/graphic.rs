//! The graphic interactions, the image each presents, and the hotspots they
//! define on it.

use super::{AssociableAttributes, ChoiceAttributes, GapChoice, Prompt};
use crate::content::{CommonAttributes, Img, Object, Picture};
use crate::diagnostics::Location;
use crate::element::{element, elements};
use crate::simple_types::{Coords, Identifier, Lexical, Shape};

/// The image a graphic interaction, a drawing interaction, a select point
/// interaction, a position object interaction or stage, or an image that
/// fills a gap presents, given by one of three HTML elements; QTI 3.0.1
/// deprecates `object` for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Graphic {
    /// `img`.
    Img(Box<Img>),
    /// `object`.
    Object(Box<Object>),
    /// `picture`.
    Picture(Box<Picture>),
}

elements!(part Graphic, "an img, an object, or a picture" {
    Img = "img",
    Object = "object",
    Picture = "picture"
});

/// A `qti-hotspot-interaction`: the candidate selects areas of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotInteraction {
    /// The response variable that holds the identifiers of the areas
    /// selected.
    pub response_identifier: Identifier,
    /// The number of areas a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of areas the candidate may select, 0 meaning no limit; absent
    /// means 1.
    pub max_choices: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_choices` areas are selected.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_choices` areas are selected.
    pub data_max_selections_message: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question the areas answer.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them; an earlier area hides a later one it overlaps.
    pub choices: Vec<HotspotChoice>,
    /// Where it was read from.
    pub location: Location,
}

element!(part HotspotInteraction at location = "qti-hotspot-interaction" [
    response_identifier, min_choices, max_choices, data_min_selections_message,
    data_max_selections_message, ..attributes
] { prompt, graphic, #[non_empty] choices });

impl HotspotInteraction {
    /// The number of hotspots the candidate may select, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(1, |value| *value.value())
    }
}

/// A `qti-select-point-interaction`: the candidate selects points on an
/// image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectPointInteraction {
    /// The response variable that holds the points selected.
    pub response_identifier: Identifier,
    /// The number of points a valid response needs; absent means 0.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of points the candidate may select, 0 meaning no limit;
    /// absent means 0.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction on what to select on the image.
    pub prompt: Option<Prompt>,
    /// The image the points are selected on.
    pub graphic: Graphic,
    /// Where it was read from.
    pub location: Location,
}

element!(part SelectPointInteraction at location = "qti-select-point-interaction" [
    response_identifier, min_choices, max_choices, ..attributes
] { prompt, graphic });

impl SelectPointInteraction {
    /// The number of points the candidate may select, 0 meaning no limit.
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        self.max_choices.as_ref().map_or(0, |value| *value.value())
    }
}

/// A `qti-graphic-order-interaction`: the candidate puts areas of an image
/// in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicOrderInteraction {
    /// The response variable that holds the identifiers of the areas in
    /// the order the candidate gives them.
    pub response_identifier: Identifier,
    /// The number of areas the candidate must order; absent means all of them,
    /// and `max_choices` is then ignored.
    pub min_choices: Option<Lexical<u64>>,
    /// The number of areas the candidate may order; absent means all of them.
    pub max_choices: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to order the areas.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them.
    pub choices: Vec<HotspotChoice>,
    /// Where it was read from.
    pub location: Location,
}

element!(part GraphicOrderInteraction at location = "qti-graphic-order-interaction" [
    response_identifier, min_choices, max_choices, ..attributes
] { prompt, graphic, #[non_empty] choices });

impl GraphicOrderInteraction {
    /// The number of areas the candidate may order, 0 meaning no limit:
    /// `max_choices` applies only beside `min_choices` (QTI 3.0.1
    /// information model, section 5.61.1).
    #[must_use]
    pub fn max_choices(&self) -> u64 {
        match (&self.min_choices, &self.max_choices) {
            (Some(_), Some(max)) => *max.value(),
            (None, _) | (_, None) => 0,
        }
    }
}

/// A `qti-graphic-associate-interaction`: the candidate makes pairs of
/// areas of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicAssociateInteraction {
    /// The response variable that holds the pairs of areas associated.
    pub response_identifier: Identifier,
    /// The number of pairs a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The number of pairs the candidate may make, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The question that asks for the associations of areas.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The areas, in the order a candidate without a pointer is offered
    /// them.
    pub choices: Vec<AssociableHotspot>,
    /// Where it was read from.
    pub location: Location,
}

element!(part GraphicAssociateInteraction at location = "qti-graphic-associate-interaction" [
    response_identifier, min_associations, max_associations, ..attributes
] { prompt, graphic, #[non_empty] choices });

impl GraphicAssociateInteraction {
    /// The number of pairs the candidate may make, 0 meaning no limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }
}

/// A `qti-graphic-gap-match-interaction`: the candidate fills areas of an
/// image with texts and images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicGapMatchInteraction {
    /// The response variable that holds the pairs of a choice and the
    /// area it is placed on.
    pub response_identifier: Identifier,
    /// The number of areas a valid response needs; absent means 0.
    pub min_associations: Option<Lexical<u64>>,
    /// The number of areas the candidate may fill, 0 meaning no limit; absent
    /// means 1.
    pub max_associations: Option<Lexical<u64>>,
    /// The message shown when fewer than `min_associations` areas are
    /// filled.
    pub data_min_selections_message: Option<String>,
    /// The message shown when more than `max_associations` areas are
    /// filled.
    pub data_max_selections_message: Option<String>,
    /// The width of the container of the texts and images, in pixels.
    pub data_choices_container_width: Option<Lexical<u64>>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// The instruction to place the choices on the image.
    pub prompt: Option<Prompt>,
    /// The image the areas lie on.
    pub graphic: Graphic,
    /// The texts and images that fill the areas, in their authored order.
    pub choices: Vec<GapChoice>,
    /// The areas to fill, in the order a candidate without a pointer is
    /// offered them.
    pub hotspots: Vec<AssociableHotspot>,
    /// Where it was read from.
    pub location: Location,
}

element!(part GraphicGapMatchInteraction at location = "qti-graphic-gap-match-interaction" [
    response_identifier, min_associations, max_associations, data_min_selections_message,
    data_max_selections_message, data_choices_container_width, ..attributes
] { prompt, graphic, #[non_empty] choices, #[non_empty] hotspots });

impl GraphicGapMatchInteraction {
    /// The number of associations the candidate may make, 0 meaning no
    /// limit.
    #[must_use]
    pub fn max_associations(&self) -> u64 {
        self.max_associations
            .as_ref()
            .map_or(1, |value| *value.value())
    }
}

/// A `qti-hotspot-choice`: an area of the image of a hotspot or graphic
/// order interaction that the candidate selects or orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotChoice {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The shape of the area.
    pub shape: Shape,
    /// Where the shape lies on the image.
    pub coords: Coords,
    /// The text that replaces the area for a reader who cannot see it.
    pub hotspot_label: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where the hotspot was read from.
    pub location: Location,
}

element!(part HotspotChoice at location = "qti-hotspot-choice" [
    ..choice, shape, coords, hotspot_label, ..attributes
] {});

/// A `qti-associable-hotspot`: an area of the image of a graphic associate
/// or graphic gap match interaction that the candidate pairs or fills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociableHotspot {
    /// Its attributes as a choice.
    pub choice: ChoiceAttributes,
    /// The choices it may be associated with, and how often.
    pub associable: AssociableAttributes,
    /// The shape of the area.
    pub shape: Shape,
    /// Where the shape lies on the image.
    pub coords: Coords,
    /// The text that replaces the area for a reader who cannot see it.
    pub hotspot_label: Option<String>,
    /// Its common attributes.
    pub attributes: CommonAttributes,
    /// Where the hotspot was read from.
    pub location: Location,
}

element!(part AssociableHotspot at location = "qti-associable-hotspot" [
    ..choice, ..associable, shape, coords, hotspot_label, ..attributes
] {});
