//! What of the questions of each reference simulation staff write themselves
//! in the editor, and what only the import of its package brings, as the
//! assessment platform's own reader and writer say.

use std::collections::BTreeMap;
use std::ptr;

use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::{AnswerKind, Obstacle, Question};
use provatia_qti::AssessmentItem;

use crate::Result;
use crate::format_sheet::FormatSheet;
use crate::matrix::{row, table};
use crate::package;
use crate::sheets::Programme;

/// Who writes the questions of one reference simulation.
#[derive(Debug, Default)]
pub(crate) struct Authoring {
    /// The name of its testing programme.
    programme: String,
    counts: BTreeMap<Asked, Count>,
    /// What stands in the way of what the editor does not write, with how
    /// many documents each concerns.
    obstacles: BTreeMap<String, usize>,
}

impl Authoring {
    /// Who writes the questions of the reference simulation of `programme`.
    pub(crate) fn of_simulation(programme: &Programme) -> Result<Self> {
        let files = package::files(&programme.name, &programme.sheet)?;
        let mut authoring = Self {
            programme: programme.title().to_owned(),
            ..Self::default()
        };
        for (first, count) in first_of_each_kind(&programme.sheet)? {
            authoring.add_questions(str::from_utf8(&files[&first])?, count);
        }
        for (path, file) in &files {
            if path.starts_with("stimuli/") {
                let read = Passage::read(str::from_utf8(file)?);
                authoring.add(Asked::Passages, 1, read.is_ok());
                if let Err(obstacles) = &read {
                    authoring.add_obstacles(obstacles, 1);
                }
            }
        }
        Ok(authoring)
    }

    /// Adds `count` items like `document`. One with weights of item response
    /// theory is read without them, so that the question they weigh and the
    /// weights are told apart.
    fn add_questions(&mut self, document: &str, count: usize) {
        let mut read = Question::read(document);
        if let Err(obstacles) = &read
            && let Ok(mut item) = AssessmentItem::read(document)
        {
            let declared = &mut item.outcome_declarations;
            let every = declared.len();
            declared.retain(|declaration| {
                !obstacles.contains(&Obstacle::Weight(declaration.identifier.to_string()))
            });
            if declared.len() < every {
                self.add(Asked::ItemResponseParameters, count, false);
                read = Question::read(&item.to_xml());
            }
        }
        self.add(Asked::Questions, count, read.is_ok());
        match &read {
            Ok(question) => {
                self.add(Asked::Kind(kind(question)), count, true);
                if !question.common.sounds.is_empty() {
                    self.add(Asked::Recordings, count, true);
                }
            }
            Err(obstacles) => self.add_obstacles(obstacles, count),
        }
    }

    fn add(&mut self, asked: Asked, count: usize, is_written: bool) {
        let counted = self.counts.entry(asked).or_default();
        counted.asked += count;
        counted.written += if is_written { count } else { 0 };
    }

    /// Adds what stands in the way of `count` documents, by the first of
    /// `obstacles`.
    fn add_obstacles(&mut self, obstacles: &[Obstacle], count: usize) {
        if let Some(first) = obstacles.first() {
            *self.obstacles.entry(cause(first)).or_default() += count;
        }
    }

    /// The cell of `asked`: nothing where the programme does not ask for it,
    /// and otherwise who writes it, or how much of it staff write.
    fn cell(&self, asked: Asked) -> String {
        let Some(count) = self.counts.get(&asked) else {
            return String::new();
        };
        match (asked, count.written) {
            (Asked::Kind(_), written) => written.to_string(),
            (_, 0) => "import".to_owned(),
            (_, written) if written < count.asked => format!("{written} of {}", count.asked),
            _ => "written".to_owned(),
        }
    }
}

/// What a reference simulation asks of whoever writes its questions, in the
/// order of the matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Questions,
    Kind(usize),
    Passages,
    Recordings,
    ItemResponseParameters,
}

impl Asked {
    /// Its name in the matrix.
    fn name(self) -> String {
        match self {
            Self::Questions => "Questions".to_owned(),
            Self::Kind(kind) => format!("Questions of the kind `{}`", AnswerKind::ALL[kind]),
            Self::Passages => "Passages that questions share".to_owned(),
            Self::Recordings => "Questions with a sound of their own".to_owned(),
            Self::ItemResponseParameters => {
                "Questions with parameters of item response theory".to_owned()
            }
        }
    }
}

/// How often a reference simulation asks for something, and how often staff
/// write it themselves.
#[derive(Debug, Clone, Copy, Default)]
struct Count {
    asked: usize,
    written: usize,
}

/// The path of the first item of each kind of question of each section of
/// `sheet`, and how many items the section has of the kind: the others differ
/// from it in their numbers and in which answer is right alone.
fn first_of_each_kind(sheet: &FormatSheet) -> Result<Vec<(String, usize)>> {
    let mut firsts = Vec::new();
    for section in sheet.sections() {
        let items = section.items()?;
        for kind in section
            .question_kinds
            .iter()
            .filter(|kind| kind.is_question())
        {
            let of = items
                .iter()
                .filter(|item| ptr::eq(item.kind, &raw const **kind));
            let mut of = of.flat_map(|item| package::versions(section, item));
            if let Some(first) = of.next() {
                firsts.push((package::item_path(&first), 1 + of.count()));
            }
        }
    }
    Ok(firsts)
}

/// What `obstacle` is to an author, where the elements of QTI tell them less.
fn cause(obstacle: &Obstacle) -> String {
    let cause = match obstacle {
        Obstacle::Missing(what) if what.ends_with("qti-correct-response") => {
            "the question does not count, and has no right answer"
        }
        Obstacle::Element(what) if what.starts_with("qti-outcome-declaration ") => {
            "a marker gives points for each criterion"
        }
        Obstacle::Element(what) if what == "qti-order-interaction" => {
            "the candidate puts paragraphs in order"
        }
        Obstacle::Element(what) if what == "qti-correct-response" => {
            "each word that the candidate types gives points, without a marker"
        }
        _ => return obstacle.to_string(),
    };
    cause.to_owned()
}

/// The place of the kind of `question` among the kinds.
fn kind(question: &Question) -> usize {
    let written = serde_json::to_value(question).expect("a question is written as JSON");
    AnswerKind::ALL
        .iter()
        .position(|kind| written["kind"] == kind.name())
        .expect("each question has one of the kinds")
}

/// The section of the coverage matrix on `authoring`.
pub(crate) fn section(authoring: &[Authoring]) -> Vec<String> {
    let mut asked: Vec<Asked> = authoring
        .iter()
        .flat_map(|authoring| authoring.counts.keys().copied())
        .collect();
    asked.sort_unstable();
    asked.dedup();
    let programmes: Vec<&str> = authoring
        .iter()
        .map(|authoring| authoring.programme.as_str())
        .collect();
    let mut lines = vec![
        String::new(),
        "## Written or imported".to_owned(),
        String::new(),
        "Who writes the questions of each reference simulation: `written`, staff write all of them in the editor of questions; a number, they write that many; `import`, only a package brings them. A test comes with its [template](README.md#test-templates).".to_owned(),
        String::new(),
        format!("| Asked for | {} |", programmes.join(" | ")),
        format!("|---|{}", "---|".repeat(programmes.len())),
    ];
    lines.extend(asked.into_iter().map(|asked| {
        let cells = authoring.iter().map(|authoring| authoring.cell(asked));
        row(&[asked.name()].into_iter().chain(cells).collect::<Vec<_>>())
    }));
    let obstacles = authoring.iter().flat_map(|authoring| {
        authoring.obstacles.iter().map(|(obstacle, questions)| {
            row(&[
                authoring.programme.clone(),
                questions.to_string(),
                obstacle.clone(),
            ])
        })
    });
    lines.extend(table(
        "Questions the editor does not write",
        "| Testing programme | Questions | Why |",
        obstacles.collect(),
        "The editor writes every question.",
    ));
    lines
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use provatia_qti::{Identifier, VariableValue, binding};
    use serde_json::{Value, json};

    use super::*;
    use crate::test_material::{Sheets, cited, estimated, programme, scores_of};

    /// The section on `sheets`.
    fn written(sheets: &Sheets) -> String {
        let authoring = Authoring::of_simulation(&sheets.read()).expect("the package is read");
        section(&[authoring]).join("\n")
    }

    #[test]
    fn questions_of_one_right_answer_are_written_and_the_parameters_measured_for_them_imported() {
        // programmes/coverage#Questions written in the editor
        let mut programme = programme();
        assert!(
            written(&programme).ends_with(
                "| Asked for | TOEFL ITP |\n|---|---|\n| Questions | written |\n| Questions of the kind `one_answer` | 100 |\n\n## Questions the editor does not write\n\nThe editor writes every question."
            )
        );
        programme.format["cohortScore"] = json!({
            "method": estimated(json!({ "method": "irt_2pl" })),
            "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
        });
        assert!(written(&programme).contains(
            "| Questions | written |\n| Questions of the kind `one_answer` | 100 |\n| Questions with parameters of item response theory | import |\n"
        ));
    }

    #[test]
    fn a_question_the_editor_does_not_write_is_counted_with_what_stands_in_the_way() {
        // programmes/coverage#Question the editor does not write
        let mut programme = programme();
        programme.format["parts"][1]["sections"][0]["questionKinds"] = cited(
            json!([{ "interaction": "choice", "choices": 4, "count": 49 }, { "interaction": "order", "choices": 5, "answers": 4, "count": 1 }]),
        );
        let written = written(&programme);
        assert!(written.contains("| Questions | 99 of 100 |"), "{written}");
        assert!(written.contains("| Questions of the kind `one_answer` | 99 |"));
        assert!(written.contains("| TOEFL ITP | 1 | the candidate puts paragraphs in order |"));
    }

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
            let Programme { name, sheet, .. } = &programme;
            let files = package::files(name, sheet).expect("the simulation");
            for (path, _) in first_of_each_kind(sheet).expect("the items") {
                let document = str::from_utf8(&files[&path]).expect("text");
                let Ok(question) = Question::read(document) else {
                    continue;
                };
                let again = question.document(&Identifier::from_static("again"));
                let score = score_when_right(document);
                assert_eq!(score_when_right(&again), score, "{name}: {path}");
                compared += usize::from(score.is_some());
            }
        }
        assert_ne!(compared, 0);
    }
}
