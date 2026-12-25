//! What the tests share: a testing programme that every check passes, what
//! the writer writes of its format sheet, and temporary directories.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use provatia_qti::{Cardinality, binding};
use provatia_runtime_adapter::{OpenSession, apply, open};
use serde_json::{Value, json};

use crate::format_sheet::FormatSheet;
use crate::package::files;
use crate::sheets::{Programme, Schemas};

/// The schemas of `programmes/schemas`.
pub(crate) fn schemas() -> Schemas {
    Schemas::new(
        include_str!("../../../programmes/schemas/format-sheet.schema.json"),
        include_str!("../../../programmes/schemas/journey-sheet.schema.json"),
        include_str!("../../../programmes/schemas/demands.schema.json"),
        include_str!("../../../programmes/schemas/verdicts.schema.json"),
        include_str!("../../../programmes/schemas/sheet-definitions.schema.json"),
    )
    .expect("the schemas compile")
}

/// A citation of the document `document`, as a value's `cites`.
pub(crate) fn citation(document: &str) -> Value {
    json!([{ "document": document, "at": "p. 1" }])
}

/// A testing programme of two parts, with a journey sheet of one
/// statement and a verdict on each demand they name, that every check
/// passes.
pub(crate) fn programme() -> Programme {
    let part = |identifier: &str, seconds: u32| {
        json!({
            "identifier": identifier,
            "title": identifier,
            "timeLimit": {
                "seconds": seconds,
                "cites": citation("HB"),
                "demands": ["time-limit-of-a-part"],
            },
            "sections": [{
                "identifier": format!("{identifier}1"),
                "title": identifier,
                "questions": { "count": 50, "cites": citation("HB"), "demands": [] },
                "questionKinds": [{
                    "interaction": "choice",
                    "choices": 4,
                    "cites": citation("HB"),
                    "demands": [],
                }],
                "scoring": {
                    "correct": 1,
                    "incorrect": 0,
                    "unanswered": 0,
                    "cites": citation("HB"),
                    "demands": [],
                },
                "maximum": { "points": 50, "cites": citation("HB"), "demands": [] },
            }],
        })
    };
    Programme {
        name: "toefl-itp".to_owned(),
        format: json!({
            "programme": "TOEFL ITP",
            "owners": [{ "name": "ETS", "hosts": ["ets.org"] }],
            "documents": {
                "HB": {
                    "title": "Handbook",
                    "address": "https://www.ets.org/handbook.pdf",
                    "read": "2026-12-18",
                },
            },
            "edition": { "edition": "2026", "cites": citation("HB"), "demands": [] },
            "total": {
                "rule": "sum",
                "maximum": 100,
                "cites": citation("HB"),
                "demands": [],
            },
            "parts": [part("listening", 2550), part("reading", 3300)],
            "reported": [
                {
                    "score": "The total",
                    "read": [{ "outcome": "SCORE", "label": "Total" }],
                    "cites": citation("HB"),
                    "demands": [],
                },
            ],
            "unreported": [{
                "outcomes": ["listening1", "reading1"],
                "reason": "The owner reports the total alone.",
            }],
        }),
        journey: json!({
            "screens": [{
                "screen": "Listening",
                "statements": [{
                    "statement": "A recording starts by itself.",
                    "cites": citation("HB"),
                    "demands": ["recording-plays-once-by-itself"],
                }],
            }],
        }),
        verdicts: json!({
            "time-limit-of-a-part": { "verdict": "met", "runs": ["time-limit.json"] },
            "recording-plays-once-by-itself": {
                "verdict": "unmet",
                "runs": ["recording.json"],
                "observed": "The recording played a second time.",
            },
        }),
    }
}

/// What `programmes/templates.json` holds with a template of [`programme`]
/// for each of `parts`, the test parts it keeps, and with one mark.
pub(crate) fn template_list(parts: &[Value]) -> Value {
    let templates = parts.iter().enumerate().map(|(place, parts)| {
        json!({
            "programme": "toefl-itp",
            "id": format!("template-{place}"),
            "group": "english",
            "name": { "en": "English", "id": "Bahasa Inggris" },
            "description": { "en": "Two parts", "id": "Dua bagian" },
            "searchWords": [],
            "parts": parts,
        })
    });
    json!({
        "marks": ["TOEFL"],
        "withoutTemplate": [],
        "templates": templates.collect::<Vec<_>>(),
    })
}

/// The demands that the sheets of `programme` name.
pub(crate) fn demands() -> Value {
    json!({
        "time-limit-of-a-part": { "statement": "A part ends at its time limit." },
        "recording-plays-once-by-itself": { "statement": "A recording plays once." },
    })
}

/// Puts a page of instructions between the parts of `format`, that of
/// [`programme`], which holds its candidate for 60 seconds.
pub(crate) fn add_instructions(format: &mut Value) {
    let page = json!({
        "identifier": "before-reading",
        "title": "before reading",
        "minimumTime": { "seconds": 60, "demands": [] },
        "navigation": { "mode": "linear", "demands": [] },
        "sections": [{
            "identifier": "BEFORE_READING",
            "title": "before reading",
            "questions": { "count": 1, "demands": [] },
            "questionKinds": [{ "interaction": "instructions", "demands": [] }],
            "scoring": { "counted": false, "demands": [] },
        }],
    });
    let parts = format["parts"].as_array_mut().expect("the parts");
    parts.insert(1, page);
}

/// The error with which the writer refuses the format sheet `format`.
pub(crate) fn files_error(format: &Value) -> String {
    files(
        "toefl-itp",
        &FormatSheet::new(format).expect("the sheet is read"),
    )
    .expect_err("the writer refuses the sheet")
    .to_string()
}

/// The text of the file `path` of the package written from `format`.
pub(crate) fn written_file(format: &Value, path: &str) -> String {
    let files = files(
        "toefl-itp",
        &FormatSheet::new(format).expect("the sheet is read"),
    )
    .expect("the package is written");
    String::from_utf8(files[path].clone()).expect("text")
}

/// The `SCORE` of the item `path` of the package written from `format` for
/// each of `answers`, the values of its responses by their identifiers.
pub(crate) fn scores_of(format: &Value, path: &str, answers: &[Value]) -> Vec<f64> {
    let directory = Scratch::new();
    let item = directory.path().join("item.xml");
    fs::write(&item, written_file(format, path)).expect("the item is written");
    let request = json!({
        "subject": { "item": item.to_string_lossy() },
        "session": { "at": "2027-04-10T09:00:00+07:00", "seed": 1 },
    });
    let score = "SCORE".parse().expect("an identifier");
    let scored = answers.iter().map(|answer| {
        let (mut attempt, now) = open(&request).expect("the session opens");
        for input in [
            json!({ "type": "begin" }),
            json!({ "type": "respond", "responses": answer }),
            json!({ "type": "submit" }),
        ] {
            apply(&mut attempt, &input, now).expect("the input applies");
        }
        let OpenSession::Item { session, .. } = attempt else {
            panic!("the session of a test");
        };
        let value = session.variable(&score).expect("the item has a score");
        let value = binding::to_json(&value, Cardinality::Single);
        value["base"]["float"].as_f64().expect("a number")
    });
    scored.collect()
}

/// The response processing of an item that only shows its explanation.
pub(crate) const EXPLAINED_ALONE: &str = r#"  <qti-response-processing>
    <qti-set-outcome-value identifier="FEEDBACK">
      <qti-base-value base-type="identifier">EXPLANATION</qti-base-value>
    </qti-set-outcome-value>
  </qti-response-processing>"#;

/// A temporary directory, removed when it is dropped.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let directory = std::env::temp_dir().join(format!(
            "provatia-programmes-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).expect("the directory is created");
        Scratch(directory)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory left behind holds only a test's files, so nothing is
        // lost when its removal fails.
        let _ = fs::remove_dir_all(&self.0);
    }
}
