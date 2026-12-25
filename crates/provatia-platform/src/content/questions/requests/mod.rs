//! The members of a request that state a question or a passage.

mod answers;
mod help;
mod look;
mod parts;
mod pictures;
mod places;
mod scope;
mod sounds;
mod videos;

use std::iter;

use provatia_api::{Members, member};
use provatia_qti::Language;
use scope::Scope;
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use super::QuestionKind;
use super::documents::passage::Passage;
use super::documents::points::{Points, PointsError};
use super::documents::texts::Text;
use super::documents::{Answers, Asked, Common, MAX_QUESTIONS, Question};
use crate::api::problem::ApiError;
use crate::content::endpoints::version;
use crate::id::{ItemId, RootId, StimulusId};
use crate::text::{bounded, check_one_line};

/// The characters of a title at most.
const MAX_TITLE_CHARACTERS: usize = 200;

/// A question to create.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NewQuestion {
    /// The root to store it in, which holds the files its texts name, as
    /// the first of them was answered with; that of its passage or a root of
    /// its own when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) root: Option<RootId>,
    /// The passage it is about, whose root holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) passage: Option<StimulusId>,
    /// The question.
    #[serde(flatten)]
    pub(crate) question: Question,
}

/// A change of a question.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ChangedQuestion {
    /// The number of the version it changes, as it was read.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
    /// The question as changed, whole.
    #[serde(flatten)]
    pub(crate) question: Question,
}

/// A passage to create.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NewPassage {
    /// The root to store it in, which holds the files its text names, as
    /// the first of them was answered with; a root of its own when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) root: Option<RootId>,
    /// The passage.
    #[serde(flatten)]
    pub(crate) passage: Passage,
}

/// A change of a passage.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ChangedPassage {
    /// The number of the version it changes, as it was read.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
    /// The passage as changed, whole.
    #[serde(flatten)]
    pub(crate) passage: Passage,
}

/// What a question that is not saved is previewed as.
#[derive(Debug)]
pub(crate) enum PreviewedQuestion {
    /// A question to create.
    New(NewQuestion),
    /// A change of the question of the item.
    Changed(ItemId, ChangedQuestion),
}

/// The question to create that `members` state.
pub(crate) fn new_question(members: &mut Members<ApiError>) -> Option<NewQuestion> {
    let root = members.optional("root", member::identifier::<RootId>);
    let passage = members.optional("passage", member::identifier::<StimulusId>);
    let question = question(members)?;
    Some(NewQuestion {
        root,
        passage,
        question,
    })
}

/// The change of a question that `members` state.
pub(crate) fn changed_question(members: &mut Members<ApiError>) -> Option<ChangedQuestion> {
    let version = members.required("version", version);
    let question = question(members)?;
    Some(ChangedQuestion {
        version: version?,
        question,
    })
}

/// The question to preview that `members` state: a change where they name
/// an item.
pub(crate) fn previewed_question(members: &mut Members<ApiError>) -> Option<PreviewedQuestion> {
    let mut is_change = false;
    let item = members.optional("item", |value| {
        is_change = true;
        member::identifier::<ItemId>(value)
    });
    if is_change {
        let changed = changed_question(members)?;
        Some(PreviewedQuestion::Changed(item?, changed))
    } else {
        new_question(members).map(PreviewedQuestion::New)
    }
}

/// The passage to create that `members` state.
pub(crate) fn new_passage(members: &mut Members<ApiError>) -> Option<NewPassage> {
    let root = members.optional("root", member::identifier::<RootId>);
    let passage = passage(members)?;
    Some(NewPassage { root, passage })
}

/// The change of a passage that `members` state.
pub(crate) fn changed_passage(members: &mut Members<ApiError>) -> Option<ChangedPassage> {
    let version = members.required("version", version);
    let passage = passage(members)?;
    Some(ChangedPassage {
        version: version?,
        passage,
    })
}

/// The passage that `members` state.
fn passage(members: &mut Members<ApiError>) -> Option<Passage> {
    let title = members.required("title", title);
    let language = members.required("language", member::parsed::<Language>);
    let text = members.required("text", member::parsed::<Text>);
    let texts = text.as_ref().map(|text| [text]);
    let texts = texts.as_ref().map(<[_; 1]>::as_slice);
    let sounds = sounds::of_passage(members, texts);
    let videos = videos::read(members, texts);
    let help = help::read(members);
    let passage = Passage {
        title: title?,
        language: language?,
        text: text?,
        sounds,
        videos,
        help: help?,
    };
    help::match_with(members, &passage.help, &passage.named_help());
    Some(passage)
}

/// The question `members` state.
fn question(members: &mut Members<ApiError>) -> Option<Question> {
    let kind = members.required("kind", member::enumerated::<QuestionKind>);
    let language = members.required("language", member::parsed::<Language>);
    let text = text(members, kind == Some(QuestionKind::Parts));
    let title = members.optional("title", title);
    let instructions = members.optional("instructions", silent_text);
    let explanation = members.optional("explanation", soundless_text);
    let questions = members.optional("questions", questions);
    let title = title.or_else(|| {
        let title = text.as_ref()?.title();
        if title.is_none() {
            members.fault("title", "is required, since the text holds no word");
        }
        title
    });
    let Some(kind) = kind else {
        members.disregard_unread();
        return None;
    };
    let points = members.optional("points", points);
    let mut scope = Scope::default();
    let answers = if kind == QuestionKind::Parts {
        parts::read(members, points.is_some(), &mut scope).map(Answers::Parts)
    } else {
        answers::read(members, kind, text.as_ref(), &mut scope)
    };
    let look = look::read(members, answers.as_ref());
    let mut texts = text
        .as_ref()
        .zip(answers.as_ref())
        .map(|(text, answers)| texts_of(text, answers));
    let sounds = sounds::of_question(members, texts.as_deref());
    if let Some(texts) = &mut texts {
        texts.extend(&explanation);
    }
    let videos = videos::read(members, texts.as_deref());
    let help = help::read(members);
    let answers = answers?;
    let question = Question {
        common: Common {
            title: title?,
            language: language?,
            passage: None,
            sounds,
            videos,
            help: help?,
            instructions,
            explanation,
            questions,
        },
        asked: Asked {
            text: text?,
            points: points_of(members, points, &answers),
            look,
        },
        answers,
    };
    help::match_with(members, &question.common.help, &question.named_help());
    Some(question)
}

/// The texts of a question that may play a sound or a video: its own,
/// `text`, and those of the parts of `answers`.
fn texts_of<'a>(text: &'a Text, answers: &'a Answers) -> Vec<&'a Text> {
    let parts = match answers {
        Answers::Parts(parts) => parts.parts.as_slice(),
        _ => &[],
    };
    let of_parts = parts.iter().map(|part| &part.asked.text);
    iter::once(text).chain(of_parts).collect()
}

/// The text that asks, which a question may lack where `is_optional`.
fn text(members: &mut Members<ApiError>, is_optional: bool) -> Option<Text> {
    let mut is_stated = false;
    let text = members.optional("text", |value| {
        is_stated = true;
        member::parsed::<Text>(value)
    });
    if !is_stated && !is_optional {
        members.fault("text", "is required");
    }
    text.or_else(|| (!is_stated && is_optional).then(Text::default))
}

/// The points of what `answers` answer: those `stated`, or 1, and none where
/// the options or the parts have their own.
fn points_of(
    members: &mut Members<ApiError>,
    stated: Option<Points>,
    answers: &Answers,
) -> Option<Points> {
    match answers {
        Answers::Parts(_) => stated,
        Answers::OneAnswer(answers) if answers.options_have_points() => {
            if stated.is_some() {
                members.fault("points", "must not be stated beside points of the options");
            }
            None
        }
        _ => Some(stated.unwrap_or(Points::ONE)),
    }
}

/// The title of a question or a passage.
fn title(value: &Value) -> Result<String, String> {
    bounded(&member::string(value)?, MAX_TITLE_CHARACTERS).map_err(|error| error.to_string())
}

/// Points that a question states.
fn points(value: &Value) -> Result<Points, String> {
    value
        .as_f64()
        .ok_or(PointsError)
        .and_then(Points::try_from)
        .map_err(|error| error.to_string())
}

/// How many questions one stands for.
fn questions(value: &Value) -> Result<u32, String> {
    let questions = answers::number(value)?;
    if questions > MAX_QUESTIONS {
        return Err(format!("must be at most {MAX_QUESTIONS}"));
    }
    Ok(questions)
}

/// The path of a file.
fn path(value: &Value) -> Result<String, String> {
    let path = member::string(value)?;
    if path.trim().is_empty() {
        return Err("must be the path of a file".to_owned());
    }
    check_one_line(&path).map_err(|error| error.to_string())?;
    Ok(path)
}

/// A text that holds no sound, since nothing beside it says what stands for
/// one.
fn soundless_text(value: &Value) -> Result<Text, String> {
    let text = member::parsed::<Text>(value)?;
    if text.sounds().next().is_some() {
        return Err("must hold no audio".to_owned());
    }
    Ok(text)
}

/// A text that holds neither a sound nor a video, for the same reason.
fn silent_text(value: &Value) -> Result<Text, String> {
    let text = soundless_text(value)?;
    if text.videos().next().is_some() {
        return Err("must hold no video".to_owned());
    }
    Ok(text)
}
