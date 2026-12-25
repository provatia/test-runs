//! An item, read as far as a question states what it holds. What a
//! question would lose is found by writing it again; what no question can
//! be read without is noted here.

use std::mem;

use provatia_qti::{Identifier, Language};

use super::catalogs;
use super::choices::{HowMany, PointsFor};
use super::essay::Essay;
use super::gaps::{self, Gaps};
use super::help::{self, Help};
use super::labels::{self, Labels};
use super::look::Look;
use super::one_answer::OneAnswer;
use super::parts::{self, Parts};
use super::passage::PassageReference;
use super::places::{self, Places};
use super::points::Points;
use super::scoring::{self, Mapped};
use super::several_answers::SeveralAnswers;
use super::sounds::{self, PlayedSound};
use super::spoken::{RECORDING, Spoken};
use super::statements::Statements;
use super::texts::{Line, Text, TextError};
use super::tree::{Element, Node, Obstacle, add, label};
use super::typed::{self, Typed};
use super::videos::{self, Video};
use super::words::{self, Words};
use super::{Answers, Asked, Common, INSTRUCTIONS, MAX_QUESTIONS, Question, RESPONSE, SCORE};

/// The elements of an item that some question holds.
const KEPT: [&str; 6] = [
    "qti-response-declaration",
    "qti-outcome-declaration",
    "qti-assessment-stimulus-ref",
    "qti-item-body",
    catalogs::INFO,
    "qti-response-processing",
];

/// The interactions a question is read by that stand by themselves in the
/// body of an item.
const BLOCKS: [&str; 8] = [
    "qti-choice-interaction",
    "qti-match-interaction",
    "qti-extended-text-interaction",
    "qti-portable-custom-interaction",
    gaps::BANK,
    words::INTERACTION,
    places::INTERACTION,
    labels::INTERACTION,
];

/// What of an item is read as a question, or as a part of one.
pub(super) struct Reading<'a> {
    /// The item.
    item: &'a Element,
    /// The interaction, the first of those that a text or parts hold.
    pub(super) interaction: &'a Element,
    /// What of the body stands before the interaction, or holds it.
    pub(super) before: Vec<Node>,
    /// What of the text the interaction itself holds.
    pub(super) asked_after: Vec<Node>,
    /// The guide and the explanation, which end the body.
    after: &'a [Node],
    /// What stands in the way so far.
    obstacles: Vec<Obstacle>,
}

/// The interactions that nodes of a body hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Interactions {
    /// None that a question is read by.
    None,
    /// One that stands by itself, at this place.
    One(usize),
    /// One field at the end of a paragraph, the last node.
    Field,
    /// One or more in the text.
    InText,
    /// Several that stand by themselves, or parts, from this place on.
    Parts(usize),
}

impl Interactions {
    /// The interactions of `body`, that of the item or of the part whose
    /// response is `response`.
    pub(super) fn of(body: &[Node], response: &str) -> Self {
        let stands = |node: &Node| {
            node.element().is_some_and(|element| {
                let is_custom = element.name == "qti-portable-custom-interaction";
                BLOCKS.contains(&element.name.as_str())
                    && (!is_custom
                        || element.attribute("custom-interaction-type-identifier")
                            == Some(RECORDING))
            })
        };
        let is_part = |node: &Node| stands(node) || parts::is_part(node);
        let Some(first) = body.iter().position(is_part) else {
            return Self::in_text(body, response);
        };
        if parts::is_part(&body[first]) || body.iter().filter(|node| is_part(node)).count() > 1 {
            Self::Parts(first)
        } else {
            Self::One(first)
        }
    }

    /// The interactions in the text `body`.
    fn in_text(body: &[Node], response: &str) -> Self {
        let mut found = Vec::new();
        collect_in_text(body, &mut found);
        let is_field = matches!(found.as_slice(), [field] if field.name == typed::INTERACTION
            && field.attribute("response-identifier") == Some(response)
            && body.last().is_some_and(typed::ends_with_field));
        match found.as_slice() {
            [] => Self::None,
            _ if is_field => Self::Field,
            _ => Self::InText,
        }
    }
}

/// Adds the interactions in the text `nodes` to `found`.
fn collect_in_text<'a>(nodes: &'a [Node], found: &mut Vec<&'a Element>) {
    for element in nodes.iter().filter_map(Node::element) {
        if gaps::IN_TEXT.contains(&element.name.as_str()) {
            found.push(element);
        }
        collect_in_text(&element.content, found);
    }
}

/// Whether `node`, of the end of a body, belongs to no text.
fn is_beside(node: &Node) -> bool {
    node.is_white_space()
        || node.element().is_some_and(|element| {
            element.name == "qti-feedback-block" || element.name == scoring::RUBRIC
        })
}

impl<'a> Reading<'a> {
    /// The question that `item` holds, as far as one states it.
    ///
    /// # Errors
    ///
    /// Returns what stands in the way of reading one at all.
    pub(super) fn question(item: &'a Element) -> Result<Question, Vec<Obstacle>> {
        let Some(body) = item.first("qti-item-body") else {
            return Err(unlike_a_question(item));
        };
        let catalogs = item.first(catalogs::INFO);
        let (content, videos) = videos::read(body.content.clone(), catalogs);
        let help = help::read(&content, catalogs);
        let end = content
            .iter()
            .rposition(|node| !is_beside(node))
            .map_or(0, |last| last + 1);
        let (body, after) = content.split_at(end);
        if Interactions::of(body, RESPONSE) == Interactions::None {
            return Err(unlike_a_question(item));
        }
        let mut reading = Reading {
            item,
            interaction: item,
            before: Vec::new(),
            asked_after: Vec::new(),
            after,
            obstacles: Vec::new(),
        };
        let (body, sounds) = sounds::read(body.to_vec(), catalogs);
        let (instructions, body) = reading.instructions(&body);
        let read = reading.part(body, RESPONSE);
        let common = reading.common((sounds, videos, help), instructions);
        let mut obstacles = reading.obstacles;
        if let (Some(common), Some((asked, answers)), true) = (common, read, obstacles.is_empty()) {
            return Ok(Question {
                common,
                asked,
                answers,
            });
        }
        for obstacle in unknown_parts(item) {
            add(obstacle, &mut obstacles);
        }
        Err(obstacles)
    }

    /// What `body` asks, that of the item or of the part whose response is
    /// `response`, and the answers.
    pub(super) fn part(&mut self, body: &[Node], response: &str) -> Option<(Asked, Answers)> {
        let mut found = Vec::new();
        let interactions = Interactions::of(body, response);
        let (before, interaction) = match interactions {
            Interactions::None => return None,
            Interactions::One(place) | Interactions::Parts(place) => {
                (&body[..place], body[place].element()?)
            }
            Interactions::Field | Interactions::InText => {
                collect_in_text(body, &mut found);
                (body, *found.first()?)
            }
        };
        let mut reading = Reading {
            item: self.item,
            interaction,
            before: before.to_vec(),
            asked_after: Vec::new(),
            after: self.after,
            obstacles: mem::take(&mut self.obstacles),
        };
        let answers = match interactions {
            Interactions::Field => {
                Typed::read(&mut reading).map(|(typed, points)| (Answers::Typed(typed), points))
            }
            Interactions::InText => {
                Gaps::read(&mut reading).map(|(gaps, points)| (Answers::Gaps(gaps), points))
            }
            Interactions::Parts(place) => Parts::read(&mut reading, &body[place..])
                .map(|(parts, points)| (Answers::Parts(parts), points)),
            Interactions::One(_) | Interactions::None => reading.answers(),
        };
        let text = reading.text(matches!(interactions, Interactions::Parts(_)));
        let look = match interactions {
            Interactions::One(_) | Interactions::Field => Look::read(interaction),
            _ => Look::default(),
        };
        self.obstacles = reading.obstacles;
        let (answers, points) = answers?;
        Some((
            Asked {
                text: text?,
                points,
                look,
            },
            answers,
        ))
    }

    /// The kind and the answers that the interaction makes, which stands by
    /// itself, and the points of the question, if it has points as a whole.
    fn answers(&mut self) -> Option<(Answers, Option<Points>)> {
        Some(match self.interaction.name.as_str() {
            "qti-choice-interaction" => {
                if self.declaration()?.attribute("cardinality") == Some("multiple") {
                    let (answers, points) = SeveralAnswers::read(self)?;
                    (Answers::SeveralAnswers(answers), points)
                } else {
                    let (answers, points) = OneAnswer::read(self)?;
                    (Answers::OneAnswer(answers), points)
                }
            }
            "qti-match-interaction" => {
                let (answers, points) = Statements::read(self)?;
                (Answers::Statements(answers), points)
            }
            "qti-extended-text-interaction" => {
                let (essay, points) = Essay::read(self);
                (Answers::Essay(essay), points)
            }
            gaps::BANK => {
                let (gaps, points) = Gaps::read_bank(self)?;
                (Answers::Gaps(gaps), points)
            }
            words::INTERACTION => {
                let (words, points) = Words::read(self)?;
                (Answers::Words(words), points)
            }
            places::INTERACTION => {
                let (places, points) = Places::read(self)?;
                (Answers::Places(places), points)
            }
            labels::INTERACTION => {
                let (labels, points) = Labels::read(self)?;
                (Answers::Labels(labels), points)
            }
            _ => {
                let (spoken, points) = Spoken::read(self)?;
                (Answers::Spoken(spoken), points)
            }
        })
    }

    /// What asks: the text before the interaction, or that holds it, its
    /// prompt, and the text it holds; or what stands before `parts`, which
    /// may lack words.
    fn text(&mut self, parts: bool) -> Option<Text> {
        let mut nodes = mem::take(&mut self.before);
        if parts && nodes.iter().all(Node::is_white_space) {
            return Some(Text::default());
        }
        let prompt = self.interaction.first("qti-prompt").filter(|_| !parts);
        let asks = prompt.iter().flat_map(|prompt| &prompt.content).cloned();
        if self.asked_after.is_empty() {
            nodes.extend(asks);
        } else {
            // Words of the prompt stand in a block before others.
            nodes.extend(
                Text::of(&asks.collect::<Vec<_>>())
                    .iter()
                    .flat_map(Text::blocks),
            );
            nodes.append(&mut self.asked_after);
        }
        let holder = prompt.map_or("qti-item-body", |prompt| prompt.name.as_str());
        self.noted(Text::of(&nodes), holder)
    }

    /// The identifier of the response that the interaction gives.
    pub(super) fn response(&self) -> &'a str {
        self.interaction
            .attribute("response-identifier")
            .unwrap_or_default()
    }

    /// The declaration of the response that the interaction gives.
    pub(super) fn declaration(&mut self) -> Option<&'a Element> {
        self.declaration_of(self.response())
    }

    /// The declaration of the response `identifier`.
    pub(super) fn declaration_of(&mut self, identifier: &str) -> Option<&'a Element> {
        let declaration = self
            .item
            .all("qti-response-declaration")
            .find(|declaration| declaration.attribute("identifier") == Some(identifier));
        if declaration.is_none() {
            self.lacks("qti-response-declaration");
        }
        declaration
    }

    /// The identifiers that `declaration` states as the right response, at
    /// least one.
    pub(super) fn right_identifiers(&mut self, declaration: &Element) -> Option<Vec<Identifier>> {
        let right: Option<Vec<_>> = scoring::right_values(declaration)
            .iter()
            .map(|value| value.parse().ok())
            .collect();
        let right = right.filter(|right| !right.is_empty());
        if right.is_none() {
            self.lacks("qti-correct-response");
        }
        right
    }

    /// The rules that score the response `identifier`, if there are any.
    fn rules_of(&self, identifier: &str) -> Option<&'a Element> {
        scoring::rules_of(self.item.first("qti-response-processing")?, identifier)
    }

    /// The points of the right response `identifier`, without a mapping.
    pub(super) fn points_of(&self, identifier: &str) -> Option<Points> {
        scoring::points_when_right(self.rules_of(identifier)?)
    }

    /// What a response `identifier` other than the right one takes away,
    /// without a mapping.
    pub(super) fn cost_of(&self, identifier: &str) -> Points {
        self.rules_of(identifier)
            .map_or(Points::ZERO, scoring::cost_when_wrong)
    }

    /// The patterns that give points to the response `identifier`.
    pub(super) fn patterns_of(&self, identifier: &str) -> Vec<String> {
        scoring::patterns(self.rules_of(identifier), identifier)
    }

    /// The points of the right response, without a mapping.
    pub(super) fn points_when_right(&self) -> Option<Points> {
        self.points_of(self.response())
    }

    /// What another response than the right one takes away, without a
    /// mapping.
    pub(super) fn cost_when_wrong(&self) -> Points {
        self.cost_of(self.response())
    }

    /// The points for the response `identifier` and others where all are
    /// right, if that gives any.
    pub(super) fn points_together(&self, identifier: &str) -> Option<Points> {
        scoring::points_together(self.rules_of(identifier)?)
    }

    /// The points of the response `identifier` by itself.
    pub(super) fn points_each(&mut self, identifier: &str) -> Option<Points> {
        let declaration = self.declaration_of(identifier)?;
        match Mapped::of(declaration) {
            Some(mapped) => mapped.entries.first().map(|(_, points)| *points),
            None => self.points_of(identifier),
        }
    }

    /// The points for all responses of the item where each is right, if that
    /// alone gives any.
    pub(super) fn points_of_all(&self) -> Option<Points> {
        let processing = self.item.first("qti-response-processing")?;
        let mut conditions = processing.all("qti-response-condition");
        let only = conditions.next().filter(|_| conditions.next().is_none())?;
        scoring::points_together(only)
    }

    /// What the points of the response of `declaration` are given for, and
    /// the points.
    pub(super) fn points_for(&self, declaration: &Element) -> (PointsFor, Option<Points>) {
        match Mapped::of(declaration) {
            Some(mapped) => {
                let points = mapped.entries.first().map(|(_, points)| *points);
                (PointsFor::Each, points)
            }
            None => (PointsFor::All, self.points_when_right()),
        }
    }

    /// The same of a question of which a wrong value takes points away unless
    /// it states otherwise, with `right` right ones of which `choose` says
    /// how many are chosen.
    pub(super) fn points_for_several(
        &self,
        declaration: &Element,
        right: usize,
        choose: &HowMany,
    ) -> (PointsFor, Option<Points>) {
        let (points_for, points) = self.points_for(declaration);
        let takes_nothing = declaration
            .first("qti-mapping")
            .is_some_and(|mapping| mapping.attribute("lower-bound").is_none());
        if takes_nothing && choose.is_within(right) {
            (PointsFor::EachRight, points)
        } else {
            (points_for, points)
        }
    }

    /// The most points that a marker gives.
    pub(super) fn points_of_marker(&self) -> Option<Points> {
        let score = self
            .item
            .all("qti-outcome-declaration")
            .find(|outcome| outcome.attribute("identifier") == Some(SCORE))?;
        score.attribute("normal-maximum")?.trim().parse().ok()
    }

    /// The guide for markers after the interaction, if there is one.
    pub(super) fn guide(&mut self) -> Option<Text> {
        self.text_after(scoring::RUBRIC)
    }

    /// The text of the first element `name` after the interaction, if there
    /// is one. What no text of a question holds is noted.
    fn text_after(&mut self, name: &str) -> Option<Text> {
        let content = self
            .after
            .iter()
            .filter_map(Node::element)
            .find(|element| element.name == name)
            .and_then(|element| element.first("qti-content-body"))?;
        self.noted(Text::of(&content.content), name)
    }

    /// Notes that the item lacks `part`.
    pub(super) fn lacks(&mut self, part: &str) {
        add(Obstacle::Missing(part.to_owned()), &mut self.obstacles);
    }

    /// The line that `element` holds.
    pub(super) fn line(&mut self, element: &Element) -> Option<Line> {
        self.noted(Line::of(&element.content), &element.name)
    }

    /// Notes that no question states the attribute `name` of `element` as
    /// the item does.
    pub(super) fn refuses(&mut self, name: &str, element: &str) {
        let obstacle = Obstacle::Attribute {
            element: element.to_owned(),
            name: name.to_owned(),
        };
        add(obstacle, &mut self.obstacles);
    }

    /// The instructions that `body` begins with, if it does, and the rest.
    fn instructions<'b>(&mut self, body: &'b [Node]) -> (Option<Text>, &'b [Node]) {
        let first = body.iter().position(|node| !node.is_white_space());
        let block = first.and_then(|first| body[first].element());
        let block = block.filter(|block| {
            block.name == scoring::RUBRIC && block.attribute("use") == Some(INSTRUCTIONS.0)
        });
        let content = block.and_then(|block| block.first("qti-content-body"));
        match (first, content) {
            (Some(first), Some(content)) => (
                self.noted(Text::of(&content.content), scoring::RUBRIC),
                &body[first + 1..],
            ),
            _ => (None, body),
        }
    }

    /// What the item states whatever the kind of the question, whose text
    /// has these `sounds`, whose texts have these `videos` and this `help`,
    /// and which has `instructions` before it.
    fn common(
        &mut self,
        (sounds, videos, help): (Vec<PlayedSound>, Vec<Video>, Vec<Help>),
        instructions: Option<Text>,
    ) -> Option<Common> {
        let language = self.item.attribute("xml:lang");
        let language = language.and_then(|tag| tag.parse::<Language>().ok());
        if language.is_none() {
            self.lacks("xml:lang of qti-assessment-item");
        }
        let explanation = self.text_after("qti-feedback-block");
        Some(Common {
            title: self.item.attribute("title")?.to_owned(),
            language: language?,
            passage: self
                .item
                .first("qti-assessment-stimulus-ref")
                .and_then(PassageReference::read),
            sounds,
            videos,
            help,
            instructions,
            explanation,
            questions: self
                .item
                .attribute("data-questions")
                .and_then(|stated| stated.parse().ok())
                .filter(|questions| (1..=MAX_QUESTIONS).contains(questions)),
        })
    }

    /// The text `read` from the element `holder`, or a note of what no text
    /// of a question holds.
    fn noted<T>(&mut self, read: Result<T, TextError>, holder: &str) -> Option<T> {
        read.map_err(|error| add(error.obstacle(holder), &mut self.obstacles))
            .ok()
    }
}

/// What keeps `item`, which holds the interaction of no kind of question,
/// from being one.
fn unlike_a_question(item: &Element) -> Vec<Obstacle> {
    let mut obstacles = Vec::new();
    if let Some(body) = item.first("qti-item-body") {
        interactions(body, &mut obstacles);
    }
    if obstacles.is_empty() {
        add(
            Obstacle::Missing("an interaction".to_owned()),
            &mut obstacles,
        );
    }
    for obstacle in unknown_parts(item) {
        add(obstacle, &mut obstacles);
    }
    obstacles
}

/// Adds each interaction in `element` to `obstacles`.
fn interactions(element: &Element, obstacles: &mut Vec<Obstacle>) {
    for child in element.elements() {
        if child.name.ends_with("-interaction") {
            add(Obstacle::Element(child.name.clone()), obstacles);
        } else {
            interactions(child, obstacles);
        }
    }
}

/// The elements of `item` that no question holds.
fn unknown_parts(item: &Element) -> impl Iterator<Item = Obstacle> {
    item.elements()
        .filter(|element| !KEPT.contains(&element.name.as_str()))
        .map(|element| Obstacle::Element(label(element)))
}
