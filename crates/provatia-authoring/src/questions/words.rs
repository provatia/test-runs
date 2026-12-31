//! The kind `words`: words of a text, each a `span` of it, of which a
//! candidate marks the right ones, as an item of one hot text interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::{HowMany, PointsFor, right_values};
use super::points::Points;
use super::reading::Reading;
use super::texts::around_marks;
use super::tree::{Element, replaced};
use super::{Ask, Written};

/// The interaction of words to mark.
pub(super) const INTERACTION: &str = "qti-hottext-interaction";

/// The element of a word that can be marked.
const WORD: &str = "qti-hottext";

/// The answers of a question of words to mark. Each `span` with an `id` in
/// the text of the question is one that can be marked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Words {
    /// The `id` of each right one.
    #[schema(value_type = Vec<String>, min_items = 1, max_items = 300)]
    pub right: Vec<Identifier>,
    /// What the points are given for; `all` when absent. With `each`, a
    /// wrong word takes away what a right one gives, to no less than 0 for
    /// the question; with `each_right`, nothing.
    #[schema(required = false)]
    pub points_for: PointsFor,
    /// How many a candidate marks; any number when absent.
    #[serde(skip_serializing_if = "HowMany::is_default")]
    #[schema(required = false)]
    pub choose: HowMany,
}

impl Words {
    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let interaction = Element::new(INTERACTION).with("response-identifier", ask.response);
        let interaction = self.choose.write(interaction, "choices");
        let word = |span: &Element| {
            let word = Element::new(WORD).with("identifier", span.attribute("id")?);
            Some(word.children(span.content.iter().cloned()))
        };
        let right: Vec<_> = self.right.iter().map(ToString::to_string).collect();
        let kind = (self.choose.cardinality(), "identifier");
        let (response, scoring) = right_values(ask, kind, &right, self.points_for, true);
        Written {
            responses: vec![response],
            body: around_marks(ask.text, interaction, [], word),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let text = reading.interaction.content.iter().filter(|node| {
            node.element()
                .is_none_or(|element| element.name != "qti-prompt")
        });
        reading.asked_after = replaced(text.cloned().collect(), &mut |element| {
            let id = element.attribute("identifier");
            let id = id.filter(|_| element.name == WORD)?;
            let span = Element::new("span").with("id", id);
            Some(span.children(element.content.iter().cloned()))
        });
        let declaration = reading.declaration()?;
        let right = reading.right_identifiers(declaration)?;
        let choose = HowMany::read(reading.interaction, "choices");
        let (points_for, points) = reading.points_for_several(declaration, right.len(), &choose);
        let answers = Self {
            right,
            points_for,
            choose,
        };
        Some((answers, points))
    }
}
