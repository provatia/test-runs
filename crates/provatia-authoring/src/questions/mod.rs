//! The QTI 3.0.1 documents of questions, written and read back: what those
//! of every kind share here, and a file for each kind, with what its
//! answers state, how the document says it, and how it is read from one.

pub mod bank;
pub mod choices;
pub mod essay;
pub mod gaps;
pub mod help;
pub mod labels;
pub mod look;
pub mod one_answer;
pub mod parts;
pub mod passage;
pub mod pictures;
pub mod places;
pub mod points;
pub mod several_answers;
pub mod sounds;
pub mod spoken;
pub mod statements;
pub mod texts;
pub mod typed;
pub mod videos;
pub mod words;

mod catalogs;
mod direction;
mod formulas;
pub(crate) mod limits;
mod reading;
mod scoring;
mod tree;

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{AssessmentItem, Identifier, Language};
use serde::Serialize;
use utoipa::ToSchema;

use direction::is_right_to_left;
use essay::Essay;
use gaps::Gaps;
use help::Help;
use labels::Labels;
use look::Look;
use one_answer::OneAnswer;
use parts::Parts;
use passage::PassageReference;
use places::Places;
use points::Points;
use reading::Reading;
use scoring::Scoring;
use several_answers::SeveralAnswers;
use sounds::PlayedSound;
use spoken::Spoken;
use statements::Statements;
use texts::Text;
use tree::{Element, Node, replaced};
use typed::Typed;
use videos::Video;
use words::Words;

pub use tree::Obstacle;

/// The response variable of a question.
const RESPONSE: &str = "RESPONSE";

/// The outcome of a question, its score.
const SCORE: &str = "SCORE";

/// The outcome that shows the explanation of a question once it is
/// answered.
const FEEDBACK: &str = "FEEDBACK";

/// The value of that outcome, and the identifier of the explanation.
const EXPLANATION: &str = "EXPLANATION";

/// The most questions one can stand for.
pub const MAX_QUESTIONS: u32 = 999;

/// A question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Question {
    /// What it states whatever its kind.
    #[serde(flatten)]
    pub common: Common,
    /// What it asks.
    #[serde(flatten)]
    pub asked: Asked,
    /// Its kind and its answers.
    #[serde(flatten)]
    pub answers: Answers,
}

/// The kind of a question, and the answers it states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answers {
    /// Options, one of them right, of which a candidate chooses one.
    OneAnswer(OneAnswer),
    /// Options, one or more of them right, of which a candidate chooses as
    /// many as they think right.
    SeveralAnswers(SeveralAnswers),
    /// Statements, for each of which a candidate chooses a column, or which
    /// they match with one or several.
    Statements(Statements),
    /// A number or a text that a candidate types.
    Typed(Typed),
    /// A text that a candidate writes and a marker scores.
    Essay(Essay),
    /// An answer that a candidate records and a marker scores.
    Spoken(Spoken),
    /// A text with gaps that a candidate fills.
    Gaps(Gaps),
    /// Words of a text, of which a candidate marks the right ones.
    Words(Words),
    /// Places on a picture, of which a candidate chooses the right ones.
    Places(Places),
    /// Places on a picture, on which a candidate puts words or pictures.
    Labels(Labels),
    /// Parts, each of another kind.
    Parts(Parts),
}

provatia_api::named_values! {
    /// The kind of a question, by the answers it states.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AnswerKind("a kind of question", "The kind of a question.") {
        /// Options, one of them right, of which a candidate chooses one.
        OneAnswer = "one_answer",
        /// Options, one or more of them right, of which a candidate chooses
        /// as many as they think right.
        SeveralAnswers = "several_answers",
        /// Statements, for each of which a candidate chooses a column, or
        /// which they match with one or several.
        Statements = "statements",
        /// A number or a text that a candidate types.
        Typed = "typed",
        /// A text that a candidate writes and a marker scores.
        Essay = "essay",
        /// An answer that a candidate records and a marker scores.
        Spoken = "spoken",
        /// A text with gaps that a candidate fills.
        Gaps = "gaps",
        /// Words of a text, of which a candidate marks the right ones.
        Words = "words",
        /// Places on a picture, of which a candidate chooses the right ones.
        Places = "places",
        /// Places on a picture, on which a candidate puts words or pictures.
        Labels = "labels",
        /// Parts, each of another kind.
        Parts = "parts",
    }
}

/// What a question of any kind states beside its answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Common {
    /// Its title, by which staff find it. When a request states none, the
    /// first words of its text, cut after a word at 100 characters at most;
    /// a text that holds no word has to be given one.
    #[schema(required = false, min_length = 1, max_length = 200)]
    pub title: String,
    /// The language of its texts, as a language tag of BCP 47, which also
    /// gives the direction they run in. A request has to state it; only an
    /// imported item may lack it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = String, required = false, example = "en")]
    pub language: Option<Language>,
    /// The passage it is about, which the client names otherwise.
    #[serde(skip)]
    pub passage: Option<PassageReference>,
    /// The sounds of its texts, one for each file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub sounds: Vec<PlayedSound>,
    /// The videos of its texts, one for each file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    pub videos: Vec<Video>,
    /// The help with words of its texts, each a `span` that names its help
    /// in `data-catalog-idref`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false, max_items = 50)]
    pub help: Vec<Help>,
    /// What candidates are told before the text, such as how to work.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub instructions: Option<Text>,
    /// Why the right answer is right, which candidates read only where
    /// their review shows it. It holds no sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub explanation: Option<Text>,
    /// How many questions of a paper it stands for, by which candidates and
    /// staff number and count it: one when absent. Where each answer is a
    /// question of its own, as many as it has right answers, such as 10 for
    /// a text whose ten gaps are questions 11 to 20.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 999)]
    pub questions: Option<u32>,
}

/// What a question asks, or a part of one, and what it gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Asked {
    /// Its text: one or more blocks, such as paragraphs, in the markup of
    /// QTI's HTML subset. A sound stands by itself between them. A question
    /// in parts may have none.
    #[serde(skip_serializing_if = "Text::is_empty")]
    pub text: Text,
    /// Its points, 1 when a request states none, which it gives for what its
    /// kind says; absent where its options or its parts have their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Points, nullable = false)]
    pub points: Option<Points>,
    /// How its answers look.
    #[serde(skip_serializing_if = "Look::is_default")]
    #[schema(required = false)]
    pub look: Look,
}

/// What a kind of question writes the document of an item from, beside its
/// answers.
struct Ask<'a> {
    /// The text that asks.
    text: &'a Text,
    /// The points it gives.
    points: Points,
    /// How the answers look.
    look: &'a Look,
    /// The response variable.
    response: &'a str,
    /// Whether the question has an explanation.
    explained: bool,
    /// Whether it is a part of a question.
    is_part: bool,
}

/// What a kind of question adds to the document of an item.
struct Written {
    /// The declarations of the responses.
    responses: Vec<Element>,
    /// What the body holds after the text that comes before it.
    body: Vec<Node>,
    /// How the responses are scored.
    scoring: Scoring,
}

impl Question {
    /// The document of the item `identifier` of the question. Members that
    /// are right each by itself can make one that is not valid, such as two
    /// texts that use one `id`: [`Question::read`] tells.
    #[must_use]
    pub fn document(&self, identifier: &Identifier) -> String {
        tree::written(&self.item(identifier), |document| {
            AssessmentItem::read(document).map(|item| item.to_xml())
        })
    }

    /// The question with each file that it names as a key of `renamed` named as
    /// the value beside it.
    ///
    /// # Errors
    ///
    /// As [`Question::read`], of a question that it could not read before.
    pub fn with_files(self, renamed: &BTreeMap<String, String>) -> Result<Self, Vec<Obstacle>> {
        if renamed.is_empty() {
            return Ok(self);
        }
        let document = self.document(&Identifier::from_static("question"));
        let mut item = AssessmentItem::read(&document).map_err(|error| vec![error.into()])?;
        item.rewrite_asset_references(tree::renamed(renamed));
        Self::read(&item.to_xml())
    }

    /// The help that its texts name.
    pub(crate) fn named_help(&self) -> BTreeSet<String> {
        let item = self.item(&Identifier::from_static("question"));
        let body = item.first("qti-item-body");
        body.map_or_default(|body| help::named(&body.content))
    }

    /// The item `identifier` of the question.
    fn item(&self, identifier: &Identifier) -> Element {
        let common = &self.common;
        let explained = common.explanation.is_some();
        let ask = Ask {
            text: &self.asked.text,
            points: self.asked.points.unwrap_or(Points::ONE),
            look: &self.asked.look,
            response: RESPONSE,
            explained,
            is_part: false,
        };
        let written = match &self.answers {
            Answers::Parts(parts) => parts.write(&ask, self.asked.points),
            answers => answers.write(&ask),
        };
        let is_right_to_left = common.language.as_ref().is_some_and(is_right_to_left);
        let mut content = Vec::from_iter(common.instructions.as_ref().map(instructions));
        content.extend(sounds::written(written.body, &common.sounds));
        content.extend(common.explanation.as_ref().map(explanation));
        let body = Element::new("qti-item-body")
            .with_optional("dir", is_right_to_left.then_some("rtl"))
            .children(videos::written(content, &common.videos));
        let shown = explained.then(|| Node::Element(scoring::outcome(FEEDBACK, "identifier")));
        let passage = common.passage.as_ref().map(PassageReference::write);
        let catalogs = catalogs::info(
            sounds::catalogs(common.sounds.iter().map(|played| &played.sound))
                .chain(videos::catalogs(&common.videos))
                .chain(common.help.iter().map(Help::write)),
        );
        let processing = written.scoring.processing(explained);
        Element::new("qti-assessment-item")
            .with("xmlns", tree::QTI)
            .with("identifier", identifier)
            .with("title", &common.title)
            .with("adaptive", false)
            .with("time-dependent", false)
            .with_optional("xml:lang", common.language.as_ref().map(Language::as_str))
            .with_optional("data-questions", common.questions)
            .children(written.responses.into_iter().map(Node::Element))
            .children(sounds::declarations(&common.sounds))
            .child(written.scoring.declaration())
            .children(shown)
            .children(passage.map(Node::Element))
            .child(body)
            .children(catalogs.map(Node::Element))
            .children(processing.map(Node::Element))
    }

    /// The question that `document`, the document of an item, holds.
    ///
    /// # Errors
    ///
    /// Returns what stands in the way where writing the question again
    /// would give another item, so that something of it would be lost, or
    /// where the item has more of something than a question states.
    pub fn read(document: &str) -> Result<Self, Vec<Obstacle>> {
        let item = AssessmentItem::read(document).map_err(|error| vec![error.into()])?;
        let held = Element::parse(&item.to_xml()).map_err(|error| vec![error.into()])?;
        let question = Reading::question(&held)?;
        let exceeded = limits::exceeded(limits::of_question(&question));
        let written = question.document(&item.identifier);
        tree::unless_lost(question, exceeded, &held, &written)
    }

    /// The question that `document`, the document of an item, holds, as
    /// [`Question::read`] reads it, for who writes no document of it, so that
    /// what a question does not state stands in no way, nor a block around
    /// the interaction; and whether each candidate sees its options in an
    /// order of their own. `None` when it holds none.
    #[must_use]
    pub fn read_only(document: &str) -> Option<(Self, bool)> {
        let item = AssessmentItem::read(document).ok()?;
        let held = Element::parse(&item.to_xml()).ok()?;
        let is_shuffled =
            tree::every(&held.content).any(|element| element.attribute("shuffle") == Some("true"));
        let question = Reading::question(&held)
            .or_else(|_| Reading::question(&reading::without_blocks(held)))
            .ok()?;
        Some((question, is_shuffled))
    }
}

impl Answers {
    /// The answers to `ask` as a part of an item.
    fn write(&self, ask: &Ask<'_>) -> Written {
        let mut written = match self {
            Self::OneAnswer(answers) => answers.write(ask),
            Self::SeveralAnswers(answers) => answers.write(ask),
            Self::Statements(answers) => answers.write(ask),
            Self::Typed(answers) => answers.write(ask),
            Self::Essay(essay) => essay.write(ask),
            Self::Spoken(spoken) => spoken.write(ask),
            Self::Gaps(gaps) => gaps.write(ask),
            Self::Words(words) => words.write(ask),
            Self::Places(places) => places.write(ask),
            Self::Labels(labels) => labels.write(ask),
            Self::Parts(parts) => parts.write(ask, None),
        };
        if !ask.look.is_default() {
            written.body = replaced(written.body, &mut |element| {
                let is_answered = element.attribute("response-identifier") == Some(ask.response);
                is_answered.then(|| ask.look.write(element))
            });
        }
        written
    }
}

/// The use and the view of the block of instructions.
const INSTRUCTIONS: (&str, &str) = ("instructions", "candidate");

/// The block that shows `text` to candidates before the question.
fn instructions(text: &Text) -> Node {
    scoring::rubric(INSTRUCTIONS, text)
}

/// The block that shows `text` once the question is answered, where the
/// review of a test lets it.
fn explanation(text: &Text) -> Node {
    let content = Element::new("qti-content-body").children(text.nodes().iter().cloned());
    let block = Element::new("qti-feedback-block")
        .with("outcome-identifier", FEEDBACK)
        .with("identifier", EXPLANATION)
        .with("show-hide", "show")
        .child(content);
    Node::Element(block)
}
