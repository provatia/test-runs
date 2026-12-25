//! What of each reference simulation staff write themselves in the editor of
//! questions, what a test template brings, and what only the import of its
//! package does. The assessment platform's own reader and writer say so: each
//! question is read and written again by them, each template is filled with
//! the questions, and both are compared with the package.

mod questions;
mod scores;
mod test;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use provatia_platform::content::questions::QuestionKind;
use provatia_qti::xml;

use crate::Result;
use crate::filled::filled;
use crate::matrix::{row, table};
use crate::package::TEST;
use crate::sheets::Programme;
use crate::templates::Templates;
use questions::Written;

/// What a reference simulation asks of whoever writes it, in the order of
/// the matrix: of its questions first, and from `Structure` on of its test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Questions,
    Kind(usize),
    Passages,
    Recordings,
    ItemResponseWeights,
    Structure,
    Uncounted,
    Navigation,
    TimeLimits,
    LeastTimes,
    LateAnswers,
    Rules,
    Drawn,
    Versions,
    Scores,
    Labels,
    PassMark,
    QuestionWeights,
    Tables,
    Computed,
    CohortScores,
    EarlierStages,
    ChosenParts,
    Routing,
}

impl Asked {
    /// Its name in the matrix.
    fn name(self) -> String {
        match self {
            Self::Kind(kind) => {
                return format!("Questions of the kind `{}`", QuestionKind::ALL[kind]);
            }
            Self::Questions => "Questions",
            Self::Passages => "Passages that questions share",
            Self::Recordings => "Questions with a sound of their own",
            Self::ItemResponseWeights => "Questions with weights of item response theory",
            Self::Structure => "Test parts and sections, with their questions in order",
            Self::Uncounted => "Sections that count for nothing, such as practice and surveys",
            Self::Navigation => "Moving freely within a test part, or only onwards",
            Self::TimeLimits => "Time limits",
            Self::LeastTimes => "Least times",
            Self::LateAnswers => "Answers taken after a time limit",
            Self::Rules => "Answers and explanations shown after the test",
            Self::Drawn => "Questions drawn or shuffled for each attempt",
            Self::Versions => "Versions of one question, of which each attempt draws one",
            Self::Scores => "Scores that sum the points of questions",
            Self::Labels => "Names by which candidates read scores",
            Self::PassMark => "Pass marks",
            Self::QuestionWeights => "Weights of questions in a score",
            Self::Tables => "Scores and levels from a table",
            Self::Computed => "Totals computed from other scores",
            Self::CohortScores => "Scores computed over all candidates",
            Self::EarlierStages => "Scores that count an earlier stage",
            Self::ChosenParts => "Test parts that a candidate chooses",
            Self::Routing => "Test parts that follow from the points before",
        }
        .to_owned()
    }
}

/// How often a reference simulation asks for something, and how often that
/// needs no import: staff write a question themselves, and a template brings
/// what is asked of the test.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Count {
    asked: usize,
    without_import: usize,
}

impl Count {
    fn add(&mut self, is_without_import: bool) {
        self.asked += 1;
        self.without_import += usize::from(is_without_import);
    }
}

/// Who brings what one reference simulation asks for.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Authoring {
    /// The name of its testing programme.
    programme: String,
    counts: BTreeMap<Asked, Count>,
    /// What stands in the way of what the editor does not write, with how
    /// many documents each concerns.
    obstacles: BTreeMap<String, usize>,
}

impl Authoring {
    /// Who brings what the package of `programme` in `directory` asks for,
    /// which candidates `templates` serve.
    pub(crate) fn of_package(
        programme: &Programme,
        templates: &Templates,
        directory: &Path,
    ) -> Result<Self> {
        let mut documents = BTreeMap::new();
        for folder in ["items", "stimuli"] {
            let path = directory.join(folder);
            if !path.exists() {
                continue;
            }
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                documents.insert(format!("{folder}/{name}"), crate::read(&entry.path())?);
            }
        }
        let test = crate::read(&directory.join(TEST))?;
        Self::of(programme, templates, &test, &documents)
    }

    /// Who brings what the test document `test` of `programme` and the items
    /// and stimuli `documents`, by their paths, ask for.
    fn of(
        programme: &Programme,
        templates: &Templates,
        test: &str,
        documents: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let mut authoring = Self {
            programme: programme.title().to_owned(),
            ..Self::default()
        };
        let mut scoring = BTreeSet::new();
        for (path, document) in documents {
            let written = if path.starts_with("stimuli/") {
                questions::passage(document)
            } else {
                questions::question(document).map_err(|error| format!("{path}: {error}"))?
            };
            if written.is_scoring {
                scoring.insert(path.clone());
            }
            authoring.add(written);
        }
        let mut brought = BTreeSet::new();
        for filled in filled(programme, templates, test)? {
            brought.extend(test::facts(&xml::parse(&filled)?, &scoring)?);
        }
        for fact in test::facts(&xml::parse(test)?, &scoring)? {
            let count = authoring.counts.entry(fact.0).or_default();
            count.add(brought.contains(&fact));
        }
        Ok(authoring)
    }

    /// Adds what is `written` of one document.
    fn add(&mut self, written: Written) {
        for (asked, is_written) in written.counts {
            self.counts.entry(asked).or_default().add(is_written);
        }
        if let Some(obstacle) = written.obstacles {
            *self.obstacles.entry(obstacle).or_default() += 1;
        }
    }

    /// The cell of `asked`: nothing where the programme does not ask for it,
    /// and otherwise who brings it, or how much of it needs no import.
    fn cell(&self, asked: Asked) -> String {
        let Some(count) = self.counts.get(&asked) else {
            return String::new();
        };
        match (asked, count.without_import) {
            (Asked::Kind(_), written) => written.to_string(),
            (_, 0) => "import".to_owned(),
            (_, some) if some < count.asked => format!("{some} of {}", count.asked),
            _ if asked < Asked::Structure => "written".to_owned(),
            _ => "template".to_owned(),
        }
    }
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
        "Who brings what each reference simulation asks for: `written`, staff write all of it in the editor of questions; `template`, a [test template](README.md#test-templates) brings all of it; a number, one of these brings that many of those asked for; `import`, only a package brings it. What the templates leave out stands with its reason [below](#left-out-of-the-templates).".to_owned(),
        String::new(),
        format!("| Asked for | {} |", programmes.join(" | ")),
        format!("|---|{}", "---|".repeat(programmes.len())),
    ];
    lines.extend(asked.into_iter().map(|asked| {
        let cells = authoring.iter().map(|authoring| authoring.cell(asked));
        row(&[asked.name()].into_iter().chain(cells).collect::<Vec<_>>())
    }));
    let obstacles: Vec<String> = authoring
        .iter()
        .flat_map(|authoring| {
            authoring.obstacles.iter().map(|(obstacle, questions)| {
                row(&[
                    authoring.programme.clone(),
                    questions.to_string(),
                    obstacle.clone(),
                ])
            })
        })
        .collect();
    lines.extend(table(
        "Questions the editor does not write",
        "| Testing programme | Questions | Why |",
        obstacles,
        "The editor writes every question.",
    ));
    lines
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::format_sheet::FormatSheet;
    use crate::package::files;
    use crate::templates;
    use crate::test_material::{add_instructions, citation, programme, template_list};

    /// The package written from `format`, each file changed by `change`, with
    /// the template written from it.
    fn authoring(format: &Value, change: impl Fn(&str, String) -> String) -> Result<Authoring> {
        let mut documents = BTreeMap::new();
        for (path, file) in files("toefl-itp", &FormatSheet::new(format)?)? {
            if path.starts_with("items/") || path == TEST {
                let changed = change(&path, String::from_utf8(file)?);
                documents.insert(path, changed);
            }
        }
        let test = documents.remove(TEST).expect("the package holds its test");
        let programmes = [Programme {
            format: format.clone(),
            ..programme()
        }];
        let templates = templates::written(&template_list(&[Value::Null]), &programmes)?;
        Authoring::of(&programmes[0], &templates, &test, &documents)
    }

    fn unchanged(_: &str, document: String) -> String {
        document
    }

    /// The cells of `authoring` that are not `written` for a question or
    /// `template` for the test, by their names.
    fn others(authoring: &Authoring) -> Vec<(String, String)> {
        let asked = authoring.counts.keys().filter(|asked| {
            let all = if **asked < Asked::Structure {
                "written"
            } else {
                "template"
            };
            authoring.cell(**asked) != all
        });
        let cells = asked.map(|asked| (asked.name(), authoring.cell(*asked)));
        cells.collect()
    }

    fn cell(name: &str, cell: &str) -> (String, String) {
        (name.to_owned(), cell.to_owned())
    }

    #[test]
    fn a_programme_of_what_the_editor_and_a_template_hold_needs_no_import() {
        // programmes/coverage#Programme written without an import
        let mut format = programme().format;
        format["total"]["threshold"] =
            json!({ "minimum": 60, "cites": citation("HB"), "demands": [] });
        let authoring = authoring(&format, unchanged).expect("the package is compared");
        assert_eq!(
            others(&authoring),
            [cell("Questions of the kind `one_answer`", "100")]
        );
        assert_eq!(authoring.cell(Asked::Questions), "written");
        assert_eq!(authoring.cell(Asked::TimeLimits), "template");
        assert_eq!(authoring.cell(Asked::PassMark), "template");
        assert_eq!(authoring.obstacles, BTreeMap::new());
    }

    #[test]
    fn tables_and_a_total_computed_from_what_they_give_come_with_the_template() {
        // programmes/coverage#Scaled scores of a programme
        let mut format = programme().format;
        for part in 0..2 {
            let section = &mut format["parts"][part]["sections"][0];
            section["scale"] = json!({ "minimum": 31, "maximum": 68 });
            section["conversion"] = json!({ "table": [[40, 68], [20, 45], [0, 31]] });
        }
        format["total"]["of"] = json!(["listening1", "reading1"]);
        format["total"]["multiply"] = json!(10);
        format["total"]["divide"] = json!(3);
        format["total"]["roundTo"] = json!(1);
        format["total"]["maximum"] = json!(453);
        let authoring = authoring(&format, unchanged).expect("the package is compared");
        assert_eq!(authoring.cell(Asked::Tables), "template");
        assert_eq!(authoring.cell(Asked::Computed), "template");
    }

    #[test]
    fn a_page_of_instructions_comes_with_the_template_and_is_counted_as_no_question() {
        // programmes/coverage#Programme written without an import
        let mut format = programme().format;
        add_instructions(&mut format);
        let authoring = authoring(&format, unchanged).expect("the package is compared");
        assert_eq!(
            others(&authoring),
            [cell("Questions of the kind `one_answer`", "100")]
        );
        assert_eq!(authoring.cell(Asked::Questions), "written");
        assert_eq!(authoring.cell(Asked::Uncounted), "template");
        assert_eq!(authoring.obstacles, BTreeMap::new());
    }

    #[test]
    fn a_survey_that_the_template_leaves_out_is_left_to_the_import_with_the_reason() {
        // programmes/coverage#Part that a template leaves out
        let mut programme = programme();
        let parts = programme.format["parts"].as_array_mut().expect("the parts");
        let mut survey = parts[0].clone();
        survey["identifier"] = json!("survey");
        let section = &mut survey["sections"][0];
        section["identifier"] = json!("SURVEY");
        section["scoring"] = json!({ "counted": false, "demands": [] });
        let section = section.as_object_mut().expect("the section");
        section.remove("maximum");
        parts.push(survey);
        let authoring = authoring(&programme.format, unchanged).expect("the package is compared");
        let left_out = "Sections that count for nothing, such as practice and surveys";
        let imported = others(&authoring);
        assert_eq!(imported.last(), Some(&cell(left_out, "import")));
        assert_eq!(authoring.cell(Asked::Structure), "template");
        let programmes = [programme];
        let templates = templates::written(&template_list(&[Value::Null]), &programmes);
        let templates = templates.expect("the template is written");
        let reasons = templates::section_of_matrix(&programmes, &templates).expect("the section");
        assert_eq!(
            reasons.last().expect("a row"),
            &format!("| {left_out} | TOEFL ITP | An author fills what gives points. |")
        );
    }

    #[test]
    fn what_the_template_states_otherwise_is_not_counted_as_its_own() {
        let authoring = authoring(&programme().format, |_, document| {
            document.replace(r#"max-time="3300""#, r#"max-time="3000""#)
        })
        .expect("the package is compared");
        assert_eq!(
            others(&authoring),
            [
                cell("Questions of the kind `one_answer`", "100"),
                cell("Time limits", "1 of 2"),
            ]
        );
    }

    #[test]
    fn a_score_of_traits_is_left_to_the_import() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questions"]["count"] = json!(2);
        section["questionKinds"] = json!([{ "interaction": "extendedText" }]);
        section["scoring"] = json!({ "traits": [
            { "outcome": "CONTENT", "maximum": 4 },
            { "outcome": "GRAMMAR", "maximum": 2 },
        ] });
        section["maximum"]["points"] = json!(12);
        for decisive in [false, true] {
            if decisive {
                format["parts"][0]["sections"][0]["scoring"]["traits"][0]["decisive"] = json!(true);
            }
            let authoring = authoring(&format, unchanged).expect("the package is compared");
            // The total and the score of the section of traits.
            assert_eq!(authoring.cell(Asked::Scores), "1 of 3");
            // The template names both, whoever gives their points.
            assert_eq!(authoring.cell(Asked::Labels), "template");
            assert_eq!(authoring.cell(Asked::Questions), "50 of 52");
            assert_eq!(authoring.cell(Asked::Uncounted), "");
        }
    }

    #[test]
    fn a_question_the_editor_does_not_write_is_counted_with_what_stands_in_the_way() {
        // programmes/coverage#Question the editor does not write
        let declared = r#"<qti-outcome-declaration identifier="SCORE""#;
        let weight = r#"<qti-outcome-declaration identifier="IRT_A" cardinality="single" base-type="float"><qti-default-value><qti-value>1</qti-value></qti-default-value></qti-outcome-declaration>"#;
        let authoring = authoring(&programme().format, |path, document| match path {
            "items/listening1-01.xml" => {
                document.replace("<qti-item-body>", r#"<qti-item-body class="wide">"#)
            }
            "items/listening1-02.xml" => document.replace(declared, &format!("{weight}{declared}")),
            _ => document,
        })
        .expect("the package is compared");
        assert_eq!(
            others(&authoring),
            [
                cell("Questions", "99 of 100"),
                cell("Questions of the kind `one_answer`", "99"),
                cell("Questions with weights of item response theory", "import"),
            ]
        );
        assert_eq!(
            authoring.obstacles.values().copied().collect::<Vec<_>>(),
            [1]
        );
        let written = section(&[authoring]).join("\n");
        assert!(written.contains("| Questions | 99 of 100 |"), "{written}");
        assert!(written.contains("| TOEFL ITP | 1 | class of"), "{written}");
    }

    #[test]
    fn a_construct_without_a_row_fails_the_check() {
        // programmes/coverage#Demand that nothing is known to write
        let rule = r#"<qti-branch-rule target="EXIT_TEST"><qti-base-value base-type="boolean">true</qti-base-value></qti-branch-rule>"#;
        let condition = r#"<qti-outcome-condition><qti-outcome-if><qti-base-value base-type="boolean">true</qti-base-value><qti-set-outcome-value identifier="SCORE"><qti-variable identifier="SCORE"/></qti-set-outcome-value></qti-outcome-if></qti-outcome-condition>"#;
        for (construct, stated, before) in [
            ("qti-branch-rule", rule, "<qti-item-session-control"),
            // It adds no points of an answer.
            (
                "qti-outcome-condition",
                condition,
                "</qti-outcome-processing>",
            ),
        ] {
            let error = authoring(&programme().format, |path, document| {
                if path == TEST {
                    document.replacen(before, &format!("{stated}{before}"), 1)
                } else {
                    document
                }
            })
            .expect_err("the construct has no row");
            assert_eq!(
                error.to_string(),
                format!("{construct}: the matrix does not say who writes it")
            );
        }
    }
}
