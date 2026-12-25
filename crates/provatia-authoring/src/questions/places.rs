//! The kind `places`: places on a picture, of which a candidate chooses the
//! right ones, as an item of one hotspot interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::{HowMany, PointsFor, asked, right_values};
use super::pictures::{Picture, Place, on_picture};
use super::points::Points;
use super::reading::Reading;
use super::tree::Element;
use super::{Ask, Written};

/// The interaction of places to choose.
pub(super) const INTERACTION: &str = "qti-hotspot-interaction";

/// The element of a place.
const PLACE: &str = "qti-hotspot-choice";

/// The answers of a question of places to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Places {
    /// The picture.
    pub picture: Picture,
    /// The places on it, within its edges.
    #[schema(min_items = 1, max_items = 50)]
    pub places: Vec<Place>,
    /// The `id` of each right place.
    #[schema(value_type = Vec<String>, min_items = 1)]
    pub right: Vec<Identifier>,
    /// What the points are given for; `all` when absent. With `each`, a
    /// wrong place takes away what a right one gives, to no less than 0 for
    /// the question; with `each_right`, nothing.
    #[schema(required = false)]
    pub points_for: PointsFor,
    /// How many a candidate chooses; any number when absent.
    #[serde(skip_serializing_if = "HowMany::is_default")]
    #[schema(required = false)]
    pub choose: HowMany,
}

impl Places {
    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let interaction = Element::new(INTERACTION).with("response-identifier", ask.response);
        let interaction = self.choose.write(interaction, "choices");
        let places = self.places.iter().map(|place| place.write(PLACE));
        let right: Vec<_> = self.right.iter().map(ToString::to_string).collect();
        let kind = (self.choose.cardinality(), "identifier");
        let (response, scoring) = right_values(ask, kind, &right, self.points_for, true);
        Written {
            responses: vec![response],
            body: asked(ask.text, on_picture(interaction, &self.picture, places)),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let picture = Picture::read(reading);
        let places = Place::read_all(reading, PLACE);
        let declaration = reading.declaration()?;
        let right = reading.right_identifiers(declaration)?;
        let choose = HowMany::read(reading.interaction, "choices");
        let (points_for, points) = reading.points_for_several(declaration, right.len(), &choose);
        let answers = Self {
            picture: picture?,
            places: places?,
            right,
            points_for,
            choose,
        };
        Some((answers, points))
    }
}
