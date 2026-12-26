//! The points a question shows, beside the score that the library gives its
//! right answer by the document the question is read from.

use proptest::prelude::*;
use provatia_authoring::questions::choices::PointsFor;
use provatia_authoring::questions::gaps::Filled;
use provatia_authoring::questions::points::Points;
use provatia_authoring::questions::{Answers, Asked, Question};
use provatia_qti::{AssessmentItem, VariableValue};
use provatia_qti_runtime::ItemInputError;
use provatia_runtime_adapter::{assert_scores_are_read_as_run, score_by};

use crate::any::any_question;
use crate::support::identifier;

/// The points that `asked` and `answers` state for the right answer, if they
/// state any and no marker gives them.
fn points_shown(asked: &Asked, answers: &Answers) -> Option<f64> {
    let number = |points: Points| points.to_string().parse::<f64>().expect("a number");
    let points = asked.points.map(number);
    let of = |points_for: PointsFor, right: usize| match points_for {
        PointsFor::All => points,
        PointsFor::Each | PointsFor::EachRight => (0..right).map(|_| points).sum(),
    };
    match answers {
        Answers::Essay(_) | Answers::Spoken(_) => None,
        Answers::Typed(_) => points,
        Answers::OneAnswer(answers) => points.or_else(|| {
            let mut options = answers.options.iter();
            let right = options.find(|scored| scored.option.id == answers.right)?;
            right.points.map(number)
        }),
        Answers::SeveralAnswers(answers) => of(answers.points_for, answers.right.len()),
        Answers::Words(words) => of(words.points_for, words.right.len()),
        Answers::Places(places) => of(places.points_for, places.right.len()),
        Answers::Labels(labels) => of(labels.points_for, labels.places.len()),
        Answers::Statements(answers) => {
            let right = answers.statements.iter().map(|one| one.right.len());
            of(answers.points_for, right.sum())
        }
        Answers::Gaps(gaps) => {
            let right = match &gaps.filled {
                Filled::FromList { gaps } => gaps.len(),
                Filled::FromBank { gaps, .. } => gaps.len(),
                Filled::Typed { gaps, .. } => gaps.len(),
            };
            of(gaps.points_for, right)
        }
        Answers::Parts(parts) => points.or_else(|| {
            let parts = parts.parts.iter();
            parts
                .map(|part| points_shown(&part.asked, &part.answers))
                .sum()
        }),
    }
}

/// The score of the response that the item `document` declares correct.
fn score_when_right(document: &str) -> Result<f64, ItemInputError> {
    let item = AssessmentItem::read(document).expect("an item");
    let right = item.response_declarations.iter().filter_map(|declaration| {
        let correct = declaration.correct_response.as_ref()?;
        let value = VariableValue::from_declared(declaration.cardinality, &correct.values);
        Some((declaration.identifier.clone(), value))
    });
    score_by(document, right.collect())
}

/// What is wrong with the points that `question`, read from `document`,
/// shows for its right answer, if anything is and no marker gives them.
pub(crate) fn fault_of_points(question: &Question, document: &str) -> Option<String> {
    if matches!(question.answers, Answers::Essay(_) | Answers::Spoken(_)) {
        return None;
    }
    let Some(points) = points_shown(&question.asked, &question.answers) else {
        return Some("it shows no points".to_owned());
    };
    match score_when_right(document) {
        Ok(score) if (points - score).abs() < 1e-9 => None,
        Ok(score) => Some(format!("it shows {points} points and scores {score}")),
        Err(error) => Some(format!("its right answer is refused: {error}")),
    }
}

proptest! {
    /// platform/questions#Points of each option
    /// platform/questions#Points for each right option
    #[test]
    fn a_question_of_any_kind_shows_what_its_right_answer_scores(question in any_question()) {
        let document = question.document(&identifier("q1"));
        prop_assert_eq!(fault_of_points(&question, &document), None, "{}", document);
    }

    /// platform/test-templates#Attitude asked with one right option
    /// platform/test-templates#Wrong answer that costs nothing
    #[test]
    fn what_an_answer_to_a_question_of_any_kind_gives_is_read_as_it_is_scored(
        question in any_question()
    ) {
        if !matches!(question.answers, Answers::Essay(_) | Answers::Spoken(_)) {
            assert_scores_are_read_as_run(&question.document(&identifier("q1")));
        }
    }
}
