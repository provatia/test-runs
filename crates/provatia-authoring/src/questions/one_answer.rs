//! The kind `one_answer`: options, one of them right, as an item of one
//! choice interaction.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::{AnswerOption, ScoredOption, asked};
use super::points::{Points, Total};
use super::reading::Reading;
use super::scoring::{self, Mapped, Scoring, Test};
use super::tree::{Element, Node};
use super::{Ask, Written};

/// The answers of a question with one right option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct OneAnswer {
    /// The options, in the order candidates see them.
    #[schema(min_items = 2, max_items = 20)]
    pub options: Vec<ScoredOption>,
    /// The `id` of the right option: where each option has points, one that
    /// gives the most.
    #[schema(value_type = String)]
    pub right: Identifier,
    /// What a wrong option takes away; 0 when absent.
    #[serde(skip_serializing_if = "Points::is_zero")]
    #[schema(required = false)]
    pub wrong_costs: Points,
}

impl OneAnswer {
    /// Whether its options have points of their own.
    #[must_use]
    pub fn options_have_points(&self) -> bool {
        self.options.iter().any(|option| option.points.is_some())
    }

    /// Whether each of its options gives points, so that none is wrong.
    #[must_use]
    pub fn every_option_scores(&self) -> bool {
        self.options
            .iter()
            .all(|option| option.points.is_some_and(|points| points > Points::ZERO))
    }

    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let interaction = Element::new("qti-choice-interaction")
            .with("response-identifier", ask.response)
            .with("max-choices", 1)
            .children(
                self.options
                    .iter()
                    .map(|option| Node::Element(option.option.write("qti-simple-choice"))),
            );
        let own_points = self
            .options
            .iter()
            .filter_map(|option| Some((option.option.id.as_str(), option.points?)));
        let mut entries: Vec<_> = own_points.collect();
        let is_plain =
            entries.is_empty() && self.wrong_costs.is_zero() && ask.points == Points::ONE;
        let right = [self.right.as_str()];
        let mut response = scoring::response(ask.response, "single", "identifier", right);
        let test = Test::Correct(ask.response.to_owned());
        // The template for the right response gives 1 point, and says
        // nothing of an explanation. A part has rules in any case.
        let scoring = if (ask.is_part && entries.is_empty()) || (is_plain && !ask.explained) {
            Scoring::Right {
                test,
                points: ask.points,
                cost: self.wrong_costs,
            }
        } else {
            if entries.is_empty() {
                entries.push((self.right.as_str(), ask.points));
            }
            let greatest = entries.iter().map(|(_, points)| *points).max();
            response = response.child(scoring::mapping(entries, self.wrong_costs));
            Scoring::Mapped {
                response: ask.response.to_owned(),
                greatest: Total::from(greatest.unwrap_or(ask.points)),
                right: test,
            }
        };
        Written {
            responses: vec![response],
            body: asked(ask.text, interaction),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points unless its
    /// options have their own.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let options = AnswerOption::read_all(reading, reading.interaction, "qti-simple-choice");
        let declaration = reading.declaration()?;
        let right: Option<Identifier> = reading.right_identifiers(declaration)?.into_iter().next();
        let right = right?;
        let mapped = Mapped::of(declaration);
        let entries = mapped.as_ref().map_or(&[][..], |mapped| &mapped.entries);
        let has_own = entries.len() > 1;
        let options = options?.into_iter().map(|option| {
            let entry = entries.iter().find(|(key, _)| *key == option.id.as_str());
            let points = entry.map_or(Points::ZERO, |(_, points)| *points);
            ScoredOption {
                points: has_own.then_some(points),
                option,
            }
        });
        let points = match entries {
            [] => reading.points_when_right(),
            [(_, points)] => Some(*points),
            _ => None,
        };
        let answers = Self {
            options: options.collect(),
            right,
            wrong_costs: match &mapped {
                Some(_) if has_own => Points::ZERO,
                Some(mapped) => mapped.cost,
                None => reading.cost_when_wrong(),
            },
        };
        Some((answers, points))
    }
}
