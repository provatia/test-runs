//! The members of a JSON object by which an author states a question or a
//! passage, each fault recorded at the member that holds it.

mod answers;
mod help;
mod look;
mod media;
mod parts;
mod pictures;
mod places;
mod scope;

use std::mem;

use provatia_api::text::check_one_line;
use provatia_api::{Members, RequestError, member};
use provatia_qti::{Identifier, Language};
use serde_json::Value;

use self::scope::Scope;
use crate::questions::AnswerKind;
use crate::questions::passage::Passage;
use crate::questions::points::{Points, PointsError};
use crate::questions::texts::Text;
use crate::questions::{Answers, Asked, Common, MAX_QUESTIONS, Obstacle, Question};

/// The characters of a title at most.
const MAX_TITLE_CHARACTERS: usize = 200;

/// The passage that `members` state, unless one of them is at fault.
pub fn passage<E: From<RequestError>>(members: &mut Members<E>) -> Option<Passage> {
    let title = members.required("title", title);
    let language = members.required("language", member::parsed::<Language>);
    let mut scope = Scope::default();
    let text = text(members, false, &mut scope);
    let files = mem::take(&mut scope.sounds);
    let files = text.as_ref().map(|_| &*files);
    let sounds = media::sounds_of_passage(members, files, &mut scope);
    let videos = media::videos(members, text.as_ref().map(|_| &*scope.videos));
    let help = help::read(members, &mut scope);
    let passage = Passage {
        title: title?,
        language: Some(language?),
        text: text?,
        sounds,
        videos,
        help,
    };
    help::match_with(members, &passage.help, &passage.named_help());
    keep(members, |name| Passage::read(&passage.document(name)));
    Some(passage)
}

/// The question that `members` state, unless one of them is at fault.
pub fn question<E: From<RequestError>>(members: &mut Members<E>) -> Option<Question> {
    let kind = members.required("kind", member::enumerated::<AnswerKind>);
    let language = members.required("language", member::parsed::<Language>);
    let mut scope = Scope::default();
    let text = text(members, kind == Some(AnswerKind::Parts), &mut scope);
    let title = members.optional("title", title);
    let instructions = members.optional("instructions", |value| silent_text(value, &mut scope));
    let questions = members.optional("questions", questions);
    let title = title.or_else(|| {
        let title = text.as_ref()?.title();
        if title.is_none() && !states(members, "title") {
            members.fault("title", "is required, since the text holds no word");
        }
        title
    });
    let Some(kind) = kind else {
        members.disregard_unread();
        return None;
    };
    let points = members.optional("points", points);
    let answers = if kind == AnswerKind::Parts {
        parts::read(members, points.is_some(), &mut scope).map(Answers::Parts)
    } else {
        answers::read(members, kind, text.as_ref(), &mut scope)
    };
    // After the answers, since the document has it after their texts.
    let explanation = members.optional("explanation", |value| scope.text(soundless_text(value)?));
    let look = look::read(members, answers.as_ref());
    let is_explanation_read = explanation.is_some() || !states(members, "explanation");
    let texts = text.as_ref().zip(answers.as_ref());
    let texts = texts.filter(|_| is_explanation_read);
    let files = mem::take(&mut scope.sounds);
    let sounds = media::sounds_of_question(members, texts.map(|_| &*files), &mut scope);
    let videos = media::videos(members, texts.map(|_| &*scope.videos));
    let help = help::read(members, &mut scope);
    let answers = answers?;
    let question = Question {
        common: Common {
            title: title?,
            language: Some(language?),
            passage: None,
            sounds,
            videos,
            help,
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
    keep(members, |name| Question::read(&question.document(name)));
    Some(question)
}

/// Refuses members that are right each by itself where `read` cannot read them
/// again from their document, which it is given a name for.
fn keep<E: From<RequestError>, T>(
    members: &mut Members<E>,
    read: impl FnOnce(&Identifier) -> Result<T, Vec<Obstacle>>,
) {
    if members.has_faults() {
        return;
    }
    let read = read(&Identifier::from_static("written"));
    for obstacle in read.err().into_iter().flatten() {
        members.fault("text", &format!("cannot be kept as it is: {obstacle}"));
    }
}

/// The text that asks, or that of a passage, which a question may lack where
/// `is_optional`. What it names is added to `scope`.
fn text<E: From<RequestError>>(
    members: &mut Members<E>,
    is_optional: bool,
    scope: &mut Scope,
) -> Option<Text> {
    if is_optional && !states(members, "text") {
        return Some(Text::default());
    }
    members.required("text", |value| scope.text(member::parsed::<Text>(value)?))
}

/// Whether `members` hold the member `name`, valid or not.
fn states<E: From<RequestError>>(members: &mut Members<E>, name: &'static str) -> bool {
    members.optional(name, |_| Ok(())).is_some()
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
    if text.played("audio").next().is_some() {
        return Err("must hold no audio".to_owned());
    }
    Ok(text)
}

/// A text that holds neither a sound nor a video, for the same reason. What it
/// names is added to `scope`.
fn silent_text(value: &Value, scope: &mut Scope) -> Result<Text, String> {
    let text = soundless_text(value)?;
    if text.played("video").next().is_some() {
        return Err("must hold no video".to_owned());
    }
    scope.text(text)
}
