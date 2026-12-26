//! The scripts of a testing programme: each a runtime fixture without a
//! subject, of which a step may answer whole sections, by a letter for each
//! question.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::format_sheet::{FormatSheet, Section};
use crate::sheets::{self, Programme};
use crate::{Result, package};

/// The directory of the scripts, in that of a programme.
pub(crate) const RUNS: &str = "runs";

/// What stands in the place of a letter for a question left unanswered.
const UNANSWERED: char = '.';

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
/// sections of its test written out as the steps that give each answer.
pub(crate) fn read(root: &Path, programme: &Programme) -> Result<BTreeMap<String, Value>> {
    let runs = root.join(&programme.name).join(RUNS);
    let scripts = names(root, programme)?.into_iter().map(|name| {
        let script = sheets::parse(&runs.join(&name))?;
        let script = written_out(script, &programme.sheet)
            .map_err(|error| format!("{}/{name}: {error}", programme.path(RUNS)))?;
        Ok((name, script))
    });
    scripts.collect()
}

/// `script` with each step that answers sections of `sheet` written out.
fn written_out(mut script: Value, sheet: &FormatSheet) -> Result<Value> {
    let Some(steps) = script.get_mut("steps").and_then(Value::as_array_mut) else {
        return Ok(script);
    };
    let mut written = Vec::new();
    let mut begun = BTreeSet::new();
    for (index, step) in steps.drain(..).enumerate() {
        if step.get("answers").is_none() {
            written.push(step);
            continue;
        }
        let steps = Answers::deserialize(step)
            .map_err(Into::into)
            .and_then(|answers| answers.steps(sheet, &mut begun));
        written.extend(steps.map_err(|error| format!("/steps/{index}: {error}"))?);
    }
    *steps = written;
    Ok(script)
}

/// A step that answers sections, by their identifiers: for each question in
/// turn the letter of the option chosen, or of the part of a sentence, or
/// [`UNANSWERED`].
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
    fn steps(self, sheet: &FormatSheet, begun: &mut BTreeSet<String>) -> Result<Vec<Value>> {
        let Self { at, mut answers } = self;
        let mut steps = Vec::new();
        for part in &sheet.parts {
            // How many moves forward lead to the next item.
            let mut ahead = 0;
            for section in &part.sections {
                let Some(letters) = answers.remove(&section.identifier) else {
                    continue;
                };
                for (item, responses) in responses(section, &letters)? {
                    if !responses.is_empty() {
                        let targets = if part.is_linear() {
                            vec![json!("next"); ahead]
                        } else {
                            vec![json!({ "item": item })]
                        };
                        steps.extend(targets.into_iter().map(|target| {
                            let input = json!({ "type": "navigate", "target": target });
                            json!({ "at": at, "input": input })
                        }));
                        if begun.insert(item.clone()) {
                            steps.push(json!({
                                "at": at,
                                "input": { "type": "begin" },
                                "expect": { "test": { "position": { "item": item } } },
                            }));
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

/// The identifier of each item of `section`, with the responses that
/// `letters`, one for each question, give it.
fn responses(section: &Section, letters: &str) -> Result<Vec<(String, Map<String, Value>)>> {
    let identifier = &section.identifier;
    if section.parallel_forms.is_some() {
        return Err(format!("{identifier} is given in versions, which letters do not name").into());
    }
    let (given, count) = (letters.chars().count(), section.questions.count);
    if given != count {
        return Err(format!("{identifier} has {count} questions, not {given}").into());
    }
    let mut letters = letters
        .chars()
        .map(|letter| (letter != UNANSWERED).then_some(letter));
    let items = section.items()?.into_iter().map(|item| {
        let responses = package::chosen(&item, letters.by_ref().take(item.questions))
            .map_err(|error| format!("{identifier}: {error}"))?;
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
    fn letters_that_the_sections_cannot_take_are_refused_where_they_stand() {
        for (answers, problem) in [
            (
                json!({ "speaking1": "A" }),
                "the test has no section speaking1",
            ),
            (
                json!({ "listening2": "A" }),
                "listening2 is given in versions, which letters do not name",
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
