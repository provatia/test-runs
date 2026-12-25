//! The conformance runner: runs each runtime fixture against an implementation
//! through its adapter and reports it as passed, pending, or failed, and the
//! results by the feature identifiers and levels of the QTI 3 Conformance
//! Certification Guide; it reports a player's verdicts on the rendering
//! fixtures the same way.

pub(crate) mod adapter;
mod declarations;
mod matching;
pub(crate) mod report;
mod value;

use std::path::{self, Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use adapter::{Adapter, Answer};
use declarations::Declarations;
use matching::{Captures, Location};
use report::{FixtureVerdict, Report, Verdict};

use crate::Result;
use crate::fixtures::{Fixture, FixtureId};

/// Runs every runtime fixture, in order; a player's driver runs the
/// rendering fixtures. An error means the adapter could no longer be talked
/// to.
pub(crate) fn run(fixtures: &[Fixture], adapter: &mut dyn Adapter) -> Result<Report> {
    let mut results = Vec::new();
    for fixture in fixtures
        .iter()
        .filter(|fixture| fixture.id.kind() == "runtime")
    {
        let verdict = run_fixture(fixture, adapter)?;
        results.push(FixtureVerdict::new(fixture, verdict));
    }
    Ok(Report::new(fixtures, results))
}

/// Runs each of `scripts`, the file of a runtime fixture that names no
/// `subject`, on the test document `test`, against the adapter that `command`
/// starts, and gives its verdict, in order.
///
/// # Errors
///
/// When a script cannot be read, or the adapter cannot be started or talked
/// to.
pub fn run_scripts(
    scripts: &[PathBuf],
    test: &Path,
    command: &[String],
) -> std::result::Result<Vec<Verdict>, Box<dyn std::error::Error>> {
    let mut adapter = adapter::Process::spawn(command, adapter::DEADLINE)?;
    scripts
        .iter()
        .map(|path| {
            let mut document: Map<String, Value> = serde_json::from_str(&crate::read(path)?)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            document.insert("subject".to_owned(), json!({ "test": test }));
            let fixture = Fixture {
                id: FixtureId::new(path.to_string_lossy()),
                directory: path.parent().unwrap_or(Path::new(".")).to_path_buf(),
                document: document.into(),
            };
            run_fixture(&fixture, &mut adapter)
        })
        .collect()
}

/// The members of a runtime fixture the runner acts on. Inputs and
/// expectations are passed on and compared as data.
#[derive(Deserialize)]
struct RuntimeFixture {
    subject: Subject,
    session: Session,
    steps: Vec<Step>,
}

/// The documents of the session, by paths relative to the fixture file.
#[derive(Deserialize)]
struct Subject {
    #[serde(flatten)]
    document: Document,
    /// The candidate's PNP document.
    pnp: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Document {
    Item(String),
    Test(String),
}

#[derive(Deserialize)]
struct Session {
    expect: Option<Value>,
    #[serde(flatten)]
    creation: Map<String, Value>,
}

#[derive(Deserialize)]
struct Step {
    at: String,
    input: Value,
    expect: Option<Value>,
}

/// Runs one fixture. An error, that the adapter could no longer be talked to,
/// names the fixture and the step.
fn run_fixture(fixture: &Fixture, adapter: &mut dyn Adapter) -> Result<Verdict> {
    let mut exchange = |request: &Value, place: &str| {
        adapter
            .exchange(request)
            .map_err(|error| format!("{}: {place}: {error}", fixture.id))
    };
    let runtime_fixture: RuntimeFixture = match serde_json::from_value(fixture.document.clone()) {
        Ok(runtime_fixture) => runtime_fixture,
        Err(error) => return Ok(Verdict::Failed(format!("malformed fixture: {error}"))),
    };
    let (kind, document) = match &runtime_fixture.subject.document {
        Document::Item(path) => ("item", absolute(&fixture.directory, path)?),
        Document::Test(path) => ("test", absolute(&fixture.directory, path)?),
    };
    let mut subject = json!({ kind: document });
    if let Some(path) = &runtime_fixture.subject.pnp {
        subject["pnp"] = json!(absolute(&fixture.directory, path)?);
    }
    let open = json!({ "open": {
        "fixture": fixture.id.as_str(),
        "subject": subject,
        "session": runtime_fixture.session.creation,
    }});
    let session_rejected = must_reject(runtime_fixture.session.expect.as_ref());
    let mut captures = Captures::default();
    let answer = exchange(&open, "session")?;
    // The declarations are read only to compare a report, so that a
    // fixture whose session must be rejected may name a document that does
    // not read.
    let declarations = match Answer::read(answer) {
        Err(problem) => return Ok(Verdict::Failed(format!("session: {problem}"))),
        Ok(Answer::Pending(reason)) => return Ok(Verdict::Pending(reason)),
        Ok(Answer::Error(message)) => return Ok(Verdict::Failed(format!("session: {message}"))),
        Ok(Answer::Rejected | Answer::Report { rejected: true, .. }) => {
            return Ok(if session_rejected {
                Verdict::Passed
            } else {
                Verdict::Failed("session: the implementation rejected the session".to_owned())
            });
        }
        Ok(Answer::Report { report, .. }) => {
            if session_rejected {
                return Ok(Verdict::Failed(
                    "session: the implementation created a session it must reject".to_owned(),
                ));
            }
            let declarations = match Declarations::read(Path::new(&document)) {
                Ok(declarations) => declarations,
                Err(error) => return Ok(Verdict::Failed(format!("subject: {error}"))),
            };
            if let Err(problem) = compare(
                runtime_fixture.session.expect.as_ref(),
                &report,
                &declarations,
                &mut captures,
            ) {
                return Ok(Verdict::Failed(format!("session: {problem}")));
            }
            declarations
        }
    };
    for (index, step) in runtime_fixture.steps.iter().enumerate() {
        let place = format!("step {index}, at {}", step.at);
        let named = |what: String| format!("{place}: {what}");
        let failed = |problem: String| Ok(Verdict::Failed(named(problem)));
        let mut input = match matching::substitute(&step.input, &captures) {
            Ok(input) => input,
            Err(problem) => return failed(problem),
        };
        if let Some(Value::String(document)) = input.get_mut("document") {
            *document = absolute(&fixture.directory, document)?;
        }
        let answer = exchange(&json!({ "input": input, "at": step.at }), &place)?;
        let (report, rejected) = match Answer::read(answer) {
            Ok(Answer::Report { report, rejected }) => (report, rejected),
            Ok(Answer::Rejected) => {
                return failed(
                    "the adapter rejected the input without reporting the session".to_owned(),
                );
            }
            Ok(Answer::Pending(reason)) => {
                return Ok(Verdict::Pending(named(reason)));
            }
            Ok(Answer::Error(message)) | Err(message) => return failed(message),
        };
        if rejected != must_reject(step.expect.as_ref()) {
            return failed(if rejected {
                let item = report
                    .pointer("/test/position/item")
                    .and_then(Value::as_str);
                let place = item.map_or_default(|item| format!(" at the item {item}"));
                format!("the implementation rejected {input}{place}")
            } else {
                "the implementation accepted an input it must reject".to_owned()
            });
        }
        if let Err(problem) = compare(step.expect.as_ref(), &report, &declarations, &mut captures) {
            return failed(problem);
        }
    }
    Ok(Verdict::Passed)
}

/// Checks a report against an expectation other than its `rejected` member.
fn compare(
    expect: Option<&Value>,
    report: &Value,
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
        Some(report),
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

fn absolute(directory: &Path, relative: &str) -> Result<String> {
    Ok(path::absolute(directory.join(relative))?
        .to_string_lossy()
        .into_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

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

    /// An adapter that gives the same answer to every request.
    struct Fixed(Value);

    impl Adapter for Fixed {
        fn exchange(&mut self, _: &Value) -> Result<Value> {
            Ok(self.0.clone())
        }
    }

    /// An adapter that gives prepared answers in turn and records requests.
    struct Scripted {
        answers: VecDeque<Value>,
        requests: Vec<Value>,
    }

    impl Adapter for Scripted {
        fn exchange(&mut self, request: &Value) -> Result<Value> {
            self.requests.push(request.clone());
            self.answers
                .pop_front()
                .ok_or_else(|| "no answer prepared".into())
        }
    }

    /// The answers of an implementation that runs the example correctly,
    /// presenting the choices in `order`.
    fn implementation(order: [&str; 4]) -> Scripted {
        let item = |state: &str, variables: Value| json!({ "report": { "item": { "state": state, "order": { "RESPONSE": order }, "variables": variables } } });
        Scripted {
            answers: VecDeque::from([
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
                json!({ "rejected": true, "report": { "item": { "state": "closed" } } }),
            ]),
            requests: Vec::new(),
        }
    }

    /// qti/conformance-suite#Fixture the implementation declines
    #[test]
    fn a_fixture_the_adapter_answers_as_pending_is_pending() {
        let example = Example::new();
        let mut adapter = Fixed(json!({ "pending": "choice interactions are not supported" }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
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
    fn an_input_the_adapter_answers_as_pending_ends_the_fixture_as_pending() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers[2] = json!({ "pending": "responses are not supported" });
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Pending(
                "step 1, at 2026-01-05T09:00:20Z: responses are not supported".to_owned()
            )
        );
        assert!(!report.passes());
        assert_eq!(
            adapter.requests.len(),
            3,
            "no step follows the pending input"
        );
    }

    #[test]
    fn fixed_state_that_differs_from_the_expectation_fails() {
        let example = Example::new();
        let mut adapter = Fixed(json!({ "report": { "item": {
            "state": "initial",
            "order": { "RESPONSE": ["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"] },
            "variables": { "completionStatus": { "base": { "identifier": "not_attempted" } } },
        }}}));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 0, at 2026-01-05T09:00:05Z: item.state: expected \"interacting\", reported \"initial\"".to_owned()
            )
        );
        assert!(!report.passes());
    }

    /// An adapter of an implementation that runs choice items as
    /// `implementation` does and declines the fixtures of templated items.
    struct DecliningTemplates {
        implementation: Scripted,
        templated: bool,
    }

    impl Adapter for DecliningTemplates {
        fn exchange(&mut self, request: &Value) -> Result<Value> {
            if let Some(open) = request.get("open") {
                self.templated = open["fixture"] == "runtime/example/templated";
            }
            if self.templated {
                Ok(json!({ "pending": "templates are not supported" }))
            } else {
                self.implementation.exchange(request)
            }
        }
    }

    /// qti/conformance-suite#Another implementation runs the suite
    #[test]
    fn another_implementation_passes_the_choice_fixture_and_declines_the_templated_one() {
        let templated_item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="templated" title="Templated" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-template-declaration identifier="SUMMAND" cardinality="single" base-type="integer"/>
  <qti-template-processing>
    <qti-set-template-value identifier="SUMMAND">
      <qti-random-integer min="1" max="9"/>
    </qti-set-template-value>
  </qti-template-processing>
  <qti-item-body>
    <p>What is <qti-printed-variable identifier="SUMMAND"/> + 1? <qti-text-entry-interaction response-identifier="RESPONSE"/></p>
  </qti-item-body>
</qti-assessment-item>"#;
        let mut example = Example::with(test_material::example(), &[("item.xml", &item())]);
        example
            .directory
            .write("templated/item.xml", templated_item);
        let mut templated = test_material::fixture(json!({
            "title": "A templated item draws its summand",
            "features": ["I-3", "I-5", "Q-20"],
            "subject": { "item": "item.xml" },
            "session": { "at": "2026-01-05T09:00:00Z", "seed": 7 },
            "steps": [{ "at": "2026-01-05T09:00:05Z", "input": { "type": "begin" } }],
        }));
        templated.id = FixtureId::new("runtime/example/templated");
        templated.directory = example.directory().join("templated");
        example.fixtures.push(templated);
        let mut adapter = DecliningTemplates {
            implementation: implementation(["ChoiceC", "ChoiceA", "ChoiceB", "ChoiceD"]),
            templated: false,
        };
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(report.verdicts.len(), 2);
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        assert_eq!(
            report.verdicts[1].verdict,
            Verdict::Pending("templates are not supported".to_owned())
        );
        assert!(!report.passes());
    }

    /// qti/conformance-suite#Shuffled choices
    #[test]
    fn implementations_that_shuffle_differently_both_pass() {
        let example = Example::new();
        for order in [
            ["ChoiceC", "ChoiceA", "ChoiceB", "ChoiceD"],
            ["ChoiceB", "ChoiceC", "ChoiceA", "ChoiceD"],
        ] {
            let mut adapter = implementation(order);
            let report = run(&example.fixtures, &mut adapter).expect("the run completes");
            assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{order:?}");
        }
        let mut moved = implementation(["ChoiceD", "ChoiceA", "ChoiceB", "ChoiceC"]);
        let report = run(&example.fixtures, &mut moved).expect("the run completes");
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
            "subject": { "item": "item.xml" },
            "session": {
                "at": "2026-01-05T09:00:00Z",
                "seed": 3,
                "expect": { "item": { "order": { "RESPONSE": {
                    "$permutationOf": ["ChoiceA", "ChoiceB", "ChoiceC"],
                } } } },
            },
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
            let presented = json!({ "report": { "item": { "order": { "RESPONSE": order } } } });
            let mut adapter = Scripted {
                answers: VecDeque::from(vec![presented; 3]),
                requests: Vec::new(),
            };
            let report = run(&example.fixtures, &mut adapter).expect("the run completes");
            assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
            assert_eq!(
                adapter.requests[2],
                json!({
                    "input": { "type": "respond", "responses": { "RESPONSE": { "base": { "identifier": order[0] } } } },
                    "at": "2026-01-05T09:00:10Z",
                })
            );
        }
    }

    #[test]
    fn requests_follow_the_protocol() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            adapter.requests[0],
            json!({ "open": {
                "fixture": "runtime/example",
                "subject": { "item": example.directory().join("item.xml") },
                "session": { "at": "2026-01-05T09:00:00Z", "seed": 7 },
            }})
        );
        assert_eq!(
            adapter.requests[1],
            json!({ "input": { "type": "begin" }, "at": "2026-01-05T09:00:05Z" })
        );
        assert_eq!(adapter.requests.len(), 5);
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
        document["subject"] = json!({ "test": "test.xml" });
        document["session"]["expect"] = json!({ "test": { "items": { "I1": { "variables": {
            "TALLY": { "list": { "integer": [3, 1, 3] } },
            "PODIUM": { "list": { "identifier": ["gold", "silver"] } },
        }}}}});
        document["steps"] = json!([{ "at": "2026-01-05T09:00:05Z", "input": { "type": "begin" } }]);
        Example::with(document, &[("test.xml", test), ("item.xml", item)])
    }

    /// An adapter that reports `I1` holding `tally` and `podium`.
    fn holding(tally: &[i64], podium: &[&str]) -> Fixed {
        Fixed(
            json!({ "report": { "test": { "items": { "I1": { "variables": {
                "TALLY": { "list": { "integer": tally } },
                "PODIUM": { "list": { "identifier": podium } },
            }}}}}}),
        )
    }

    #[test]
    fn a_value_of_multiple_cardinality_matches_in_any_order() {
        let example = containers();
        let mut adapter = holding(&[1, 3, 3], &["gold", "silver"]);
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        let mut adapter = holding(&[1, 1, 3], &["gold", "silver"]);
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(r#"session: test.items.I1.variables.TALLY: expected {"list":{"integer":[3,1,3]}}, reported {"list":{"integer":[1,1,3]}}"#.to_owned())
        );
    }

    #[test]
    fn a_value_of_ordered_cardinality_matches_in_order() {
        let example = containers();
        let mut adapter = holding(&[3, 1, 3], &["silver", "gold"]);
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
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
        let mut adapter = Fixed(json!({ "rejected": true }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        let mut adapter = Fixed(json!({ "pending": "tests are not supported" }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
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
        let mut adapter = Fixed(json!({ "rejected": true }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
    }

    #[test]
    fn a_reason_holding_a_line_break_fails_the_fixture() {
        let example = Example::new();
        let mut adapter = Fixed(json!({ "pending": "boom\nruntime/other: passed" }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                r#"session: the adapter's reason "boom\nruntime/other: passed" holds a control character, which its line of the report cannot"#
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_session_created_where_it_must_be_rejected_fails() {
        let example = rejected_creation();
        let mut adapter = Fixed(json!({ "report": { "item": { "state": "initial" } } }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "session: the implementation created a session it must reject".to_owned()
            )
        );
    }

    #[test]
    fn a_rejected_session_fails_a_fixture_that_expects_a_session() {
        let example = Example::new();
        let mut adapter = Fixed(json!({ "rejected": true }));
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed("session: the implementation rejected the session".to_owned())
        );
    }

    #[test]
    fn the_document_of_a_reevaluation_is_sent_by_its_absolute_path() {
        let mut document = test_material::example();
        document["steps"][3] = json!({
            "at": "2026-01-05T09:00:30Z",
            "input": { "type": "reevaluate", "document": "item-v2.xml" },
        });
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers[4] = json!({ "report": { "item": { "state": "closed" } } });
        let example = Example::with(document, &[("item.xml", &item())]);
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(report.verdicts[0].verdict, Verdict::Passed, "{report}");
        assert_eq!(
            adapter.requests[4],
            json!({
                "input": { "type": "reevaluate", "document": example.directory().join("item-v2.xml") },
                "at": "2026-01-05T09:00:30Z",
            })
        );
    }

    #[test]
    fn a_rejected_member_that_is_not_a_boolean_fails() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers[4] =
            json!({ "rejected": "yes", "report": { "item": { "state": "closed" } } });
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 3, at 2026-01-05T09:00:30Z: the adapter's answer has rejected \"yes\", which is not a boolean"
                    .to_owned()
            )
        );
    }

    #[test]
    fn accepting_an_input_that_must_be_rejected_fails() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers[4] = json!({ "report": { "item": { "state": "closed" } } });
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 3, at 2026-01-05T09:00:30Z: the implementation accepted an input it must reject"
                    .to_owned()
            )
        );
    }

    #[test]
    fn an_input_rejected_against_the_expectation_is_named_with_its_item() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers[1] =
            json!({ "rejected": true, "report": { "test": { "position": { "item": "I1[2]" } } } });
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "step 0, at 2026-01-05T09:00:05Z: the implementation rejected {\"type\":\"begin\"} at the item I1[2]"
                    .to_owned()
            )
        );
    }

    /// qti/conformance-suite#Adapter that ends
    #[test]
    fn an_adapter_that_ends_names_the_fixture_and_the_step() {
        let example = Example::new();
        let mut adapter = implementation(["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"]);
        adapter.answers.truncate(2);
        let error = run(&example.fixtures, &mut adapter)
            .err()
            .map(|error| error.to_string());
        assert_eq!(
            error.as_deref(),
            Some("runtime/example: step 1, at 2026-01-05T09:00:20Z: no answer prepared")
        );
    }

    #[test]
    fn process_adapter_with_fixed_state_runs_through_the_protocol() {
        let example = Example::new();
        let fixed = r#"{"report":{"item":{"state":"initial"}}}"#;
        let script = format!("while IFS= read -r line; do echo '{fixed}'; done");
        let mut adapter = adapter::Process::spawn(
            &["sh".to_owned(), "-c".to_owned(), script],
            adapter::DEADLINE,
        )
        .expect("the shell starts");
        let report = run(&example.fixtures, &mut adapter).expect("the run completes");
        assert_eq!(
            report.verdicts[0].verdict,
            Verdict::Failed(
                "session: item.order: expected {\"RESPONSE\":{\"$capture\":\"order\",\"$fixed\":[\"ChoiceD\"],\"$permutationOf\":[\"ChoiceA\",\"ChoiceB\",\"ChoiceC\",\"ChoiceD\"]}}, but it was not reported".to_owned()
            )
        );
    }

    #[test]
    fn the_empty_state_adapter_fails_every_runtime_fixture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixtures =
            crate::fixtures::discover(&root.join(crate::FIXTURES)).expect("the fixtures are read");
        let adapter_script = root.join("conformance/empty-state-adapter.sh");
        let mut adapter = adapter::Process::spawn(
            &[adapter_script.to_string_lossy().into_owned()],
            adapter::DEADLINE,
        )
        .expect("the adapter starts");
        let report = run(&fixtures, &mut adapter).expect("the run completes");
        let runtime = fixtures
            .iter()
            .filter(|fixture| fixture.id.kind() == "runtime")
            .count();
        assert_eq!(report.verdicts.len(), runtime);
        let not_failed_by_its_state: Vec<&FixtureId> = report
            .verdicts
            .iter()
            .filter(|fixture| match &fixture.verdict {
                Verdict::Failed(reason) => {
                    reason.contains(" item: expected") || reason.contains(" test: expected")
                }
                _ => true,
            })
            .map(|fixture| &fixture.id)
            .collect();
        assert_eq!(not_failed_by_its_state, Vec::<&FixtureId>::new());
    }
}
