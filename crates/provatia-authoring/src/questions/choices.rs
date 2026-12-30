//! What the kinds of question share whose candidates choose: the options,
//! and what the points are given for.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::Ask;
use super::points::Points;
use super::reading::Reading;
use super::scoring::{self, Scoring, Test};
use super::texts::{Line, Text};
use super::tree::{Element, Node};

/// An option of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct AnswerOption {
    /// What names the option in a response, unique within the question: a
    /// letter or `_`, then letters, digits, `.`, `-`, and `_`. An option that
    /// stays in a later version keeps it, so that a response given to an
    /// earlier one counts for the option its candidate chose. It reaches the
    /// candidate's browser, as the order of the options does, and the `uses`
    /// or the `takes` of one: none of them should tell what is right.
    #[schema(value_type = String, example = "B")]
    pub id: Identifier,
    /// Its text: one line, in the markup of QTI's HTML subset, which reads
    /// otherwise than that of each other option.
    pub text: Line,
}

/// An option that may have points of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ScoredOption {
    /// The option.
    #[serde(flatten)]
    pub option: AnswerOption,
    /// What the option gives, in the place of the points of the question:
    /// each option of the question states its own, or none does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Points, nullable = false)]
    pub points: Option<Points>,
}

provatia_api::named_values! {
    /// What the points of a question are given for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PointsFor(
        "what the points are given for",
        "What the points of a question are given for."
    ) {
        /// All right answers together, and nothing for a part of them.
        All = "all",
        /// Each right answer.
        Each = "each",
        /// Each right answer, and nothing taken away for a wrong one. It is of
        /// `several_answers`, `words`, and `places` alone, and needs the number
        /// of right ones as the `greatest` of `choose`.
        EachRight = "each_right",
    }
}

impl AnswerOption {
    /// The option as the element `name` of an interaction.
    pub(super) fn write(&self, name: &str) -> Element {
        Element::new(name)
            .with("identifier", &self.id)
            .children(self.text.nodes().iter().cloned())
    }

    /// The option that `element` is.
    pub(super) fn read(reading: &mut Reading<'_>, element: &Element) -> Option<Self> {
        let text = reading.line(element);
        Some(Self {
            id: element.attribute("identifier")?.parse().ok()?,
            text: text?,
        })
    }

    /// The options that the elements `name` of `parent` are.
    pub(super) fn read_all(
        reading: &mut Reading<'_>,
        parent: &Element,
        name: &str,
    ) -> Option<Vec<Self>> {
        // Each is read, so that all that stands in the way is noted.
        let options: Vec<_> = parent
            .all(name)
            .map(|element| Self::read(reading, element))
            .collect();
        options.into_iter().collect()
    }
}

/// How many a candidate chooses: bounds within which the number of right ones
/// lies.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct HowMany {
    /// The least number; none when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub least: Option<u32>,
    /// The greatest number; as many as there are when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    pub greatest: Option<u32>,
    /// What a candidate is told who chooses fewer or more, in the language
    /// of the question; the player's own words when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, min_length = 1, max_length = 200)]
    pub text: Option<String>,
}

impl HowMany {
    /// Whether it states nothing.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// `interaction`, which counts `counted`, such as `choices`, with these
    /// numbers; the greatest is 0, any number, where none is stated.
    pub(super) fn write(&self, interaction: Element, counted: &str) -> Element {
        let text = |stated: Option<u32>| stated.and(self.text.as_ref());
        interaction
            .with(&format!("max-{counted}"), self.greatest.unwrap_or(0))
            .with_optional(&format!("min-{counted}"), self.least)
            .with_optional("data-max-selections-message", text(self.greatest))
            .with_optional("data-min-selections-message", text(self.least))
    }

    /// The numbers that `interaction` states, as [`HowMany::write`] does.
    pub(super) fn read(interaction: &Element, counted: &str) -> Self {
        let number = |name: &str| interaction.attribute(name)?.trim().parse::<u32>().ok();
        // The XSD gives an interaction without a greatest number that of 1.
        let greatest = number(&format!("max-{counted}")).unwrap_or(1);
        let text = interaction
            .attribute("data-max-selections-message")
            .or_else(|| interaction.attribute("data-min-selections-message"));
        Self {
            least: number(&format!("min-{counted}")).filter(|least| *least > 0),
            greatest: Some(greatest).filter(|greatest| *greatest > 0),
            text: text.map(ToOwned::to_owned),
        }
    }

    /// Whether nobody can choose more than `right`, the number of right
    /// ones, so that choosing everything is not possible.
    pub(crate) fn is_within(&self, right: usize) -> bool {
        self.greatest
            .is_some_and(|greatest| greatest as usize <= right)
    }

    /// The cardinality of a response of so many choices, of which one kind
    /// of question alone takes one or several.
    pub(super) fn cardinality(&self) -> &'static str {
        if self.greatest == Some(1) {
            "single"
        } else {
            "multiple"
        }
    }
}

/// The declaration of the response to `ask` whose values of `base_type` are
/// each right by itself, those of `right`, and its scoring. Points for each
/// take as much away for a wrong value where `wrong_takes`, to no less than
/// 0. QTI bounds the mapping of several values so, not of one, whose bound
/// tells `each` from `each_right` alone.
pub(super) fn right_values(
    ask: &Ask<'_>,
    (cardinality, base_type): (&str, &str),
    right: &[String],
    points_for: PointsFor,
    wrong_takes: bool,
) -> (Element, Scoring) {
    let values = right.iter().map(String::as_str);
    let response = scoring::response(ask.response, cardinality, base_type, values.clone());
    let test = Test::Correct(ask.response.to_owned());
    if points_for == PointsFor::All {
        let scoring = Scoring::Right {
            test,
            points: ask.points,
            cost: Points::ZERO,
        };
        return (response, scoring);
    }
    let wrong_takes = wrong_takes && points_for == PointsFor::Each;
    let cost = if wrong_takes && cardinality != "single" {
        ask.points
    } else {
        Points::ZERO
    };
    let mapping = scoring::mapping(values.map(|value| (value, ask.points)), cost);
    let mapping = mapping.with_optional("lower-bound", wrong_takes.then_some(Points::ZERO));
    let scoring = Scoring::Mapped {
        response: ask.response.to_owned(),
        greatest: ask.points.times(right.len()),
        right: test,
    };
    (response.child(mapping), scoring)
}

/// The body in which `interaction` follows `text`, asked by the end of it.
pub(super) fn asked(text: &Text, mut interaction: Element) -> Vec<Node> {
    let (before, question) = text.question();
    if !question.is_empty() {
        let prompt = Element::new("qti-prompt").children(question.iter().cloned());
        interaction.content.insert(0, Node::Element(prompt));
    }
    let mut body = before.to_vec();
    body.push(Node::Element(interaction));
    body
}
