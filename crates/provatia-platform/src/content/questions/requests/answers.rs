//! The answers that a request states, by the kind of the question: those
//! chosen, typed, written, and spoken.

use std::collections::{HashMap, HashSet};

use provatia_api::{Members, member};
use provatia_qti::Identifier;
use serde_json::Value;

use super::scope::Scope;
use super::{pictures, places, points, silent_text};
use crate::api::problem::ApiError;
use crate::content::questions::QuestionKind;
use crate::content::questions::documents::Answers;
use crate::content::questions::documents::choices::{
    AnswerOption, HowMany, PointsFor, ScoredOption,
};
use crate::content::questions::documents::essay::Essay;
use crate::content::questions::documents::one_answer::OneAnswer;
use crate::content::questions::documents::points::Points;
use crate::content::questions::documents::several_answers::SeveralAnswers;
use crate::content::questions::documents::spoken::Spoken;
use crate::content::questions::documents::statements::{Column, Statement, Statements};
use crate::content::questions::documents::texts::{Line, Text};
use crate::content::questions::documents::typed::{Accepted, Number, Typed};
use crate::text::bounded;

/// The options of a question at most, and its statements, and the answers
/// that a typed one accepts.
pub(super) const MAX_ANSWERS: usize = 20;

/// The columns of a table of statements at most.
const MAX_COLUMNS: usize = 5;

/// The characters at most of what a candidate is told who chooses too few
/// or too many.
const MAX_MESSAGE_CHARACTERS: usize = 200;

/// The characters of an accepted text at most.
const MAX_ACCEPTED_CHARACTERS: usize = 200;

/// The seconds to prepare and to speak at most.
const MAX_SECONDS: i32 = 600;

provatia_api::named_values! {
    /// What a candidate types.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TypedAnswer("what is typed", "What a candidate types.") {
        /// A number.
        Number = "number",
        /// A text.
        Text = "text",
    }
}

/// The answers of a question of the kind `kind`, but `parts`, whose text is
/// `text`, unless that is at fault.
pub(super) fn read(
    members: &mut Members<ApiError>,
    kind: QuestionKind,
    text: Option<&Text>,
    scope: &mut Scope,
) -> Option<Answers> {
    Some(match kind {
        QuestionKind::OneAnswer => Answers::OneAnswer(one_answer(members)?),
        QuestionKind::SeveralAnswers => Answers::SeveralAnswers(several_answers(members)?),
        QuestionKind::Statements => Answers::Statements(statements(members)?),
        QuestionKind::Typed => Answers::Typed(typed(members)?),
        QuestionKind::Essay => Answers::Essay(essay(members)),
        QuestionKind::Spoken => Answers::Spoken(spoken(members)?),
        QuestionKind::Gaps => Answers::Gaps(places::gaps(members, text, scope)?),
        QuestionKind::Words => Answers::Words(places::words(members, text, scope)?),
        QuestionKind::Places => Answers::Places(pictures::places(members)?),
        QuestionKind::Labels => Answers::Labels(pictures::labels(members)?),
        QuestionKind::Parts => unreachable!("the parts of a question are read by themselves"),
    })
}

/// The options, and which is right.
fn one_answer(members: &mut Members<ApiError>) -> Option<OneAnswer> {
    let mut identifiers = HashSet::new();
    let options = members.required_each("options", 2..=MAX_ANSWERS, |entry| {
        let option = option(entry, &mut identifiers);
        let points = entry.optional("points", points);
        Some(ScoredOption {
            option: option?,
            points,
        })
    });
    let right = members.required("right", |value| {
        one_of(value, options.is_some(), &identifiers)
    });
    let wrong_costs = members.optional("wrong_costs", points);
    let options = options?;
    let scored = options
        .iter()
        .filter(|option| option.points.is_some())
        .count();
    if scored > 0 && scored < options.len() {
        members.fault("options", "must each state points, or none of them");
    }
    if scored > 0 && wrong_costs.is_some() {
        members.fault(
            "wrong_costs",
            "must not be stated beside points of the options",
        );
    }
    Some(OneAnswer {
        options,
        right: right?,
        wrong_costs: wrong_costs.unwrap_or(Points::ZERO),
    })
}

/// The options, and which are right.
fn several_answers(members: &mut Members<ApiError>) -> Option<SeveralAnswers> {
    let mut identifiers = HashSet::new();
    let options = members.required_each("options", 2..=MAX_ANSWERS, |entry| {
        option(entry, &mut identifiers)
    });
    let right = right_ones(members, MAX_ANSWERS, options.as_ref().map(|_| &identifiers));
    let most = options.as_ref().map(Vec::len);
    let (points_for, choose) = points_for_several(members, most, right.as_ref());
    Some(SeveralAnswers {
        options: options?,
        right: right?,
        points_for,
        choose,
    })
}

/// The statements, the columns, and which columns are right for each.
fn statements(members: &mut Members<ApiError>) -> Option<Statements> {
    let as_pairs = members.optional("as_pairs", member::boolean);
    let as_pairs = as_pairs.unwrap_or_default();
    let mut identifiers = HashSet::new();
    let most = if as_pairs { MAX_ANSWERS } else { MAX_COLUMNS };
    let columns = members.required_each("columns", 2..=most, |entry| {
        let column = option(entry, &mut identifiers);
        let takes = entry.optional("takes", number);
        Some(Column {
            column: column?,
            takes,
        })
    });
    let of_columns = identifiers.clone();
    let mut taken = Uses::of(columns.iter().flatten().filter_map(|column| {
        let takes = column.takes?;
        Some((&column.column.id, takes))
    }));
    let most = if as_pairs { MAX_ANSWERS } else { 1 };
    let statements = members.required_each("statements", 1..=MAX_ANSWERS, |entry| {
        let statement = option(entry, &mut identifiers);
        let mut named = HashSet::new();
        let right = entry.required_list("right", 1..=most, |value| {
            let right = one_of(value, columns.is_some(), &of_columns)?;
            taken.take(&right, "must be a column that takes one more statement")?;
            distinct(right, &mut named)
        });
        Some(Statement {
            statement: statement?,
            right: right?,
        })
    });
    let points_for = points_for(members);
    let pairs = statements.as_ref().map(|statements| {
        let pairs = statements.iter().flat_map(|statement| &statement.right);
        pairs.cloned().collect::<Vec<_>>()
    });
    let most = statements.as_ref().zip(columns.as_ref());
    let most = most.map(|(statements, columns)| {
        let has_several = statements.iter().any(|statement| statement.right.len() > 1);
        statements.len() * if has_several { columns.len() } else { 1 }
    });
    let choose = how_many(members, most, pairs.as_ref());
    Some(Statements {
        statements: statements?,
        columns: columns?,
        as_pairs,
        points_for,
        choose,
    })
}

/// What is typed, and what a wrong answer costs.
fn typed(members: &mut Members<ApiError>) -> Option<Typed> {
    let accepted = typed_answer(members);
    let wrong_costs = members.optional("wrong_costs", points);
    Some(Typed {
        accepted: accepted?,
        wrong_costs: wrong_costs.unwrap_or(Points::ZERO),
    })
}

/// Whether a number or a text is typed, and which are accepted.
pub(super) fn typed_answer(members: &mut Members<ApiError>) -> Option<Accepted> {
    let answer = members.required("answer", member::enumerated::<TypedAnswer>);
    match answer {
        Some(TypedAnswer::Number) => accepted(members, member::parsed::<Number>, |number| {
            number.to_string()
        })
        .map(Accepted::Number),
        Some(TypedAnswer::Text) => {
            // A response is saved without the white space around it, so an
            // answer kept with it would match none.
            let text = |value: &Value| {
                bounded(member::string(value)?.trim(), MAX_ACCEPTED_CHARACTERS)
                    .map_err(|error| error.to_string())
            };
            accepted(members, text, |text| text.to_lowercase()).map(Accepted::Text)
        }
        None => members.optional("accepted", |_| Ok(())).and(None),
    }
}

/// How many words are asked for, and the guide for markers.
fn essay(members: &mut Members<ApiError>) -> Essay {
    let least_words = members.optional("least_words", number);
    let greatest_words = members.optional("greatest_words", number);
    if least_words > greatest_words && greatest_words.is_some() {
        members.fault("least_words", "must not be above greatest_words");
    }
    Essay {
        least_words,
        greatest_words,
        guide: members.optional("guide", silent_text),
    }
}

/// How long a candidate prepares and speaks, and the guide for markers.
fn spoken(members: &mut Members<ApiError>) -> Option<Spoken> {
    let seconds = |least: i32| {
        move |value: &Value| {
            let seconds = member::integer_within(value, least..=MAX_SECONDS)?;
            Ok(u16::try_from(seconds).expect("at most 600 seconds"))
        }
    };
    let prepare_seconds = members.required("prepare_seconds", seconds(0));
    let speak_seconds = members.required("speak_seconds", seconds(1));
    let guide = members.optional("guide", silent_text);
    Some(Spoken {
        prepare_seconds: prepare_seconds?,
        speak_seconds: speak_seconds?,
        guide,
    })
}

/// The option, the statement, the column, or the word that `entry` states,
/// whose `id` is none of `identifiers`, those before it, and is added to
/// them.
pub(super) fn option(
    entry: &mut Members<ApiError>,
    identifiers: &mut HashSet<Identifier>,
) -> Option<AnswerOption> {
    let id = entry.required("id", |value| new_id(value, identifiers));
    let text = entry.required("text", member::parsed::<Line>);
    Some(AnswerOption {
        id: id?,
        text: text?,
    })
}

/// The identifier that `value` is, none of `identifiers`, to which it is
/// added.
pub(super) fn new_id(
    value: &Value,
    identifiers: &mut HashSet<Identifier>,
) -> Result<Identifier, String> {
    let identifier = member::parsed::<Identifier>(value)?;
    if identifiers.insert(identifier.clone()) {
        Ok(identifier)
    } else {
        Err("must not be an id used before".to_owned())
    }
}

/// The one of `identifiers` that `value` names. Unless they are `known`, one
/// of them is at fault, which is named itself and may be the one meant.
pub(super) fn one_of(
    value: &Value,
    known: bool,
    identifiers: &HashSet<Identifier>,
) -> Result<Identifier, String> {
    let identifier = member::parsed::<Identifier>(value)?;
    if known && !identifiers.contains(&identifier) {
        return Err("must be the id of one that the question states".to_owned());
    }
    Ok(identifier)
}

/// `identifier`, unless it is one of `named`, to which it is added.
fn distinct(identifier: Identifier, named: &mut HashSet<Identifier>) -> Result<Identifier, String> {
    if named.insert(identifier.clone()) {
        Ok(identifier)
    } else {
        Err("must not be named twice".to_owned())
    }
}

/// The right ones, `most` at most, of `identifiers`, unless one of those is
/// at fault.
pub(super) fn right_ones(
    members: &mut Members<ApiError>,
    most: usize,
    identifiers: Option<&HashSet<Identifier>>,
) -> Option<Vec<Identifier>> {
    let none = HashSet::new();
    let known = identifiers.unwrap_or(&none);
    let mut named = HashSet::new();
    members.required_list("right", 1..=most, |value| {
        distinct(one_of(value, identifiers.is_some(), known)?, &mut named)
    })
}

/// How often each of some columns or words may still be used, where that is
/// bounded.
pub(super) struct Uses(HashMap<Identifier, u32>);

impl Uses {
    /// The uses of each of `bounded`, none of them used.
    pub(super) fn of<'a>(bounded: impl Iterator<Item = (&'a Identifier, u32)>) -> Self {
        Self(bounded.map(|(id, uses)| (id.clone(), uses)).collect())
    }

    /// Uses `id` once, or gives `refusal` where it is used up.
    pub(super) fn take(&mut self, id: &Identifier, refusal: &str) -> Result<(), String> {
        match self.0.get_mut(id) {
            Some(0) => Err(refusal.to_owned()),
            Some(uses) => {
                *uses -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// What the points are given for, in a question of which a wrong answer
/// takes nothing away by itself.
pub(super) fn points_for(members: &mut Members<ApiError>) -> PointsFor {
    let points_for = members.optional("points_for", |value| match member::enumerated(value)? {
        PointsFor::EachRight => Err("must be all or each for this kind of question".to_owned()),
        points_for => Ok(points_for),
    });
    points_for.unwrap_or(PointsFor::All)
}

/// What the points are given for, and how many of `most` are chosen, in a
/// question of which `right` are right, each unless it is at fault.
pub(super) fn points_for_several(
    members: &mut Members<ApiError>,
    most: Option<usize>,
    right: Option<&Vec<Identifier>>,
) -> (PointsFor, HowMany) {
    let points_for = members.optional("points_for", member::enumerated::<PointsFor>);
    let choose = how_many(members, most, right);
    if points_for == Some(PointsFor::EachRight)
        && right.is_some_and(|right| !choose.is_within(right.len()))
    {
        members.fault_within(
            "choose",
            "greatest",
            "must be the number of right ones where a wrong one takes nothing away",
        );
    }
    (points_for.unwrap_or(PointsFor::All), choose)
}

/// A number of 1 or more.
pub(super) fn number(value: &Value) -> Result<u32, String> {
    member::positive_integer(value).map(i32::unsigned_abs)
}

/// How many of `most` are chosen, among them those of `right`, each unless
/// it is at fault.
fn how_many(
    members: &mut Members<ApiError>,
    most: Option<usize>,
    right: Option<&Vec<Identifier>>,
) -> HowMany {
    let within = |value: &Value| {
        let number = number(value)?;
        match most {
            Some(most) if number as usize > most => Err(format!("must be at most {most}")),
            _ => Ok(number),
        }
    };
    let choose = members.optional_object("choose", |choose| {
        let least = choose.optional("least", within);
        let greatest = choose.optional("greatest", within);
        let text = choose.optional("text", |value| {
            bounded(&member::string(value)?, MAX_MESSAGE_CHARACTERS)
                .map_err(|error| error.to_string())
        });
        if let Some(right) = right {
            if least.is_some_and(|least| least as usize > right.len()) {
                choose.fault("least", "must not be above the number of right ones");
            }
            if greatest.is_some_and(|greatest| (greatest as usize) < right.len()) {
                choose.fault("greatest", "must not be below the number of right ones");
            }
        }
        if text.is_some() && least.is_none() && greatest.is_none() {
            choose.fault("text", "must stand beside least or greatest");
        }
        Some(HowMany {
            least,
            greatest,
            text,
        })
    });
    choose.unwrap_or_default()
}

/// The answers accepted, each read by `read`, of which no two are the same
/// by what `compared` makes of them.
fn accepted<T>(
    members: &mut Members<ApiError>,
    read: impl Fn(&Value) -> Result<T, String>,
    compared: impl Fn(&T) -> String,
) -> Option<Vec<T>> {
    let mut before = HashSet::new();
    members.required_list("accepted", 1..=MAX_ANSWERS, |value| {
        let accepted = read(value)?;
        if !before.insert(compared(&accepted)) {
            return Err("must not be the same as one before it".to_owned());
        }
        Ok(accepted)
    })
}
