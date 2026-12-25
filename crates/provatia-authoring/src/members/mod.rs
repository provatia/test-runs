//! The members of a JSON object by which an author states a question or a
//! passage, each fault recorded at the member that holds it.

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

use provatia_api::text::check_one_line;
use provatia_api::{Members, RequestError, member};
use provatia_qti::Language;
use serde_json::Value;

use self::scope::Scope;
use crate::questions::AnswerKind;
use crate::questions::passage::Passage;
use crate::questions::points::{Points, PointsError};
use crate::questions::texts::Text;
use crate::questions::{Answers, Asked, Common, MAX_QUESTIONS, Question};

/// The characters of a title at most.
const MAX_TITLE_CHARACTERS: usize = 200;

/// The passage that `members` state, unless one of them is at fault.
pub fn passage<E: From<RequestError>>(members: &mut Members<E>) -> Option<Passage> {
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

/// The question that `members` state, unless one of them is at fault.
pub fn question<E: From<RequestError>>(members: &mut Members<E>) -> Option<Question> {
    let kind = members.required("kind", member::enumerated::<AnswerKind>);
    let language = members.required("language", member::parsed::<Language>);
    let text = text(members, kind == Some(AnswerKind::Parts));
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
    let answers = if kind == AnswerKind::Parts {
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
fn text<E: From<RequestError>>(members: &mut Members<E>, is_optional: bool) -> Option<Text> {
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
fn points_of<E: From<RequestError>>(
    members: &mut Members<E>,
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
    member::line(value, MAX_TITLE_CHARACTERS)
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
