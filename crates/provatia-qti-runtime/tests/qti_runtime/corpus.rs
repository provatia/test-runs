//! The committed corpus of saved test sessions: the sessions the steps of
//! some runtime fixtures leave halfway and at their end, saved in a version
//! of the saved form, which every later build restores to the recorded
//! form. Together they hold every field of the form and every kind of value
//! it writes, but for those no fixture's test session holds, whose form
//! `saved.rs` states; a change that adds one adds the file of a fixture whose
//! session holds it: `PROVATIA_WRITE_CORPUS=<fixture>` replays the steps of
//! the fixture with the interpreter the conformance adapter uses, and
//! writes its file where the corpus has none.

use std::path::{Path, PathBuf};

use provatia_qti::Identifier;
use provatia_qti_runtime::{Restored, SavedItem, SavedTestSession, TestContent, TestSession};
use provatia_runtime_adapter::{
    Applied, OpenError, OpenSession, apply, open, parse_timestamp, version,
};
use serde_json::{Value as Json, json};

/// The directory of the runtime fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/fixtures/runtime")
}

/// The directory of the corpus of the first version of the saved form.
fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/qti_runtime/corpus/version_1")
}

/// The description of the fixture `fixture`, such as `submission/individual`.
fn described(fixture: &str) -> Json {
    let path = fixtures().join(fixture).join("fixture.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).expect("the fixture is JSON")
}

/// The session the fixture `fixture`, described by `described`, opens, as
/// the conformance runner asks the adapter to open it.
fn opened(fixture: &str, described: &Json) -> (TestContent, TestSession) {
    let subject: serde_json::Map<String, Json> = described["subject"]
        .as_object()
        .expect("a fixture has a subject")
        .iter()
        .map(|(kind, document)| {
            let document = document.as_str().expect("the subject names documents");
            let path = fixtures().join(fixture).join(document);
            (kind.clone(), json!(path.to_string_lossy()))
        })
        .collect();
    let request = json!({ "subject": subject, "session": described["session"] });
    match open(&request) {
        Ok((OpenSession::Test { content, session }, _)) => (*content, *session),
        Ok((OpenSession::Item { .. }, _)) => panic!("{fixture} opens an item session"),
        Err(OpenError::Rejected) => panic!("{fixture} is rejected"),
        Err(OpenError::Pending(reason) | OpenError::Error(reason)) => {
            panic!("{fixture} does not open: {reason}")
        }
    }
}

/// The saved sessions the steps of the fixture `fixture`, described by
/// `described`, leave halfway and at their end, each with the number of
/// steps applied and the versions of items it was re-evaluated against, by
/// item reference, as documents of the fixture; a step the interpreter
/// cannot apply fails.
fn replayed(fixture: &str, described: &Json) -> Vec<Json> {
    let (content, session) = opened(fixture, described);
    let mut running = OpenSession::Test {
        content: Box::new(content),
        session: Box::new(session),
    };
    let steps = described["steps"].as_array().cloned().unwrap_or_default();
    let halfway = steps.len() / 2;
    let mut states = Vec::new();
    let mut versions = serde_json::Map::new();
    for (applied, step) in steps.iter().enumerate() {
        if applied == halfway {
            states.push(state(applied, &running, &versions));
        }
        let at = step["at"]
            .as_str()
            .and_then(parse_timestamp)
            .unwrap_or_else(|| panic!("{fixture}: step {applied} has no time"));
        // As the conformance runner does, a document an input names is
        // given by its path.
        let mut input = step["input"].clone();
        if let Some(Json::String(document)) = input.get_mut("document") {
            *document = fixtures()
                .join(fixture)
                .join(&*document)
                .to_string_lossy()
                .into_owned();
        }
        match apply(&mut running, &input, at) {
            Ok(Applied::Accepted) if step["input"]["type"] == "reevaluate" => {
                let reference = step["input"]["item"].as_str().unwrap_or_default();
                versions.insert(reference.to_owned(), step["input"]["document"].clone());
            }
            Ok(Applied::Accepted | Applied::Rejected) => {}
            Ok(Applied::Pending(reason)) | Err(reason) => {
                panic!("{fixture}: step {applied} is not applied: {reason}")
            }
        }
    }
    if halfway < steps.len() || steps.is_empty() {
        states.push(state(steps.len(), &running, &versions));
    }
    states
}

/// The saved form of the test session of `running` after `steps` steps,
/// with the versions of items its content carries, as the corpus records
/// it.
fn state(steps: usize, running: &OpenSession, versions: &serde_json::Map<String, Json>) -> Json {
    let OpenSession::Test { session, .. } = running else {
        panic!("the fixture runs a test session")
    };
    json!({ "steps": steps, "versions": versions, "saved": to_json(&session.save()) })
}

/// `content`, the content of the fixture `fixture`, carrying the versions
/// of items a state records.
fn carrying(fixture: &str, content: &TestContent, state: &Json) -> TestContent {
    let mut carrying = content.clone();
    for (reference, document) in state["versions"].as_object().into_iter().flatten() {
        let path = fixtures()
            .join(fixture)
            .join(document.as_str().unwrap_or_default());
        let item = version(&path.to_string_lossy())
            .unwrap_or_else(|_| panic!("{fixture}: {} reads", path.display()));
        let reference: Identifier = reference.parse().expect("a version names a reference");
        carrying = carrying
            .with_item_version(&reference, item)
            .unwrap_or_else(|error| panic!("{fixture}: {error}"));
    }
    carrying
}

/// The saved form of `saved` as JSON, the corpus's form of it.
fn to_json(saved: &SavedTestSession) -> Json {
    let items: serde_json::Map<String, Json> = saved
        .items
        .iter()
        .map(|(position, item)| {
            (
                position.to_string(),
                json!({
                    "reference": item.reference.as_str(),
                    "instance": item.instance,
                    "session": item.session,
                }),
            )
        })
        .collect();
    json!({ "test": saved.test, "items": items })
}

/// The saved session `json` holds, in the corpus's form.
fn from_json(json: &Json) -> SavedTestSession {
    let items = json["items"]
        .as_object()
        .expect("a saved session holds its items")
        .iter()
        .map(|(position, item)| {
            let position: usize = position.parse().expect("an item is saved at a position");
            let reference: Identifier = item["reference"]
                .as_str()
                .and_then(|reference| reference.parse().ok())
                .expect("an item names its reference");
            let saved = SavedItem {
                reference,
                instance: item["instance"].clone(),
                session: (!item["session"].is_null()).then(|| item["session"].clone()),
            };
            (position, saved)
        })
        .collect();
    SavedTestSession {
        test: json["test"].clone(),
        items,
    }
}

/// Writes the file of the fixture `fixture`, which the corpus lacks.
fn write(fixture: &str) {
    let path = corpus().join(format!("{}.json", fixture.replace('/', "--")));
    assert!(!path.exists(), "a file of the corpus never changes");
    let text = serde_json::to_string_pretty(&json!({
        "fixture": fixture,
        "states": replayed(fixture, &described(fixture)),
    }))
    .expect("the corpus is JSON");
    std::fs::write(&path, text + "\n").expect("the corpus is written");
}

/// qti/test-processing#Restore after an upgrade
#[test]
fn every_build_restores_the_committed_corpus_to_its_recorded_forms() {
    if let Ok(fixture) = std::env::var("PROVATIA_WRITE_CORPUS") {
        write(&fixture);
    }
    let files = std::fs::read_dir(corpus()).expect("the corpus is listed");
    for file in files.flatten() {
        let text = std::fs::read_to_string(file.path()).expect("a file of the corpus is read");
        let committed: Json = serde_json::from_str(&text).expect("the corpus is JSON");
        let fixture = committed["fixture"]
            .as_str()
            .expect("a file names its fixture");
        let (content, _) = opened(fixture, &described(fixture));
        let states = committed["states"]
            .as_array()
            .expect("a file holds its states");
        assert!(!states.is_empty(), "{fixture}");
        for state in states {
            let restored = TestSession::restore(
                &carrying(fixture, &content, state),
                &from_json(&state["saved"]),
                Restored::All,
            )
            .unwrap_or_else(|error| panic!("{fixture}: {error}"));
            assert_eq!(
                to_json(&restored.save()),
                state["saved"],
                "{fixture}: the restored session saves otherwise"
            );
        }
    }
}
