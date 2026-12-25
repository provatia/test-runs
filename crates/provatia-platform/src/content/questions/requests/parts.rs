//! The parts that a request states of a question.

use provatia_api::{Members, member};
use provatia_qti::Identifier;

use super::scope::Scope;
use super::{answers, look, points, points_of, text};
use crate::api::problem::ApiError;
use crate::content::questions::QuestionKind;
use crate::content::questions::documents::choices::PointsFor;
use crate::content::questions::documents::parts::{Part, Parts};
use crate::content::questions::documents::points::Points;
use crate::content::questions::documents::{Answers, Asked};

/// The parts of a question at most.
const MAX_PARTS: usize = 20;

/// The parts of a question, which `is_whole` where it states points that are
/// given only for all of them together.
pub(super) fn read(
    members: &mut Members<ApiError>,
    is_whole: bool,
    scope: &mut Scope,
) -> Option<Parts> {
    let parts = members.required_each("parts", 2..=MAX_PARTS, |part| {
        let id = part.required("id", |value| {
            scope.add(member::parsed::<Identifier>(value)?)
        });
        let kind = part.required("kind", |value| {
            match member::enumerated::<QuestionKind>(value)? {
                QuestionKind::Essay | QuestionKind::Spoken | QuestionKind::Parts => {
                    Err("must not be essay, spoken, or parts in a part of a question".to_owned())
                }
                kind => Ok(kind),
            }
        });
        let Some(kind) = kind else {
            part.disregard_unread();
            return None;
        };
        let text = text(part, false);
        let points = part.optional("points", points);
        let answers = answers::read(part, kind, text.as_ref(), scope);
        let look = look::read(part, answers.as_ref());
        let answers = answers?;
        let points = if is_whole {
            let stated = points.map(|_| "points").or_else(|| scored_apart(&answers));
            if let Some(stated) = stated {
                part.fault(
                    stated,
                    "must not be stated in a part of a question that has points of its own",
                );
            }
            None
        } else {
            points_of(part, points, &answers)
        };
        Some(Part {
            id: id?,
            asked: Asked {
                text: text?,
                points,
                look,
            },
            answers,
        })
    })?;
    Some(Parts { parts })
}

/// The member by which `answers` give points for less than all of them, or
/// take some away.
fn scored_apart(answers: &Answers) -> Option<&'static str> {
    let points_for = match answers {
        Answers::OneAnswer(answers) if answers.options_have_points() => return Some("options"),
        Answers::OneAnswer(answers) => {
            return (answers.wrong_costs != Points::ZERO).then_some("wrong_costs");
        }
        Answers::Typed(typed) => {
            return (typed.wrong_costs != Points::ZERO).then_some("wrong_costs");
        }
        Answers::SeveralAnswers(answers) => answers.points_for,
        Answers::Statements(statements) => statements.points_for,
        Answers::Gaps(gaps) => gaps.points_for,
        Answers::Words(words) => words.points_for,
        Answers::Places(places) => places.points_for,
        Answers::Labels(labels) => labels.points_for,
        Answers::Essay(_) | Answers::Spoken(_) | Answers::Parts(_) => {
            return None;
        }
    };
    (points_for != PointsFor::All).then_some("points_for")
}
