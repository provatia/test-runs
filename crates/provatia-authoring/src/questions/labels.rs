//! The kind `labels`: places on a picture, on each of which a candidate
//! puts a word or a picture of a bank, as an item of one graphic gap match
//! interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::bank::{self, BankWord};
use super::choices::{PointsFor, asked};
use super::pictures::{Picture, Place, on_picture};
use super::points::Points;
use super::reading::Reading;
use super::tree::{Element, Node};
use super::{Ask, Written};

/// The interaction of places to label.
pub(super) const INTERACTION: &str = "qti-graphic-gap-match-interaction";

/// The element of a place.
const PLACE: &str = "qti-associable-hotspot";

/// The answers of a question of places to label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Labels {
    /// The picture.
    pub picture: Picture,
    /// The places on it, within its edges.
    #[schema(min_items = 1, max_items = 50)]
    pub places: Vec<LabelledPlace>,
    /// The words and pictures, in the order candidates see them.
    #[schema(min_items = 2, max_items = 40)]
    pub bank: Vec<BankWord>,
    /// What the points are given for; `all` when absent.
    #[schema(required = false)]
    pub points_for: PointsFor,
}

/// A place, and what belongs on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct LabelledPlace {
    /// The place.
    #[serde(flatten)]
    pub place: Place,
    /// The `id` of the right word or picture.
    #[schema(value_type = String)]
    pub right: Identifier,
}

impl Labels {
    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let interaction = Element::new(INTERACTION)
            .with("response-identifier", ask.response)
            .with("max-associations", 0);
        let mut interaction = on_picture(interaction, &self.picture, []);
        interaction.content.extend(bank::write(&self.bank));
        let interaction = interaction.children(
            self.places
                .iter()
                .map(|place| Node::Element(place.place.write(PLACE).with("match-max", 1))),
        );
        let right = self
            .places
            .iter()
            .map(|place| (&place.place.id, &place.right));
        let (response, scoring) = bank::declare(ask, right, self.points_for);
        Written {
            responses: vec![response],
            body: asked(ask.text, interaction),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let picture = Picture::read(reading);
        let bank = bank::read(reading);
        let places = Place::read_all(reading, PLACE);
        let declaration = reading.declaration()?;
        let places: Vec<_> = places?
            .into_iter()
            .map(|place| {
                let right = bank::right_word(reading, declaration, &place.id);
                right.map(|right| LabelledPlace { place, right })
            })
            .collect();
        let (points_for, points) = reading.points_for(declaration);
        let answers = Self {
            picture: picture?,
            places: places.into_iter().collect::<Option<_>>()?,
            bank: bank?,
            points_for,
        };
        Some((answers, points))
    }
}
