//! The kind `parts`: a question of several parts, each a question of
//! another kind, as an item that holds the interactions of all.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::points::Points;
use super::reading::{Layout, Reading};
use super::scoring::Scoring;
use super::tree::{Element, Node};
use super::{Answers, Ask, Asked, Written};

/// The element around a part that is more than one interaction.
const PART: &str = "div";

/// What the `id` of that element begins with, before the identifier of the
/// part: the declaration of its response has taken the identifier itself.
const PREFIX: &str = "part-";

/// The parts of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Parts {
    /// The parts, in the order candidates see them.
    #[schema(min_items = 2, max_items = 20)]
    pub parts: Vec<Part>,
}

/// A part of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Part {
    /// What names the part in a response, unique within the question, the
    /// gaps of other parts included. A part that stays in a later version
    /// keeps it.
    #[schema(value_type = String, example = "p1")]
    pub id: Identifier,
    /// What it asks, and its points. Where the question states points, which
    /// a candidate then gets only where every part is right, a part states
    /// none, nor `wrong_costs`, nor a `points_for` other than `all`.
    #[serde(flatten)]
    pub asked: Asked,
    /// Its kind, which is no `essay`, no `spoken`, and no `parts`, and its
    /// answers.
    #[serde(flatten)]
    #[schema(no_recursion)]
    pub answers: Answers,
}

impl Parts {
    /// The answers to `ask` as a part of an item; `points` are those of the
    /// question, if it states any.
    pub(super) fn write(&self, ask: &Ask<'_>, points: Option<Points>) -> Written {
        let mut written = Written {
            responses: Vec::new(),
            body: ask.text.blocks(),
            scoring: Scoring::Sum(Vec::new()),
        };
        let mut scorings = Vec::new();
        for part in &self.parts {
            let of_part = part.answers.write(&Ask {
                text: &part.asked.text,
                points: part.asked.points.unwrap_or(Points::ONE),
                look: &part.asked.look,
                response: part.id.as_str(),
                explained: ask.explained,
                is_part: true,
            });
            written.responses.extend(of_part.responses);
            scorings.push(of_part.scoring);
            written.body.push(body(&part.id, of_part.body));
        }
        written.scoring = match points {
            Some(points) => Scoring::Together {
                tests: scorings.into_iter().flat_map(Scoring::into_tests).collect(),
                points,
            },
            None => Scoring::Sum(scorings),
        };
        written
    }

    /// The answers of the item of `reading`, whose body holds `parts` after
    /// what is before them, and its points, if it has points as a whole.
    pub(super) fn read(
        reading: &mut Reading<'_>,
        parts: &[Node],
    ) -> Option<(Self, Option<Points>)> {
        // One condition for all parts gives points for all together.
        let whole = reading.points_of_all();
        let parts: Vec<_> = parts
            .iter()
            .filter_map(Node::element)
            .map(|element| read_part(reading, element, whole.is_some()))
            .collect();
        let parts = parts.into_iter().collect::<Option<_>>()?;
        Some((Self { parts }, whole))
    }
}

/// The body of the part `id`: its interaction, or an element around it and
/// what comes before it, or around the text that holds it.
fn body(id: &Identifier, mut body: Vec<Node>) -> Node {
    match body.pop() {
        Some(Node::Element(element))
            if body.is_empty() && element.name.ends_with("-interaction") =>
        {
            Node::Element(element)
        }
        last => {
            let part = Element::new(PART).with("id", format!("{PREFIX}{id}"));
            Node::Element(part.children(body).children(last))
        }
    }
}

/// The identifier of the part that `element` is around, if it is around one.
fn identifier(element: &Element) -> Option<&str> {
    element.attribute("id")?.strip_prefix(PREFIX)
}

/// Whether `node` of the body of an item is a part of a question.
pub(super) fn is_part(node: &Node) -> bool {
    node.element().is_some_and(|element| {
        element.name == PART
            && identifier(element)
                .is_some_and(|id| Layout::of(&element.content, id) != Layout::None)
    })
}

/// The part that `element` of the body of the item of `reading` is, without
/// points where the question has them as a `whole`.
fn read_part(reading: &mut Reading<'_>, element: &Element, whole: bool) -> Option<Part> {
    let wrapped = [Node::Element(element.clone())];
    let (content, id) = if element.name == PART {
        (element.content.as_slice(), identifier(element))
    } else {
        (&wrapped[..], element.attribute("response-identifier"))
    };
    let is_asked = |id: &&str| Layout::of(content, id) != Layout::None;
    let named = id.filter(is_asked).and_then(|id| id.parse().ok());
    let Some(id): Option<Identifier> = named else {
        reading.holds_no(element);
        return None;
    };
    let (asked, answers) = reading.part(content, id.as_str())?;
    Some(Part {
        id,
        asked: Asked {
            points: asked.points.filter(|_| !whole),
            ..asked
        },
        answers,
    })
}
