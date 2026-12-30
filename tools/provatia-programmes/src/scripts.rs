//! The scripts of a testing programme: each a runtime fixture without a
//! subject, of which a step may answer whole sections, by a letter for each
//! question, or mark several answers.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use provatia_conformance::read_json;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::format_sheet::{FormatSheet, Section};
use crate::sheets::Programme;
use crate::{Result, package};

/// The directory of the scripts, in that of a programme.
pub(crate) const RUNS: &str = "runs";

/// What stands in the place of a letter for a question left unanswered.
const UNANSWERED: char = '.';

/// What stands in the place of a letter for the right answer to a question of
/// any kind.
const RIGHT: char = '+';

/// The names of the scripts of `programme`, below `root`: the JSON files of
/// its directory `runs`, in order.
pub(crate) fn names(root: &Path, programme: &Programme) -> Result<Vec<String>> {
    let directory = root.join(&programme.name).join(RUNS);
    if !directory.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if Path::new(&name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// The scripts of `programme`, below `root`, by name, each step that answers
/// sections of its test, or marks answers, written out as the steps that give
/// each answer or mark.
pub(crate) fn read(root: &Path, programme: &Programme) -> Result<BTreeMap<String, Value>> {
    let runs = root.join(&programme.name).join(RUNS);
    let scripts = names(root, programme)?.into_iter().map(|name| {
        let script = read_json(&runs.join(&name))?;
        let script = written_out(script, &programme.sheet)
            .map_err(|error| format!("{}/{name}: {error}", programme.path(RUNS)))?;
        Ok((name, script))
    });
    scripts.collect()
}

/// `script` with each step that answers sections of `sheet`, or marks answers,
/// written out.
fn written_out(mut script: Value, sheet: &FormatSheet) -> Result<Value> {
    let Some(steps) = script.get_mut("steps").and_then(Value::as_array_mut) else {
        return Ok(script);
    };
    let mut written = Vec::new();
    let mut begun = BTreeSet::new();
    for (index, step) in steps.drain(..).enumerate() {
        let steps = if step.get("answers").is_some() {
            Answers::deserialize(step)
                .map_err(Into::into)
                .and_then(|answers| answers.steps(sheet, &mut begun))
        } else if step.get("marks").is_some() {
            Marks::deserialize(step)
                .map(Marks::steps)
                .map_err(Into::into)
        } else {
            Ok(vec![step])
        };
        written.extend(steps.map_err(|error: Box<dyn Error>| format!("/steps/{index}: {error}"))?);
    }
    *steps = written;
    Ok(script)
}

/// A step that gives the marks of answers: by the identifier of the item, for
/// each outcome its points.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marks {
    at: String,
    marks: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Marks {
    /// The steps that give the marks, all at its time.
    fn steps(self) -> Vec<Value> {
        let Self { at, marks } = self;
        let marks = marks.iter().flat_map(|(item, marks)| {
            let marks = marks.iter();
            marks.map(move |(outcome, points)| (item, outcome, points))
        });
        let steps = marks.map(|(item, outcome, points)| {
            let value = json!({ "base": { "float": points } });
            let input = json!({
                "type": "externalScore", "item": item, "outcome": outcome, "value": value,
            });
            json!({ "at": at, "input": input })
        });
        steps.collect()
    }
}

/// A step that answers sections, by their identifiers: for each question in
/// turn the letter of the option chosen, or of the part of a sentence, or
/// [`RIGHT`], or [`UNANSWERED`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answers {
    at: String,
    answers: BTreeMap<String, String>,
}

impl Answers {
    /// The steps that give the answers, all at its time: the candidate moves
    /// to each item that they answer, in the order of `sheet`, begins it
    /// where it is expected, unless it is one of those `begun`, and responds.
    /// To an item of which each candidate meets one of several versions they
    /// move from the part's first item on, since no script names the version.
    fn steps(self, sheet: &FormatSheet, begun: &mut BTreeSet<String>) -> Result<Vec<Value>> {
        let Self { at, mut answers } = self;
        let mut steps = Vec::new();
        // The number through the test of the section's first question.
        let mut start = 1;
        for part in &sheet.parts {
            // How many moves forward lead to the next item.
            let mut ahead = 0;
            for section in &part.sections {
                let number = start;
                start += section.numbered_questions();
                let Some(letters) = answers.remove(&section.identifier) else {
                    continue;
                };
                for (item, responses) in responses(number, section, &letters)? {
                    if !responses.is_empty() {
                        let is_version = section.parallel_forms.is_some();
                        let targets = if part.is_linear() || is_version {
                            vec![json!("next"); ahead]
                        } else {
                            vec![json!({ "item": item })]
                        };
                        steps.extend(targets.into_iter().map(|target| {
                            let input = json!({ "type": "navigate", "target": target });
                            json!({ "at": at, "input": input })
                        }));
                        if begun.insert(item.clone()) {
                            let mut beginning = json!({ "at": at, "input": { "type": "begin" } });
                            if !is_version {
                                beginning["expect"] =
                                    json!({ "test": { "position": { "item": item } } });
                            }
                            steps.push(beginning);
                        }
                        let input = json!({ "type": "respond", "responses": responses });
                        steps.push(json!({ "at": at, "input": input }));
                        ahead = 0;
                    }
                    ahead += 1;
                }
            }
        }
        match answers.keys().next() {
            Some(unknown) => Err(format!("the test has no section {unknown}").into()),
            None => Ok(steps),
        }
    }
}

/// The identifier of each item of `section`, whose first question is the
/// `number`-th of the test, with the responses that `letters`, one for each
/// question, give it.
fn responses(
    number: usize,
    section: &Section,
    letters: &str,
) -> Result<Vec<(String, Map<String, Value>)>> {
    let identifier = &section.identifier;
    let (given, count) = (letters.chars().count(), section.questions.count);
    if given != count {
        return Err(format!("{identifier} has {count} questions, not {given}").into());
    }
    let mut letters = letters.chars();
    let items = section.items()?.into_iter().map(|item| {
        let given: Vec<char> = letters.by_ref().take(item.questions).collect();
        let chosen = given.iter().map(|letter| {
            let is_chosen = ![UNANSWERED, RIGHT].contains(letter);
            is_chosen.then_some(*letter)
        });
        let right: Vec<usize> = (0..given.len())
            .filter(|place| given[*place] == RIGHT)
            .collect();
        let responses = package::chosen(&item, chosen).and_then(|mut responses| {
            responses.extend(package::right_answers(
                number + item.first,
                &item,
                section,
                &right,
            )?);
            Ok(responses)
        });
        let responses = responses.map_err(|error| format!("{identifier}: {error}"))?;
        Ok((package::item_identifier(section, item.first), responses))
    });
    items.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_material::{cited, programme, sheet};

    /// The steps that each of `answers` in turn stands for in the made-up
    /// testing programme, whose sections `listening1` and `reading1` each have
    /// 6 questions, the last of `listening1` a sentence with a wrong part and
    /// the first two of `reading1` in one item, and whose second part is linear.
    fn steps(answers: &[Value]) -> Result<Vec<Value>> {
        let mut format = programme().format;
        for part in format["parts"].as_array_mut().expect("the parts") {
            part["sections"][0]["questions"]["count"] = 6.into();
        }
        let listening = &mut format["parts"][0]["sections"];
        listening[0]["questionKinds"] = cited(
            json!([{ "interaction": "choice", "choices": 4, "count": 5 }, { "interaction": "wrongPart", "count": 1 }]),
        );
        let sections = listening.as_array_mut().expect("the sections");
        sections.push(json!({
            "identifier": "listening2",
            "title": "Listening in versions",
            "questions": cited(json!({ "count": 1 })),
            "parallelForms": cited(json!({ "count": 2 })),
            "questionKinds": [cited(json!({ "interaction": "choice", "choices": 4 }))],
            "scoring": cited(json!({ "correct": 1, "incorrect": 0, "unanswered": 0 })),
        }));
        let reading = &mut format["parts"][1];
        reading["navigation"] = cited(json!({ "mode": "linear" }));
        reading["sections"][0]["questionKinds"] = cited(
            json!([{ "interaction": "choice", "choices": 4, "together": 2, "count": 2 }, { "interaction": "choice", "choices": 3, "count": 3 }, { "interaction": "textEntry", "count": 1 }]),
        );
        let sheet = sheet(&format);
        let mut steps: Vec<Value> = answers
            .iter()
            .map(|answers| json!({ "at": "2027-04-10T09:00:00+07:00", "answers": answers }))
            .collect();
        let end = json!({ "at": "2027-04-10T09:01:00+07:00", "input": { "type": "endTest" } });
        steps.push(end.clone());
        let mut script = written_out(json!({ "steps": steps }), &sheet)?;
        let Some(Value::Array(mut steps)) = script.get_mut("steps").map(Value::take) else {
            panic!("the steps");
        };
        assert_eq!(steps.pop(), Some(end), "the step after the answers");
        Ok(steps)
    }

    /// What a candidate does in `steps`, a word for each input: where they
    /// move, that they begin, and what they respond.
    fn inputs(answers: &[Value]) -> Vec<String> {
        let steps = steps(answers).expect("the steps");
        let inputs = steps.iter().map(|step| {
            assert_eq!(step["at"], "2027-04-10T09:00:00+07:00");
            let input = &step["input"];
            match input["type"].as_str().expect("a type") {
                "navigate" => input["target"].to_string(),
                "begin" => format!("begin {}", step["expect"]["test"]["position"]["item"]),
                _ => input["responses"].to_string(),
            }
        });
        inputs.collect()
    }

    #[test]
    fn a_letter_for_each_question_moves_to_begins_and_answers_those_answered() {
        assert_eq!(
            inputs(&[json!({ "listening1": ".B...D" })]),
            [
                r#"{"item":"listening1-02"}"#,
                r#"begin "listening1-02""#,
                r#"{"RESPONSE":{"base":{"identifier":"B"}}}"#,
                r#"{"item":"listening1-06"}"#,
                r#"begin "listening1-06""#,
                r#"{"RESPONSE":{"base":{"identifier":"D"}}}"#,
            ]
        );
    }

    #[test]
    fn a_plus_answers_a_question_of_any_kind_rightly() {
        assert_eq!(
            inputs(&[
                json!({ "listening1": "...+.+" }),
                json!({ "reading1": ".+...+" })
            ]),
            [
                r#"{"item":"listening1-04"}"#,
                r#"begin "listening1-04""#,
                r#"{"RESPONSE":{"base":{"identifier":"D"}}}"#,
                r#"{"item":"listening1-06"}"#,
                r#"begin "listening1-06""#,
                r#"{"RESPONSE":{"base":{"identifier":"B"}}}"#,
                r#"begin "reading1-01""#,
                r#"{"RESPONSE_2":{"base":{"identifier":"B"}}}"#,
                r#""next""#,
                r#""next""#,
                r#""next""#,
                r#""next""#,
                r#"begin "reading1-06""#,
                r#"{"RESPONSE":{"base":{"integer":6}}}"#,
            ]
        );
    }

    #[test]
    fn a_question_answered_again_is_begun_once() {
        assert_eq!(
            inputs(&[
                json!({ "listening1": "A....." }),
                json!({ "listening1": "C....." }),
            ]),
            [
                r#"{"item":"listening1-01"}"#,
                r#"begin "listening1-01""#,
                r#"{"RESPONSE":{"base":{"identifier":"A"}}}"#,
                r#"{"item":"listening1-01"}"#,
                r#"{"RESPONSE":{"base":{"identifier":"C"}}}"#,
            ]
        );
    }

    #[test]
    fn a_candidate_who_only_goes_forward_passes_each_item_left_unanswered() {
        assert_eq!(
            inputs(&[json!({ "reading1": "DA..C." })]),
            [
                r#"begin "reading1-01""#,
                r#"{"RESPONSE_1":{"base":{"identifier":"D"}},"RESPONSE_2":{"base":{"identifier":"A"}}}"#,
                r#""next""#,
                r#""next""#,
                r#""next""#,
                r#"begin "reading1-05""#,
                r#"{"RESPONSE":{"base":{"identifier":"C"}}}"#,
            ]
        );
    }

    #[test]
    fn a_question_of_which_each_candidate_meets_a_version_is_reached_from_the_one_before() {
        assert_eq!(
            inputs(&[json!({ "listening1": "...AA.", "listening2": "+" })]),
            [
                r#"{"item":"listening1-04"}"#,
                r#"begin "listening1-04""#,
                r#"{"RESPONSE":{"base":{"identifier":"A"}}}"#,
                r#"{"item":"listening1-05"}"#,
                r#"begin "listening1-05""#,
                r#"{"RESPONSE":{"base":{"identifier":"A"}}}"#,
                r#""next""#,
                r#""next""#,
                "begin null",
                r#"{"RESPONSE":{"base":{"identifier":"A"}}}"#,
            ]
        );
    }

    #[test]
    fn a_mark_of_each_outcome_is_given_to_the_item_that_has_it() {
        let marks = json!({ "ESSAY-01": { "CONTENT": 3, "FORM": 0.5 }, "TALK-01": { "SCORE": 4 } });
        let step = json!({ "at": "2027-04-10T10:00:00+07:00", "marks": marks });
        let sheet = programme().read().sheet;
        let script = written_out(json!({ "steps": [step] }), &sheet).expect("the steps");
        let steps = script["steps"].as_array().expect("the steps").iter();
        let given = steps.map(|step| {
            assert_eq!(step["at"], "2027-04-10T10:00:00+07:00");
            let input = &step["input"];
            assert_eq!(input["type"], "externalScore");
            json!([
                input["item"],
                input["outcome"],
                input["value"]["base"]["float"]
            ])
        });
        assert_eq!(
            Value::from_iter(given),
            json!([
                ["ESSAY-01", "CONTENT", 3],
                ["ESSAY-01", "FORM", 0.5],
                ["TALK-01", "SCORE", 4]
            ])
        );
    }

    #[test]
    fn letters_that_the_sections_cannot_take_are_refused_where_they_stand() {
        for (answers, problem) in [
            (
                json!({ "speaking1": "A" }),
                "the test has no section speaking1",
            ),
            (
                json!({ "listening1": "ABCD." }),
                "listening1 has 6 questions, not 5",
            ),
            (
                json!({ "listening1": "ABCD..." }),
                "listening1 has 6 questions, not 7",
            ),
            (
                json!({ "listening1": "..E..." }),
                "listening1: question 3 has no option E",
            ),
            (
                json!({ "reading1": "...D.." }),
                "reading1: question 4 has no option D",
            ),
            (
                json!({ "reading1": ".....A" }),
                "reading1: question 6 has no option A",
            ),
        ] {
            let error = steps(&[answers])
                .expect_err("the letters are refused")
                .to_string();
            assert_eq!(error, format!("/steps/0: {problem}"));
        }
    }

    #[test]
    fn a_step_that_answers_and_does_more_is_refused() {
        let sheet = programme().read().sheet;
        let step = json!({ "at": "2027-04-10T09:00:00+07:00", "answers": {}, "expect": {} });
        let error = written_out(json!({ "steps": [step] }), &sheet).expect_err("it is refused");
        assert_eq!(
            error.to_string(),
            "/steps/0: unknown field `expect`, expected `at` or `answers`"
        );
    }
}
