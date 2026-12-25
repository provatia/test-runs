//! What the editor of questions writes of a package, by its own reader.

use provatia_platform::content::questions::QuestionKind;
use provatia_platform::content::questions::documents::passage::Passage;
use provatia_platform::content::questions::documents::{Obstacle, Question};
use provatia_qti::{AssessmentItem, BaseType};

use super::Asked;
use crate::Result;

/// The outcome of an item that the scores of a test sum, but for an item
/// marked on several traits.
pub(super) const SCORE: &str = "SCORE";

/// What is written of one document.
#[derive(Debug)]
pub(super) struct Written {
    /// Whether it is an item that gives points, for the whole answer or for
    /// each of its traits.
    pub(super) is_scoring: bool,
    /// What the document asks for, with whether staff write it.
    pub(super) counts: Vec<(Asked, bool)>,
    /// What stands in the way where staff do not write it.
    pub(super) obstacles: Option<String>,
}

/// What is written of the stimulus `document`.
pub(super) fn passage(document: &str) -> Written {
    let read = Passage::read(document);
    Written {
        is_scoring: false,
        counts: vec![(Asked::Passages, read.is_ok())],
        obstacles: read.err().map(|obstacles| summary(&obstacles)),
    }
}

/// What is written of the item `document`. An item with weights of item
/// response theory is read without them, so that the question they weigh
/// and the weights are told apart.
pub(super) fn question(document: &str) -> Result<Written> {
    let mut item = AssessmentItem::read(document)?;
    if item.questions() == 0 {
        return Ok(Written {
            is_scoring: false,
            counts: Vec::new(),
            obstacles: None,
        });
    }
    let declared = &mut item.outcome_declarations;
    let is_scoring = declared.iter().any(|declaration| {
        matches!(
            declaration.base_type,
            Some(BaseType::Float | BaseType::Integer)
        )
    });
    let mut counts = Vec::new();
    let mut read = Question::read(document);
    if let Err(obstacles) = &read {
        let count = declared.len();
        declared.retain(|declaration| {
            let weight = Obstacle::Weight(declaration.identifier.to_string());
            !obstacles.contains(&weight)
        });
        if declared.len() < count {
            counts.push((Asked::ItemResponseWeights, false));
            read = Question::read(&item.to_xml());
        }
    }
    counts.push((Asked::Questions, read.is_ok()));
    if let Ok(question) = &read {
        counts.push((Asked::Kind(kind(question)), true));
        if !question.common.sounds.is_empty() {
            counts.push((Asked::Recordings, true));
        }
    }
    Ok(Written {
        is_scoring,
        counts,
        obstacles: read.err().map(|obstacles| summary(&obstacles)),
    })
}

/// The first of `obstacles`, and how many follow it.
fn summary(obstacles: &[Obstacle]) -> String {
    let first = obstacles.first().map(ToString::to_string);
    let first = first.unwrap_or_default();
    match obstacles.len() {
        0 | 1 => first,
        count => format!("{first}; and {} more", count - 1),
    }
}

/// The place of the kind of `question` among the kinds.
fn kind(question: &Question) -> usize {
    let written = serde_json::to_value(question).expect("a question is written as JSON");
    QuestionKind::ALL
        .iter()
        .position(|kind| written["kind"] == kind.name())
        .expect("each question has one of the kinds")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use provatia_qti::{Identifier, VariableValue, binding};
    use serde_json::Value;

    use super::*;
    use crate::format_sheet::FormatSheet;
    use crate::package::files;
    use crate::sheets::Programme;
    use crate::test_material::scores_of;

    /// The score of the item `document` for the responses it declares
    /// correct, or none where it declares none.
    fn score_when_right(document: &str) -> Option<f64> {
        let item = AssessmentItem::read(document).expect("an item");
        let right = item.response_declarations.iter().filter_map(|declaration| {
            let correct = &declaration.correct_response.as_ref()?.values;
            let value = VariableValue::from_declared(declaration.cardinality, correct);
            let value = binding::to_json(&value, declaration.cardinality);
            Some((declaration.identifier.to_string(), value))
        });
        let right: serde_json::Map<String, Value> = right.collect();
        (!right.is_empty()).then(|| scores_of(document, &[right.into()])[0])
    }

    #[test]
    fn a_question_the_editor_writes_again_gives_its_right_answer_the_score_of_the_simulation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
        let mut compared = 0;
        for programme in Programme::discover(&root).expect("the testing programmes") {
            let sheet = FormatSheet::new(&programme.format).expect("the format sheet");
            for (path, file) in files(&programme.name, &sheet).expect("the simulation") {
                if !path.starts_with("items/") {
                    continue;
                }
                let document = String::from_utf8(file).expect("text");
                let Ok(question) = Question::read(&document) else {
                    continue;
                };
                let again = question.document(&Identifier::from_static("again"));
                let score = score_when_right(&document);
                assert_eq!(
                    score_when_right(&again),
                    score,
                    "{}: {path}",
                    programme.name
                );
                compared += usize::from(score.is_some());
            }
        }
        assert_ne!(compared, 0);
    }
}
