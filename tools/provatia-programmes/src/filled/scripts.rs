//! Each filled template taken beside its reference simulation, as the scripts
//! of the testing programme say.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::thread;
use std::time::Duration;

use provatia_authoring::templates::TemplateId;
use provatia_conformance::{OpenSession, Refusal, apply, open, parse_timestamp};
use provatia_qti::{AssessmentTest, Cardinality, binding};
use provatia_qti_runtime::{TestContent, TestSession, Timestamp};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use super::{questions, section_named};
use crate::format_sheet::{FormatSheet, Section, Trait};
use crate::sheets::Programme;
use crate::templates::{self, Template, Templates};
use crate::{package, scripts};

/// A template filled with the questions of a reference simulation.
struct Filled {
    id: TemplateId,
    /// Its test, beside the files of the simulation's package.
    directory: TempDir,
    /// What the test parts, the sections, and the items of the simulation
    /// that it has are named in it.
    names: BTreeMap<String, String>,
}

impl Filled {
    /// The document `test` of `template`, whose test parts stand for those of
    /// `sheet`, filled with the questions that these have in `simulation`,
    /// the test of the package at `package`.
    fn new(
        (template, test): (&Template, &str),
        sheet: &FormatSheet,
        (simulation, package): (&AssessmentTest, &Path),
    ) -> Self {
        let read = AssessmentTest::read(test).expect("the filled template reads");
        let held = |test, identifier: &str| {
            questions(section_named(test, identifier).expect("a section of the test"))
        };
        let mut names = BTreeMap::new();
        for (part, own) in template.sheet.parts.iter().zip(&sheet.parts) {
            names.insert(own.identifier.clone(), part.identifier.clone());
            for (section, own) in part.sections.iter().zip(&own.sections) {
                names.insert(own.identifier.clone(), section.identifier.clone());
                let own = held(simulation, &own.identifier);
                for (question, versions) in held(&read, &section.identifier).iter().zip(own) {
                    let (name, _) = question[0];
                    names.extend(
                        versions
                            .iter()
                            .map(|(own, _)| ((*own).to_owned(), name.to_owned())),
                    );
                }
            }
        }
        let directory = tempfile::tempdir().expect("a directory");
        for entry in fs::read_dir(package).expect("the package") {
            let entry = entry.expect("a file of the package");
            if entry.path().is_dir() {
                symlink(entry.path(), directory.path().join(entry.file_name())).expect("a link");
            }
        }
        fs::write(directory.path().join(package::TEST), test).expect("the test is written");
        Self {
            id: template.stated.summary.id.clone(),
            directory,
            names,
        }
    }

    /// The name of the simulation's `outcome` in the template: that of a
    /// section begins with the section's identifier.
    fn outcome(&self, outcome: &str) -> String {
        let of = self.names.iter().filter_map(|(own, name)| {
            let rest = outcome.strip_prefix(own.as_str())?;
            (rest.is_empty() || rest.starts_with('_')).then(|| (own.len(), format!("{name}{rest}")))
        });
        of.max()
            .map_or_else(|| outcome.to_owned(), |(_, name)| name)
    }

    /// `value`, an input or a session of a script, by the names of the
    /// template, which has no parts to choose.
    fn named(&self, value: &Value) -> Value {
        let name = |name: &String| self.names.get(name).unwrap_or(name).clone();
        match value {
            Value::String(text) => name(text).into(),
            Value::Array(values) => values.iter().map(|value| self.named(value)).collect(),
            Value::Object(members) => members
                .iter()
                .filter(|(member, _)| *member != package::CHOSEN)
                .map(|(member, value)| (name(member), self.named(value)))
                .collect::<Map<_, _>>()
                .into(),
            other => other.clone(),
        }
    }
}

/// A test as a candidate takes it.
struct Attempt(OpenSession);

impl Attempt {
    /// The test in `directory`, begun at `at` as `session` says.
    fn begun(directory: &Path, session: &Value, at: &str) -> Self {
        let mut session = session.as_object().expect("a session").clone();
        session.insert("at".to_owned(), json!(at));
        session.remove("expect");
        let test = directory.join(package::TEST);
        let request = json!({ "subject": { "test": test.to_string_lossy() }, "session": session });
        Self(open(&request).expect("the session opens").0)
    }

    fn session(&self) -> (&TestContent, &TestSession) {
        match &self.0 {
            OpenSession::Test {
                content, session, ..
            } => (content, session),
            OpenSession::Item { .. } => panic!("the session of an item"),
        }
    }

    /// The test part and the item where the candidate is, until the test
    /// ends.
    fn position(&self) -> Option<(String, String)> {
        let (content, session) = self.session();
        let position = session.position(content)?;
        Some((position.test_part.to_string(), position.key.to_string()))
    }

    /// The value of `outcome`, if the test declares it.
    fn value(&self, outcome: &str) -> Option<Value> {
        let (content, session) = self.session();
        let outcome = outcome.parse().expect("an identifier");
        content.test().outcome_declaration(&outcome)?;
        let value = session.outcome(&outcome)?;
        Some(binding::to_json(value, Cardinality::Single))
    }

    /// Applies `input`, and says whether the runtime accepted it.
    fn apply(&mut self, input: &Value, at: Timestamp) -> bool {
        match apply(&mut self.0, input, at) {
            Ok(()) => true,
            Err(Refusal::Rejected) => false,
            Err(refusal) => panic!("{input} does not apply: {refusal:?}"),
        }
    }
}

/// A filled template that a candidate takes beside its simulation, without
/// the test parts and the questions it lacks.
struct Beside<'a> {
    filled: &'a Filled,
    /// The test parts it has that the candidate of the script did not
    /// choose, by its names.
    unchosen: Vec<String>,
    /// Whether it has all the parts that this candidate takes, and no other.
    is_whole: bool,
    /// The attempt, from the first test part on that it has.
    attempt: Option<Attempt>,
    /// The traits of each question that the simulation scores by them.
    traits: &'a BTreeMap<String, &'a [Trait]>,
    /// What the script has given the traits of each of these questions.
    marks: BTreeMap<String, BTreeMap<String, f64>>,
    /// How long the candidate was in test parts that it lacks.
    skipped: Duration,
}

impl Beside<'_> {
    /// `input`, or, where it gives a trait of a question its points, the one
    /// score that a marker then gives the question in the template: the points
    /// of its traits so far, and 0 until every decisive one has some.
    fn marked(&mut self, input: &Value) -> Value {
        let item = input["item"].as_str().unwrap_or_default();
        let Some(traits) = self.traits.get(item) else {
            return input.clone();
        };
        let marks = self.marks.entry(item.to_owned()).or_default();
        let outcome = input["outcome"].as_str().expect("a trait").to_owned();
        let points = input["value"]["base"]["float"].as_f64().expect("points");
        marks.insert(outcome, points);
        let points = |of: &Trait| marks.get(&of.outcome).copied().unwrap_or(0.0);
        let decided = traits.iter().all(|of| !of.decisive || points(of) > 0.0);
        let score = if decided {
            traits.iter().map(points).sum()
        } else {
            0.0
        };
        let mut input = input.clone();
        input["outcome"] = "SCORE".into();
        input["value"]["base"]["float"] = score.into();
        input
    }

    /// Lets the time from `last` to `at` pass, with the candidate in `part`
    /// of the simulation, which they take as `session` says.
    fn pass(&mut self, part: Option<&String>, session: &Value, last: &str, at: &str) {
        let here = part.is_some_and(|part| self.filled.names.contains_key(part));
        if self.attempt.is_none() && here {
            let directory = self.filled.directory.path();
            let session = self.filled.named(session);
            self.attempt = Some(Attempt::begun(directory, &session, last));
            self.leave_unchosen(last);
        }
        if self.attempt.is_some() && !here {
            self.skipped += time(at).since(time(last));
        }
    }

    /// The time `at` of the script in this attempt.
    fn time(&self, at: &str) -> Timestamp {
        let since = time(at).since(Timestamp::from_unix_milliseconds(0));
        let since = since.checked_sub(self.skipped).expect("a time");
        Timestamp::from_unix_milliseconds(i64::try_from(since.as_millis()).expect("a time"))
    }

    /// Ends each test part that the candidate of the script did not choose,
    /// at once.
    fn leave_unchosen(&mut self, at: &str) {
        let now = self.time(at);
        let Some(attempt) = &mut self.attempt else {
            return;
        };
        while attempt
            .position()
            .is_some_and(|(part, _)| self.unchosen.contains(&part))
        {
            let ended = attempt.apply(&json!({ "type": "endTestPart" }), now);
            assert!(ended, "{at}: a part that was not chosen does not end");
        }
    }

    /// Applies `input`, which the candidate gave at the question `item` of
    /// `part` of the simulation, where it concerns a test part, a question, or
    /// an outcome of the template, and says whether the runtime accepted it.
    fn apply(
        &mut self,
        input: &Value,
        (part, item): (Option<&str>, Option<&str>),
        at: &str,
    ) -> Option<bool> {
        let now = self.time(at);
        let input = &self.marked(input);
        let attempt = self.attempt.as_mut()?;
        let has = |name: &str| self.filled.names.contains_key(name);
        let concerns = match (input["type"].as_str()?, input["item"].as_str()) {
            ("externalScore", Some(item)) => has(item),
            ("externalScore", None) => attempt.value(input["outcome"].as_str()?).is_some(),
            ("endTest", _) => true,
            ("endTestPart", _) => part.is_some_and(has),
            _ => input["target"]["item"].as_str().or(item).is_some_and(has),
        };
        let accepted = concerns.then(|| attempt.apply(&self.filled.named(input), now));
        self.leave_unchosen(at);
        accepted
    }

    /// The value the template gives the simulation's `outcome`, if it has it.
    fn value(&self, outcome: &str) -> Option<Value> {
        self.attempt.as_ref()?.value(&self.filled.outcome(outcome))
    }
}

/// The time `at` of a script.
fn time(at: &str) -> Timestamp {
    parse_timestamp(at).expect("an RFC 3339 time")
}

/// Whether two values say the same, a whole number and a float among them.
fn same(value: &Value, other: &Value) -> bool {
    match (value, other) {
        (Value::Number(value), Value::Number(other)) => value.as_f64() == other.as_f64(),
        (Value::Object(members), Value::Object(others)) => {
            members.len() == others.len()
                && members
                    .iter()
                    .all(|(name, value)| others.get(name).is_some_and(|other| same(value, other)))
        }
        _ => value == other,
    }
}

/// Takes the simulation in `package` as `script` says, with the templates
/// `beside` it, and gives each input that one of these took otherwise, and
/// each score the script states that one gives otherwise or, unless it
/// `is_left_out`, none gives. The scores `of_choice`, which rest on the parts
/// that a candidate takes, are asked of a template that has these.
fn differences(
    script: &Value,
    package: &Path,
    beside: &mut [Beside<'_>],
    of_choice: &BTreeSet<String>,
    is_left_out: impl Fn(&str) -> bool,
) -> Vec<String> {
    let session = &script["session"];
    let mut last = session["at"].as_str().expect("the time of its creation");
    let mut attempt = Attempt::begun(package, session, last);
    let mut differences = Vec::new();
    for step in script["steps"].as_array().expect("the steps") {
        let (at, mut input) = (step["at"].as_str().expect("a time"), step["input"].clone());
        let (part, item) = attempt.position().unzip();
        // What a script takes from an earlier report is where the candidate is.
        if input["target"]["item"].is_object() {
            input["target"]["item"] = json!(&item);
        }
        for template in &mut *beside {
            template.pass(part.as_ref(), session, last, at);
        }
        last = at;
        let accepted = attempt.apply(&input, time(at));
        for template in &mut *beside {
            let id = &template.filled.id;
            let other = template.apply(&input, (part.as_deref(), item.as_deref()), at);
            if other.is_some_and(|other| other != accepted) {
                let taken = if accepted { "accepted" } else { "rejected" };
                differences.push(format!("{at}: {input}: {taken}, but not in {id}"));
            }
        }
        let stated = step["expect"]["test"]["variables"].as_object();
        for (outcome, stated) in stated.into_iter().flatten() {
            // Only a choice of parts, or answers that a test asks for, leave a
            // score without its value, and a template has neither.
            if stated["base"].is_null() {
                continue;
            }
            let is_asked = |of: &&Beside<'_>| of.is_whole || !of_choice.contains(outcome);
            let mut given = of_choice.contains(outcome) && !beside.iter().any(|of| of.is_whole);
            for template in beside.iter().filter(is_asked) {
                let Some(value) = template.value(outcome) else {
                    continue;
                };
                given = true;
                if !same(&value, stated) {
                    let id = &template.filled.id;
                    differences.push(format!("{at}: {outcome}: {stated}, in {id} {value}"));
                }
            }
            if !given && !is_left_out(outcome) {
                differences.push(format!("{at}: {outcome}: {stated}, in no template"));
            }
        }
    }
    differences
}

/// The scores of `sheet` that rest on which parts a candidate takes: the total
/// of these, its levels, and the final score across stages.
fn of_choice(sheet: &FormatSheet) -> BTreeSet<String> {
    let mut scores = BTreeSet::new();
    let forms = sheet.total.as_ref().and_then(|total| total.of.as_ref());
    if templates::total_of_choices(sheet) || forms.is_some_and(|forms| forms.len() > 1) {
        scores.insert("SCORE".to_owned());
        let levels = sheet.levels.iter();
        let levels = levels.filter(|levels| levels.of.iter().any(|of| of == "SCORE"));
        scores.extend(levels.map(|levels| levels.outcome("SCORE")));
    }
    let stages = sheet.stages.iter().filter(|of| of.percents.len() > 1);
    scores.extend(stages.map(|of| of.identifier.clone()));
    scores
}

/// The traits of each question of `sheet` that is scored by them.
fn traits(sheet: &FormatSheet) -> BTreeMap<String, &[Trait]> {
    let mut traits = BTreeMap::new();
    for section in sheet.sections() {
        let of = section.scoring.traits();
        if !of.is_empty() {
            let questions = package::item_identifiers(section).expect("the questions");
            traits.extend(questions.into_iter().map(|question| (question, of)));
        }
    }
    traits
}

/// The differences of the templates that serve `programme`, below `root`,
/// from its scripts.
fn of_programme(root: &Path, programme: &Programme, templates: &Templates) -> Vec<String> {
    // The simulation, without the times that no template has, so that both
    // take the same inputs.
    let mut sheet = programme.sheet.clone();
    sheet.leave_out_recording_times();
    templates::leave_out_uncounted_time(&mut sheet).expect("the time of its questions");
    let sheet = &sheet;
    let written = tempfile::tempdir().expect("a directory");
    let package = written.path();
    let files = package::files(&programme.name, sheet).expect("the simulation");
    package::write(package, &files).expect("the simulation is written");
    let test = crate::read(&package.join(package::TEST)).expect("the package's test");
    let simulation = AssessmentTest::read(&test).expect("the test reads");
    let filled = super::filled(programme, templates, &test).expect("the templates are filled");
    let traits = traits(sheet);
    // The questions as a template takes them, each with one score.
    let mut one_score = sheet.clone();
    one_score.join_traits();
    let questions = tempfile::tempdir().expect("a directory");
    let files = package::files(&programme.name, &one_score).expect("the questions");
    package::write(questions.path(), &files).expect("the questions are written");
    let serving = templates.serving(&programme.name);
    // The template of another programme has the levels of that one, as the
    // reason in `templates.json` says.
    let is_lent = serving.iter().any(|(of, _)| of.programme != programme.name);
    let is_left_out = |outcome: &str| {
        templates::is_level_of_ability(sheet, outcome) || is_lent && sheet.level(outcome).is_some()
    };
    let filled: Vec<Filled> = serving
        .into_iter()
        .zip(&filled)
        .map(|((template, parts), test)| {
            let kept = templates::kept(sheet, Some(&parts)).expect("its test parts");
            Filled::new((template, test), &kept, (&simulation, questions.path()))
        })
        .collect();
    let of_choice = of_choice(sheet);
    let scripts = scripts::read(root, programme).expect("the scripts");
    let mut found = Vec::new();
    for (name, script) in scripts {
        let chosen = &script["session"]["context"]["variables"][package::CHOSEN];
        let chosen = chosen["list"]["identifier"]
            .as_array()
            .into_iter()
            .flatten();
        let chosen: BTreeSet<&str> = chosen.filter_map(Value::as_str).collect();
        let choices = sheet.parts.iter().filter(|part| part.chosen.is_some());
        let choices: Vec<&str> = choices.map(|part| part.identifier.as_str()).collect();
        let beside = filled.iter().filter_map(|filled| {
            let of = choices
                .iter()
                .filter(|part| filled.names.contains_key(**part));
            let (taken, unchosen): (Vec<&str>, Vec<&str>) =
                of.partition(|part| chosen.contains(*part));
            let concerned = unchosen.is_empty() || !taken.is_empty();
            let mut scored = sheet.parts.iter().filter(|part| {
                let mut sections = part.sections.iter();
                sections.any(Section::counted)
            });
            let is_whole = scored.all(|part| {
                let is_taken = part.chosen.is_none() || chosen.contains(part.identifier.as_str());
                is_taken == filled.names.contains_key(&part.identifier)
            });
            concerned.then(|| Beside {
                filled,
                is_whole,
                unchosen: unchosen
                    .iter()
                    .map(|part| filled.names[*part].clone())
                    .collect(),
                attempt: None,
                traits: &traits,
                marks: BTreeMap::new(),
                skipped: Duration::ZERO,
            })
        });
        let mut beside: Vec<Beside<'_>> = beside.collect();
        let of = differences(&script, package, &mut beside, &of_choice, is_left_out);
        let named = |line| format!("{}/{name}: {line}", programme.name);
        found.extend(of.into_iter().map(named));
    }
    found
}

/// programmes/coverage#Script run on a filled template
#[test]
fn a_filled_template_gives_each_score_that_the_scripts_of_its_programme_state() {
    let root = &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
    let programmes = Programme::discover(root).expect("the testing programmes");
    let templates = &templates::templates(root, &programmes).expect("the templates");
    let differences: Vec<String> = thread::scope(|scope| {
        let taking: Vec<_> = programmes
            .iter()
            .map(|programme| scope.spawn(|| of_programme(root, programme, templates)))
            .collect();
        let taken = taking
            .into_iter()
            .map(|taking| taking.join().expect("they are taken"));
        taken.flatten().collect()
    });
    assert_eq!(differences, Vec::<String>::new());
}
