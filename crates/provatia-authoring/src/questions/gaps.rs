//! The kind `gaps`: a text with gaps, each a `span` of the text, which a
//! candidate fills from a list in each, from one bank of words, or by
//! typing.

use std::mem;

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::bank::{self, BankWord};
use super::choices::{AnswerOption, PointsFor};
use super::points::Points;
use super::reading::Reading;
use super::scoring::{self, Scoring, Test};
use super::texts::{around_marks, mark};
use super::tree::{Element, Node, replaced};
use super::typed::{self, Accepted};
use super::{Ask, Written};

/// The interaction of a gap with a list.
const LIST: &str = "qti-inline-choice-interaction";

/// The interaction of a text whose gaps are filled from one bank.
pub(super) const BANK: &str = "qti-gap-match-interaction";

/// The element of a gap that is filled from a bank.
const GAP: &str = "qti-gap";

/// The interactions that stand in a gap.
pub(super) const IN_TEXT: [&str; 2] = [LIST, typed::INTERACTION];

/// The attribute of a gap that shows a dash for each character of its width,
/// and its value (`conformance/interpretations.md`, INT-123).
const DASHES: (&str, &str) = ("data-length-hint", "dashes");

/// The characters for which a gap shows dashes, at most.
pub const MAX_DASHES: u32 = 20;

/// The elements that hold blocks and words, but no gap of a bank itself: it
/// stands there in a `span`.
const GAPS_IN_SPANS: [&str; 14] = [
    "article",
    "aside",
    "caption",
    "dd",
    "div",
    "figcaption",
    "footer",
    "header",
    "label",
    "li",
    "nav",
    "section",
    "td",
    "th",
];

/// The answers of a question of gaps. Each gap is an empty `span` in the
/// text of the question, whose `id` names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Gaps {
    /// How the gaps are filled, and with what.
    #[serde(flatten)]
    pub filled: Filled,
    /// What the points are given for; `all` when absent.
    #[schema(required = false)]
    pub points_for: PointsFor,
}

/// How a candidate fills the gaps, and with what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "filled", rename_all = "snake_case")]
pub enum Filled {
    /// From a list in each gap.
    FromList {
        /// The gaps, 1 to 50, in the order of the text.
        gaps: Vec<ListGap>,
    },
    /// From one bank of words.
    FromBank {
        /// The gaps, 1 to 50, in the order of the text.
        gaps: Vec<BankGap>,
        /// The bank, of 2 to 40 words, in the order candidates see them.
        bank: Vec<BankWord>,
    },
    /// By typing.
    Typed {
        /// The gaps, 1 to 50, in the order of the text.
        gaps: Vec<TypedGap>,
        /// Whether each gap, of a `width` of 1 to 20, shows a dash for each
        /// character of it; `false` when absent.
        #[schema(required = false)]
        dashes: bool,
    },
}

/// A gap with a list of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ListGap {
    /// The `id` of its `span`.
    #[schema(value_type = String, example = "g1")]
    pub id: Identifier,
    /// The choices of its list.
    #[schema(min_items = 2, max_items = 20)]
    pub choices: Vec<AnswerOption>,
    /// The `id` of the right choice.
    #[schema(value_type = String)]
    pub right: Identifier,
}

/// A gap that is filled from the bank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct BankGap {
    /// The `id` of its `span`.
    #[schema(value_type = String, example = "g1")]
    pub id: Identifier,
    /// The `id` of the right word.
    #[schema(value_type = String)]
    pub right: Identifier,
}

/// A gap in which a candidate types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct TypedGap {
    /// The `id` of its `span`.
    #[schema(value_type = String, example = "g1")]
    pub id: Identifier,
    /// Whether the answer is a number or a text, and what is accepted.
    #[serde(flatten)]
    pub accepted: Accepted,
    /// Its width in characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub width: Option<u32>,
}

impl ListGap {
    /// The gap as an interaction.
    fn interaction(&self) -> Element {
        Element::new(LIST)
            .with("response-identifier", &self.id)
            .children(
                self.choices
                    .iter()
                    .map(|choice| Node::Element(choice.write("qti-inline-choice"))),
            )
    }

    /// The declaration of the response of the gap, which gives `points`,
    /// and its scoring.
    fn declare(&self, points: Points) -> (Element, Scoring) {
        let id = self.id.as_str();
        let response = scoring::response(id, "single", "identifier", [self.right.as_str()]);
        let scoring = Scoring::Right {
            test: Test::Correct(id.to_owned()),
            points,
            cost: Points::ZERO,
        };
        (response, scoring)
    }

    /// The gap that `interaction` is.
    fn read(reading: &mut Reading<'_>, interaction: &Element) -> Option<Self> {
        let id: Identifier = interaction.attribute("response-identifier")?.parse().ok()?;
        let choices = AnswerOption::read_all(reading, interaction, "qti-inline-choice");
        let declaration = reading.declaration_of(id.as_str())?;
        let right = reading.right_identifiers(declaration)?.into_iter().next();
        Some(Self {
            choices: choices?,
            right: right?,
            id,
        })
    }
}

impl TypedGap {
    /// Whether the gap can show a dash for each character of its width.
    fn has_room_for_dashes(&self) -> bool {
        self.width
            .is_some_and(|width| (1..=MAX_DASHES).contains(&width))
    }

    /// The gap as an interaction, which shows `dashes` or none.
    fn interaction(&self, dashes: bool) -> Element {
        let (attribute, value) = DASHES;
        Element::new(typed::INTERACTION)
            .with("response-identifier", &self.id)
            .with_optional("expected-length", self.width)
            .with_optional(attribute, dashes.then_some(value))
    }

    /// The gap that `interaction` is.
    fn read(reading: &mut Reading<'_>, interaction: &Element) -> Option<Self> {
        let id: Identifier = interaction.attribute("response-identifier")?.parse().ok()?;
        let width = interaction.attribute("expected-length");
        let (accepted, _, _) = Accepted::read(reading, id.as_str())?;
        Some(Self {
            id,
            accepted,
            width: width.and_then(|width| width.trim().parse().ok()),
        })
    }
}

impl Gaps {
    /// The answers to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        // What a gap gives by itself counts only where each does.
        let points = match self.points_for {
            PointsFor::All => Points::ONE,
            PointsFor::Each | PointsFor::EachRight => ask.points,
        };
        match &self.filled {
            Filled::FromList { gaps } => self.in_text(
                ask,
                gaps.iter()
                    .map(|gap| (gap.interaction(), gap.declare(points)))
                    .collect(),
            ),
            Filled::Typed { gaps, dashes } => self.in_text(
                ask,
                gaps.iter()
                    .map(|gap| {
                        let id = gap.id.as_str();
                        let declared = gap.accepted.write(id, points, Points::ZERO);
                        (gap.interaction(*dashes), declared)
                    })
                    .collect(),
            ),
            Filled::FromBank { gaps, bank } => {
                let interaction = Element::new(BANK)
                    .with("response-identifier", ask.response)
                    .with("max-associations", 0);
                let gap = |span: &Element| {
                    let id = span.attribute("id")?;
                    gaps.iter()
                        .any(|gap| gap.id.as_str() == id)
                        .then(|| Element::new(GAP).with("identifier", id))
                };
                let body = around_marks(ask.text, interaction, bank::write(bank), gap);
                let body = replaced(body, &mut |element| with_gaps_in_spans(element));
                let right = gaps.iter().map(|gap| (&gap.id, &gap.right));
                let (response, scoring) = bank::declare(ask, right, self.points_for);
                Written {
                    responses: vec![response],
                    body,
                    scoring,
                }
            }
        }
    }

    /// The text of `ask` with an interaction in the place of each gap, by
    /// the interaction, the declaration, and the scoring of each.
    fn in_text(&self, ask: &Ask<'_>, gaps: Vec<(Element, (Element, Scoring))>) -> Written {
        let body = replaced(ask.text.blocks(), &mut |element| {
            let id = element.attribute("id").filter(|_| element.name == "span")?;
            gaps.iter()
                .map(|(interaction, _)| interaction)
                .find(|interaction| interaction.attribute("response-identifier") == Some(id))
                .cloned()
        });
        let (responses, scorings): (Vec<_>, Vec<_>) =
            gaps.into_iter().map(|(_, declared)| declared).unzip();
        let scoring = match self.points_for {
            PointsFor::All => Scoring::Together {
                tests: scorings.into_iter().flat_map(Scoring::into_tests).collect(),
                points: ask.points,
            },
            PointsFor::Each | PointsFor::EachRight => Scoring::Sum(scorings),
        };
        Written {
            responses,
            body,
            scoring,
        }
    }

    /// The answers of the item of `reading`, whose gaps are interactions in
    /// the text, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let mut interactions = Vec::new();
        reading.before = replaced(mem::take(&mut reading.before), &mut |element| {
            if !IN_TEXT.contains(&element.name.as_str()) {
                return None;
            }
            interactions.push(element.clone());
            Some(mark(element.attribute("response-identifier")?))
        });
        let first = interactions.first()?;
        let first_response = first.attribute("response-identifier")?.to_owned();
        let filled = if first.name == LIST {
            // Each is read, so that all that stands in the way is noted.
            let gaps: Vec<_> = interactions
                .iter()
                .map(|interaction| ListGap::read(reading, interaction))
                .collect();
            Filled::FromList {
                gaps: gaps.into_iter().collect::<Option<_>>()?,
            }
        } else {
            let gaps: Vec<_> = interactions
                .iter()
                .map(|interaction| TypedGap::read(reading, interaction))
                .collect();
            let gaps: Vec<_> = gaps.into_iter().collect::<Option<_>>()?;
            let (attribute, value) = DASHES;
            let dashes = gaps.iter().all(TypedGap::has_room_for_dashes)
                && interactions
                    .iter()
                    .all(|interaction| interaction.attribute(attribute) == Some(value));
            Filled::Typed { gaps, dashes }
        };
        let together = reading.points_together(&first_response);
        let each = || reading.points_each(&first_response);
        let points_for = if together.is_some() {
            PointsFor::All
        } else {
            PointsFor::Each
        };
        Some((Self { filled, points_for }, together.or_else(each)))
    }

    /// The answers of the item of `reading`, whose gaps are filled from one
    /// bank, and its points.
    pub(super) fn read_bank(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let bank = bank::read(reading);
        let mut identifiers = Vec::new();
        let text = reading.interaction.content.iter().filter(|node| {
            node.element()
                .is_none_or(|element| element.name != "qti-prompt" && !bank::is_word(element))
        });
        let text = replaced(text.cloned().collect(), &mut |element| {
            without_spans_of_gaps(element)
        });
        reading.asked_after = replaced(text, &mut |element| {
            let id = element
                .attribute("identifier")
                .filter(|_| element.name == GAP)?;
            identifiers.extend(id.parse::<Identifier>());
            Some(mark(id))
        });
        let declaration = reading.declaration()?;
        let gaps: Vec<_> = identifiers
            .into_iter()
            .map(|id| {
                let right = bank::right_word(reading, declaration, &id);
                right.map(|right| BankGap { id, right })
            })
            .collect();
        let (points_for, points) = reading.points_for(declaration);
        let filled = Filled::FromBank {
            gaps: gaps.into_iter().collect::<Option<_>>()?,
            bank: bank?,
        };
        Some((Self { filled, points_for }, points))
    }
}

/// `element` with a `span` around each gap that it cannot hold itself, if
/// it holds one.
fn with_gaps_in_spans(element: &Element) -> Option<Element> {
    changed_where_gaps_are_in_spans(element, |child| {
        (child.name == GAP).then(|| Element::new("span").child(child.clone()))
    })
}

/// `element` without the `span` around each gap that it cannot hold itself,
/// if it holds one.
fn without_spans_of_gaps(element: &Element) -> Option<Element> {
    changed_where_gaps_are_in_spans(element, |child| match child.content.as_slice() {
        [Node::Element(gap)]
            if child.name == "span" && child.attributes.is_empty() && gap.name == GAP =>
        {
            Some(gap.clone())
        }
        _ => None,
    })
}

/// `element`, if a gap stands in a `span` there, with each child replaced by
/// what `change` gives for it, and those below likewise; `None` otherwise.
fn changed_where_gaps_are_in_spans(
    element: &Element,
    change: impl Fn(&Element) -> Option<Element> + Copy,
) -> Option<Element> {
    if !GAPS_IN_SPANS.contains(&element.name.as_str()) {
        return None;
    }
    let content = element.content.iter().map(|node| match node {
        Node::Element(child) => Node::Element(change(child).unwrap_or_else(|| child.clone())),
        Node::Text(_) => node.clone(),
    });
    let below = |child: &Element| changed_where_gaps_are_in_spans(child, change);
    Some(Element {
        content: replaced(content.collect(), &mut |child| below(child)),
        ..element.clone()
    })
}
