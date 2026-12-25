//! The kind `several_answers`: options, one or more of them right, as an
//! item of one choice interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::{AnswerOption, HowMany, PointsFor, asked, right_values};
use super::points::Points;
use super::reading::Reading;
use super::tree::{Element, Node};
use super::{Ask, Written};

/// The answers of a question of which several options may be right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SeveralAnswers {
    /// The options, in the order candidates see them.
    #[schema(min_items = 2, max_items = 20)]
    pub options: Vec<AnswerOption>,
    /// The `id` of each right option.
    #[schema(value_type = Vec<String>, min_items = 1)]
    pub right: Vec<Identifier>,
    /// What the points are given for; `all` when absent. With `each`, a
    /// wrong option takes away what a right one gives, to no less than 0 for
    /// the question; with `each_right`, nothing.
    #[schema(required = false)]
    pub points_for: PointsFor,
    /// How many a candidate chooses; any number when absent.
    #[serde(skip_serializing_if = "HowMany::is_default")]
    #[schema(required = false)]
    pub choose: HowMany,
}

impl SeveralAnswers {
    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let interaction = Element::new("qti-choice-interaction")
            .with("response-identifier", ask.response)
            .children(
                self.options
                    .iter()
                    .map(|option| Node::Element(option.write("qti-simple-choice"))),
            );
        let right: Vec<_> = self.right.iter().map(ToString::to_string).collect();
        let kind = ("multiple", "identifier");
        let (response, scoring) = right_values(ask, kind, &right, self.points_for, true);
        Written {
            responses: vec![response],
            body: asked(ask.text, self.choose.write(interaction, "choices")),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let options = AnswerOption::read_all(reading, reading.interaction, "qti-simple-choice");
        let declaration = reading.declaration()?;
        let right = reading.right_identifiers(declaration)?;
        let choose = HowMany::read(reading.interaction, "choices");
        let (points_for, points) = reading.points_for_several(declaration, right.len(), &choose);
        let answers = Self {
            options: options?,
            right,
            points_for,
            choose,
        };
        Some((answers, points))
    }
}
