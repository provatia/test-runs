//! The conformance runner: runs each runtime fixture on `provatia-qti-runtime`
//! and reports it as passed, pending, or failed, and the results by the
//! feature identifiers and levels of the QTI 3 Conformance Certification
//! Guide; it reports a player's verdicts on the rendering fixtures the same
//! way.

mod declarations;
mod matching;
pub(crate) mod report;
mod value;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use declarations::Declarations;
use matching::{Captures, Location};
use report::{FixtureVerdict, Report, Verdict};

use crate::fixtures::{Fixture, subject};
use crate::runtime::{Refusal, Runtime};

/// What runs the session of a fixture: the runtime, or a stand-in whose
/// reports a test of the runner states.
pub(crate) trait Engine {
    /// Opens the session that `request` asks for, in the place of one before
    /// it.
    fn open(&mut self, request: &Value) -> Result<(), Refusal>;

    /// Applies `input` to the open session at the time `at`.
    fn apply(&mut self, input: &Value, at: &str) -> Result<(), Refusal>;

    /// The state of the open session after the last request.
    fn report(&self) -> Value;
}

/// When the session of a fixture is created that gives it no other time.
const CREATED: &str = "2026-01-05T09:00:00Z";

/// A fixture that runs, which is named where the runtime panics on it.
struct Running<'f>(&'f Fixture);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("error: the runtime panicked on {}", self.0.id);
        }
    }
}

/// Runs every runtime fixture, in order; a player's driver runs the
/// rendering fixtures.
pub(crate) fn run(fixtures: &[Fixture], engine: &mut dyn Engine) -> Report {
    let mut runner = Runner::new(engine);
    let results = fixtures
        .iter()
        .filter(|fixture| fixture.id.kind() == "runtime")
        .map(|fixture| {
            let _running = Running(fixture);
            let verdict = runner.verdict(&fixture.document, &fixture.directory);
            FixtureVerdict::new(fixture, verdict)
        })
        .collect();
    Report::new(fixtures, results)
}

/// The verdict on each of `scripts`, runtime fixtures that are run in turn on
/// the test of `directory`, which is read once.
pub fn run_scripts(scripts: impl IntoIterator<Item = Value>, directory: &Path) -> Vec<Verdict> {
    let mut runtime = Runtime::default();
    let mut runner = Runner::new(&mut runtime);
    let scripts = scripts.into_iter();
    scripts
        .map(|script| runner.verdict(&script, directory))
        .collect()
}

/// A runtime fixture. Inputs and expectations are passed on and compared as
/// data.
#[derive(Deserialize)]
struct RuntimeFixture {
    #[serde(default)]
    session: Session,
    steps: Vec<Step>,
    #[serde(flatten)]
    _described: BTreeMap<Description, Value>,
}

/// The members of a runtime fixture that the runner does not act on.
#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
enum Description {
    Title,
    Features,
    Sources,
    Interpretations,
    Scenarios,
}

#[derive(Default, Deserialize)]
struct Session {
    expect: Option<Value>,
    #[serde(flatten)]
    creation: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    at: String,
    input: Value,
    expect: Option<Value>,
}

/// Runs fixtures on an engine.
struct Runner<'e> {
    engine: &'e mut dyn Engine,
    /// What the documents of the fixtures run declare, by their paths.
    declarations: BTreeMap<PathBuf, Declarations>,
}

impl<'e> Runner<'e> {
    fn new(engine: &'e mut dyn Engine) -> Self {
        Self {
            engine,
            declarations: BTreeMap::new(),
        }
    }

    /// Runs `fixture`, whose documents are in `directory`.
    fn verdict(&mut self, fixture: &Value, directory: &Path) -> Verdict {
        let RuntimeFixture { session, steps, .. } = match RuntimeFixture::deserialize(fixture) {
            Ok(fixture) => fixture,
            Err(error) => return Verdict::Failed(format!("malformed fixture: {error}")),
        };
        let documents = subject(directory);
        let document = &documents[0].1;
        let subject: BTreeMap<_, _> = documents.iter().cloned().collect();
        let mut creation = json!({ "at": CREATED, "seed": 1 });
        for (member, value) in session.creation {
            creation[member] = value;
        }
        let request = json!({ "subject": subject, "session": creation });
        let session_rejected = must_reject(session.expect.as_ref());
        let mut captures = Captures::default();
        match self.engine.open(&request) {
            Ok(()) if session_rejected => {
                return Verdict::Failed(
                    "session: the runtime created a session it must reject".to_owned(),
                );
            }
            Ok(()) => {}
            Err(Refusal::Rejected) if session_rejected => return Verdict::Passed,
            Err(Refusal::Rejected) => {
                return Verdict::Failed("session: the runtime rejected the session".to_owned());
            }
            Err(Refusal::Pending(reason)) => return Verdict::Pending(on_one_line(&reason)),
            Err(Refusal::Error(message)) => {
                return Verdict::Failed(format!("session: {}", on_one_line(&message)));
            }
        }
        // The declarations are read only to compare a report, so that a fixture
        // whose session must be rejected may name a document that does not read.
        let declarations = match self.declarations.entry(document.clone()) {
            Entry::Occupied(read) => read.into_mut(),
            Entry::Vacant(place) => match Declarations::read(place.key()) {
                Ok(declarations) => place.insert(declarations),
                Err(error) => return Verdict::Failed(format!("subject: {error}")),
            },
        };
        let expected = session.expect.as_ref();
        if let Err(problem) = compare(expected, &*self.engine, declarations, &mut captures) {
            return Verdict::Failed(format!("session: {problem}"));
        }
        for (index, step) in steps.iter().enumerate() {
            let named = |what: &str| format!("step {index}, at {}: {what}", step.at);
            let failed = |problem: &str| Verdict::Failed(named(problem));
            let mut input = match matching::substitute(&step.input, &captures) {
                Ok(input) => input,
                Err(problem) => return failed(&problem),
            };
            if let Some(Value::String(document)) = input.get("document") {
                input["document"] = json!(directory.join(document));
            }
            let rejected = match self.engine.apply(&input, &step.at) {
                Ok(()) => false,
                Err(Refusal::Rejected) => true,
                Err(Refusal::Pending(reason)) => {
                    return Verdict::Pending(named(&on_one_line(&reason)));
                }
                Err(Refusal::Error(message)) => return failed(&on_one_line(&message)),
            };
            if rejected != must_reject(step.expect.as_ref()) {
                return failed(&if rejected {
                    let report = self.engine.report();
                    let item = report
                        .pointer("/test/position/item")
                        .and_then(Value::as_str);
                    let place = item.map_or_default(|item| format!(" at the item {item}"));
                    format!("the runtime rejected {input}{place}")
                } else {
                    "the runtime accepted an input it must reject".to_owned()
                });
            }
            if let Err(problem) = compare(
                step.expect.as_ref(),
                &*self.engine,
                declarations,
                &mut captures,
            ) {
                return failed(&problem);
            }
        }
        Verdict::Passed
    }
}

/// `reason`, which holds a line for each fault of a document, on the one line
/// that the report has for a fixture.
fn on_one_line(reason: &str) -> String {
    reason.lines().collect::<Vec<_>>().join("; ")
}

/// Checks what `engine` reports against an expectation, but for its
/// `rejected` member.
fn compare(
    expect: Option<&Value>,
    engine: &dyn Engine,
    declarations: &Declarations,
    captures: &mut Captures,
) -> Result<(), String> {
    let Some(Value::Object(expect)) = expect else {
        return Ok(());
    };
    let mut expected = expect.clone();
    expected.remove("rejected");
    let expected = Value::Object(expected);
    let unordered = declarations.unordered(&expected);
    matching::check(
        &expected,
        Some(&engine.report()),
        &Location::default(),
        &unordered,
        captures,
    )
}

/// Whether `expect` states `"rejected": true`.
fn must_reject(expect: Option<&Value>) -> bool {
    expect
        .and_then(|expect| expect.get("rejected"))
        .is_some_and(|value| value == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::FixtureId;
    use crate::test_material::{self, Scratch};

    /// An item of a shuffled choice interaction of `choices`, of which
    /// `fixed` keeps its place, scored with `match_correct`, `ChoiceB` being
    /// correct.
    fn choice_item(choices: &[&str], fixed: Option<&str>) -> String {
        let simple_choices: Vec<String> = choices
            .iter()
            .map(|&choice| {
                let fixed = if Some(choice) == fixed { r#" fixed="true""# } else { "" };
                format!(r#"<qti-simple-choice identifier="{choice}"{fixed}>{choice}</qti-simple-choice>"#)
            })
            .collect();
        let simple_choices = simple_choices.concat();
        format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="example" title="Example" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceB</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" shuffle="true" max-choices="1">{simple_choices}</qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        )
    }

    /// The item of the sample fixture, whose last choice is fixed.
    fn item() -> String {
        choice_item(
            &["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"],
            Some("ChoiceD"),
        )
    }

    /// Fixtures in a directory of their own, holding their documents.
    struct Example {
        fixtures: Vec<Fixture>,
        directory: Scratch,
    }

    impl Example {
        /// The sample fixture with its item.
        fn new() -> Self {
            Self::with(test_material::example(), &[("item.xml", &item())])
        }

        /// The fixture `document` with `documents`, by file name.
        fn with(document: Value, documents: &[(&str, &str)]) -> Self {
            let directory = Scratch::new();
            for (name, text) in documents {
                directory.write(name, text);
            }
            let mut fixture = test_material::fixture(document);
            fixture.directory = directory.path().to_path_buf();
            Example {
                fixtures: vec![fixture],
                directory,
            }
        }

        fn directory(&self) -> &Path {
            self.directory.path()
        }
    }

    /// What becomes of a request, and the state after it.
    type Answer = (Result<(), Refusal>, Value);

    /// An engine that gives prepared answers in turn, the last of them again
    /// and again, and records what it was asked.
    struct Scripted {
        answers: Vec<Answer>,
        requests: Vec<Value>,
    }

    impl Scripted {
        fn new(answers: impl Into<Vec<Answer>>) -> Self {
            Scripted {
                answers: answers.into(),
                requests: Vec::new(),
            }
        }

        fn answer(&mut self, request: Value) -> Result<(), Refusal> {
            self.requests.push(request);
            self.last().0.clone()
        }

        /// The answer to the last request.
        fn last(&self) -> &Answer {
            &self.answers[self.requests.len().min(self.answers.len()) - 1]
        }
    }

    impl Engine for Scripted {
        fn open(&mut self, request: &Value) -> Result<(), Refusal> {
            self.answer(request.clone())
        }

        fn apply(&mut self, input: &Value, at: &str) -> Result<(), Refusal> {
            self.answer(json!({ "input": input, "at": at }))
        }

        fn report(&self) -> Value {
            self.last().1.clone()
        }
    }

    fn pending(reason: &str) -> Answer {
        (Err(Refusal::Pending(reason.to_owned())), Value::Null)
    }

    fn reported(state: Value) -> Answer {
        (Ok(()), state)
    }

    fn rejected(state: Value) -> Answer {
        (Err(Refusal::Rejected), state)
    }

    /// The answers of an engine that runs the example correctly, presenting
    /// the choices in `order`.
    fn presenting(order: [&str; 4]) -> Scripted {
        let item = |state: &str, variables: Value| {
            let order = json!({ "RESPONSE": order });
            let item = json!({ "state": state, "order": order, "variables": variables });
            reported(json!({ "item": item }))
        };
        Scripted::new([
            item(
                "initial",
                json!({ "completionStatus": { "base": { "identifier": "not_attempted" } } }),
            ),
            item(
                "interacting",
                json!({
                    "numAttempts": { "base": { "integer": 1 } },
                    "completionStatus": { "base": { "identifier": "unknown" } },
                }),
            ),
            item("interacting", json!({})),
            item(
                "closed",
                json!({ "SCORE": { "base": { "float": 1.0 } }, "duration": { "base": { "duration": "PT20S" } } }),
            ),
            rejected(json!({ "item": { "state": "closed" } })),
        ])
    }

    const DECLARED: [&str; 4] = ["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"];

    /// qti/conformance-suite#Fixture that the runtime does not run
    #[test]
    fn a_fixture_the_engine_does_not_run_is_pending() {
        let example = Example::new();
        let mut engine = Scripted::new([pending("choice interactions are not supported")]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(report.verdicts.len(), 1);
        assert_eq!(report.verdicts[0].id, FixtureId::new("runtime/example"));
        let carried: Vec<String> = report.verdicts[0]
            .features
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(carried, ["Q-2", "I-9b"]);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Pending("choice interactions are not supported".to_owned())
        );
        assert!(!report.passes());
    }

    #[test]
    fn an_input_the_engine_does_not_run_ends_the_fixture_as_pending() {
        let example = Example::new();
        let mut engine = presenting(DECLARED);
        engine.answers[2] = pending("responses are not supported");
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Pending(
                "step 1, at 2026-01-05T09:00:20Z: responses are not supported".to_owned()
            )
        );
        assert!(!report.passes());
        assert_eq!(
            engine.requests.len(),
            3,
            "no step follows the pending input"
        );
    }

    #[test]
    fn fixed_state_that_differs_from_the_expectation_fails() {
        let example = Example::new();
        let mut engine = presenting(DECLARED);
        engine.answers.truncate(1);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 0, at 2026-01-05T09:00:05Z: item.state: expected \"interacting\", reported \"initial\"".to_owned()
            )
        );
        assert!(!report.passes());
    }

    /// qti/conformance-suite#Shuffled choices
    #[test]
    fn engines_that_shuffle_differently_both_pass() {
        let example = Example::new();
        for order in [
            ["ChoiceC", "ChoiceA", "ChoiceB", "ChoiceD"],
            ["ChoiceB", "ChoiceC", "ChoiceA", "ChoiceD"],
        ] {
            let mut engine = presenting(order);
            let report = run(&example.fixtures, &mut engine);
            assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{order:?}");
        }
        let mut moved = presenting(["ChoiceD", "ChoiceA", "ChoiceB", "ChoiceC"]);
        let report = run(&example.fixtures, &mut moved);
        assert!(
            matches!(&report.verdicts[0].verdict, Verdict::Failed(reason) if reason.starts_with("session: item.order.RESPONSE: expected ChoiceD in its place")),
            "{report}"
        );
    }

    /// qti/conformance-suite#Reported order used by a later step
    #[test]
    fn a_later_step_responds_with_the_first_choice_presented() {
        let document = json!({
            "title": "A response names the first choice presented",
            "sources": [{ "document": "QTI 3.0.1 information model", "section": "5.30 ChoiceInteraction Class Description" }],
            "session": { "expect": { "item": { "order": { "RESPONSE": {
                "$permutationOf": ["ChoiceA", "ChoiceB", "ChoiceC"],
            } } } } },
            "steps": [
                {
                    "at": "2026-01-05T09:00:05Z",
                    "input": { "type": "begin" },
                    "expect": { "item": { "order": { "RESPONSE": [
                        { "$capture": "first" },
                        { "$capture": "second" },
                        { "$capture": "third" },
                    ] } } },
                },
                {
                    "at": "2026-01-05T09:00:10Z",
                    "input": {
                        "type": "respond",
                        "responses": { "RESPONSE": { "base": { "identifier": { "$captured": "first" } } } },
                    },
                },
            ],
        });
        let example = Example::with(
            document,
            &[(
                "item.xml",
                &choice_item(&["ChoiceA", "ChoiceB", "ChoiceC"], None),
            )],
        );
        for order in [
            ["ChoiceC", "ChoiceA", "ChoiceB"],
            ["ChoiceB", "ChoiceC", "ChoiceA"],
        ] {
            let presented = json!({ "item": { "order": { "RESPONSE": order } } });
            let mut engine = Scripted::new([reported(presented)]);
            let report = run(&example.fixtures, &mut engine);
            assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
            assert_eq!(
                engine.requests[2],
                json!({
                    "input": { "type": "respond", "responses": { "RESPONSE": { "base": { "identifier": order[0] } } } },
                    "at": "2026-01-05T09:00:10Z",
                })
            );
        }
    }

    /// qti/conformance-suite#Fixture run from its data
    #[test]
    fn an_engine_is_asked_for_the_session_and_each_input() {
        let example = Example::new();
        let mut engine = presenting(DECLARED);
        run(&example.fixtures, &mut engine);
        assert_eq!(
            engine.requests[0],
            json!({
                "subject": { "item": example.directory().join("item.xml") },
                "session": { "at": "2026-01-05T09:00:00Z", "seed": 7 },
            })
        );
        assert_eq!(
            engine.requests[1],
            json!({ "input": { "type": "begin" }, "at": "2026-01-05T09:00:05Z" })
        );
        assert_eq!(engine.requests.len(), 5);
    }

    /// A test whose item `I1` declares `TALLY` of multiple cardinality and
    /// `PODIUM` of ordered cardinality, and a fixture that expects both of
    /// the session it opens.
    fn containers() -> Example {
        let test = r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="containers" title="Containers">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Section" visible="true">
      <qti-assessment-item-ref identifier="I1" href="item.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#;
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="containers-item" title="Containers" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="TALLY" cardinality="multiple" base-type="integer"/>
  <qti-response-declaration identifier="PODIUM" cardinality="ordered" base-type="identifier"/>
</qti-assessment-item>"#;
        let mut document = test_material::example();
        document["session"]["expect"] = json!({ "test": { "items": { "I1": { "variables": {
            "TALLY": { "list": { "integer": [3, 1, 3] } },
            "PODIUM": { "list": { "identifier": ["gold", "silver"] } },
        }}}}});
        document["steps"] = json!([{ "at": "2026-01-05T09:00:05Z", "input": { "type": "begin" } }]);
        Example::with(document, &[("test.xml", test), ("item.xml", item)])
    }

    /// An engine that reports `I1` holding `tally` and `podium`.
    fn holding(tally: &[i64], podium: &[&str]) -> Scripted {
        let report = json!({ "test": { "items": { "I1": { "variables": {
            "TALLY": { "list": { "integer": tally } },
            "PODIUM": { "list": { "identifier": podium } },
        }}}}});
        Scripted::new([reported(report)])
    }

    #[test]
    fn a_value_of_multiple_cardinality_matches_in_any_order() {
        let example = containers();
        let mut engine = holding(&[1, 3, 3], &["gold", "silver"]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        let mut engine = holding(&[1, 1, 3], &["gold", "silver"]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(r#"session: test.items.I1.variables.TALLY: expected {"list":{"integer":[3,1,3]}}, reported {"list":{"integer":[1,1,3]}}"#.to_owned())
        );
    }

    #[test]
    fn a_value_of_ordered_cardinality_matches_in_order() {
        let example = containers();
        let mut engine = holding(&[3, 1, 3], &["silver", "gold"]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(r#"session: test.items.I1.variables.PODIUM.list.identifier[0]: expected "gold", reported "silver""#.to_owned())
        );
    }

    /// The sample fixture changed to expect that the creation of its session
    /// is rejected.
    fn rejected_creation() -> Example {
        let mut document = test_material::example();
        document["session"]["expect"] = json!({ "rejected": true });
        document["steps"] = json!([]);
        Example::with(document, &[("item.xml", &item())])
    }

    #[test]
    fn a_fixture_expecting_a_rejected_session_passes_when_it_is_rejected() {
        let example = rejected_creation();
        let mut engine = Scripted::new([rejected(Value::Null)]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        let mut engine = Scripted::new([pending("tests are not supported")]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Pending("tests are not supported".to_owned())
        );
    }

    #[test]
    fn a_fixture_expecting_a_rejected_session_reads_none_of_its_documents() {
        let mut document = test_material::example();
        document["session"]["expect"] = json!({ "rejected": true });
        document["steps"] = json!([]);
        let example = Example::with(document, &[("item.xml", "<qti-assessment-item")]);
        let mut engine = Scripted::new([rejected(Value::Null)]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
    }

    #[test]
    fn a_misspelt_member_of_a_fixture_fails_it() {
        let mut document = test_material::example();
        document["sesion"] = document["session"].take();
        document
            .as_object_mut()
            .expect("an object")
            .remove("session");
        let example = Example::with(document, &[("item.xml", &item())]);
        let report = run(&example.fixtures, &mut presenting(DECLARED));
        assert!(
            matches!(&report.verdicts[0].verdict, Verdict::Failed(reason) if reason.starts_with("malformed fixture: unknown variant `sesion`")),
            "{report}"
        );
    }

    #[test]
    fn a_reason_of_two_lines_stands_on_one() {
        let example = Example::new();
        let mut engine = Scripted::new([pending("item.xml:\nline 3: a drawing")]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Pending("item.xml:; line 3: a drawing".to_owned())
        );
    }

    #[test]
    fn a_session_created_where_it_must_be_rejected_fails() {
        let example = rejected_creation();
        let mut engine = Scripted::new([reported(json!({ "item": { "state": "initial" } }))]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed("session: the runtime created a session it must reject".to_owned())
        );
    }

    #[test]
    fn a_rejected_session_fails_a_fixture_that_expects_a_session() {
        let example = Example::new();
        let mut engine = Scripted::new([rejected(Value::Null)]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed("session: the runtime rejected the session".to_owned())
        );
    }

    #[test]
    fn the_document_of_a_reevaluation_is_found_beside_the_fixture() {
        let mut document = test_material::example();
        document["steps"][3] = json!({
            "at": "2026-01-05T09:00:30Z",
            "input": { "type": "reevaluate", "document": "item-v2.xml" },
        });
        let mut engine = presenting(DECLARED);
        engine.answers[4] = reported(json!({ "item": { "state": "closed" } }));
        let example = Example::with(document, &[("item.xml", &item())]);
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        assert_eq!(
            engine.requests[4],
            json!({
                "input": { "type": "reevaluate", "document": example.directory().join("item-v2.xml") },
                "at": "2026-01-05T09:00:30Z",
            })
        );
    }

    #[test]
    fn accepting_an_input_that_must_be_rejected_fails() {
        let example = Example::new();
        let mut engine = presenting(DECLARED);
        engine.answers[4] = reported(json!({ "item": { "state": "closed" } }));
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 3, at 2026-01-05T09:00:30Z: the runtime accepted an input it must reject"
                    .to_owned()
            )
        );
    }

    #[test]
    fn an_input_rejected_against_the_expectation_is_named_with_its_item() {
        let example = Example::new();
        let mut engine = presenting(DECLARED);
        engine.answers[1] = rejected(json!({ "test": { "position": { "item": "I1[2]" } } }));
        let report = run(&example.fixtures, &mut engine);
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 0, at 2026-01-05T09:00:05Z: the runtime rejected {\"type\":\"begin\"} at the item I1[2]"
                    .to_owned()
            )
        );
    }
    #[test]
    fn every_runtime_fixture_fails_an_engine_that_reports_no_state() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixtures =
            crate::fixtures::discover(&root.join(crate::FIXTURES)).expect("the fixtures are read");
        let report = run(&fixtures, &mut Scripted::new([reported(json!({}))]));
        let unfailed: Vec<_> = report
            .verdicts
            .iter()
            .filter(|fixture| !matches!(fixture.verdict, Verdict::Failed(_)))
            .map(|fixture| fixture.id.as_str())
            .collect();
        assert_eq!(unfailed, Vec::<&str>::new());
        assert!(!report.verdicts.is_empty());
    }
}
