//! What the tests share: a testing programme that every check passes, and
//! what the writer writes of its format sheet.

use std::fs;

use provatia_qti::{Cardinality, binding};
use provatia_runtime_adapter::{OpenSession, apply, open};
use serde_json::{Map, Value, json};

use crate::Result;
use crate::cited::read;
use crate::format_sheet::FormatSheet;
use crate::package::files;
use crate::sheets::{Demand, Demands, Programme};

/// The JSON of a testing programme, which a test may change before it is
/// read.
pub(crate) struct Sheets {
    pub(crate) name: String,
    pub(crate) format: Value,
    pub(crate) journey: Value,
    pub(crate) verdicts: Value,
}

impl Sheets {
    /// The testing programme that every sheet of it gives.
    pub(crate) fn read(&self) -> Programme {
        self.programme().expect("the sheets are read")
    }

    /// The testing programme, or what is wrong with its sheets.
    pub(crate) fn programme(&self) -> Result<Programme> {
        Programme::new(&self.name, &self.format, &self.journey, &self.verdicts)
    }
}

/// The format sheet that `format` holds.
pub(crate) fn sheet(format: &Value) -> FormatSheet {
    read(format.clone()).expect("the sheet is read")
}

/// A citation of the document `document`, as a value's `cites`.
pub(crate) fn citation(document: &str) -> Value {
    json!([{ "document": document, "at": "p. 1" }])
}

/// `value` as a placeholder.
pub(crate) fn estimated(mut value: Value) -> Value {
    value["placeholder"] = json!({ "reason": "Not published.", "sought": ["HB"] });
    value
}

/// `value` with a citation, or each of a list.
pub(crate) fn cited(mut value: Value) -> Value {
    match &mut value {
        Value::Array(values) => {
            for value in values {
                value["cites"] = citation("HB");
            }
        }
        value => value["cites"] = citation("HB"),
    }
    value
}

/// A part `identifier` of one section, `<identifier>1`, of 50 questions of
/// four options.
pub(crate) fn part(identifier: &str, seconds: u32) -> Value {
    json!({
        "identifier": identifier,
        "title": identifier,
        "timeLimit": {
            "seconds": seconds,
            "cites": citation("HB"),
            "note": format!("{seconds} seconds"),
            "demands": ["time-limit-of-a-part"],
        },
        "sections": [{
            "identifier": format!("{identifier}1"),
            "title": identifier,
            "questions": cited(json!({ "count": 50 })),
            "questionKinds": cited(json!([{ "interaction": "choice", "choices": 4 }])),
            "scoring": cited(json!({ "correct": 1, "incorrect": 0, "unanswered": 0 })),
            "maximum": cited(json!({ "points": 50 })),
        }],
    })
}

/// The format sheet of [`programme`] with each value of `changes` at its JSON
/// Pointer, which adds to a list where it ends in `-`; NULL takes away what
/// stands there.
pub(crate) fn changed(changes: Value) -> Value {
    let mut format = programme().format;
    let Value::Object(changes) = changes else {
        panic!("the changes by their places");
    };
    for (place, value) in changes {
        let (holder, member) = place.rsplit_once('/').expect("a JSON Pointer");
        match format.pointer_mut(holder).expect("a place of the sheet") {
            Value::Array(list) => list.push(value),
            Value::Object(members) if value.is_null() => {
                members.remove(member);
            }
            object => object[member] = value,
        }
    }
    format
}

/// A testing programme of two parts, with a journey sheet of one
/// statement and a verdict on each demand they name, that every check
/// passes.
pub(crate) fn programme() -> Sheets {
    let day = [
        "lateness",
        "identity",
        "calculator",
        "paper",
        "notes",
        "marks",
        "devices",
        "breaks",
        "leaving",
    ];
    let unsaid = |asked: &str| (asked.to_owned(), json!({ "unsaid": ["HB"] }));
    let day: Map<String, Value> = day.map(unsaid).into_iter().collect();
    Sheets {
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
            "edition": { "edition": "2026", "cites": citation("HB") },
            "differs": ["the real test is on paper"],
            "total": {
                "rule": "sum",
                "maximum": 100,
                "cites": citation("HB"),
            },
            "parts": [part("listening", 2550), part("reading", 3300)],
            "reported": [
                {
                    "score": "The total",
                    "read": [{ "outcome": "SCORE", "label": "Total" }],
                    "cites": citation("HB"),
                },
            ],
            "unreported": [{
                "outcomes": ["listening1", "reading1"],
                "reason": "The owner reports the total alone.",
            }],
        }),
        journey: json!({
            "day": day,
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
pub(crate) fn demands() -> Demands {
    let demands = json!({
        "time-limit-of-a-part": { "statement": "A part ends at its time limit." },
        "recording-plays-once-by-itself": { "statement": "A recording plays once." },
    });
    read(demands).expect("the demands")
}

/// The demand that `demand` states.
pub(crate) fn demand(demand: Value) -> Demand {
    read(demand).expect("a demand")
}

/// Puts a page of instructions between the parts of `format`, that of
/// [`programme`], which holds its candidate for 60 seconds.
pub(crate) fn add_instructions(format: &mut Value) {
    let page = json!({
        "identifier": "before-reading",
        "title": "before reading",
        "minimumTime": { "seconds": 60, "cites": citation("HB") },
        "navigation": { "mode": "linear", "cites": citation("HB") },
        "sections": [{
            "identifier": "BEFORE_READING",
            "title": "before reading",
            "questions": { "count": 1, "cites": citation("HB") },
            "questionKinds": [{ "interaction": "instructions", "cites": citation("HB") }],
            "scoring": { "counted": false, "cites": citation("HB") },
        }],
    });
    let parts = format["parts"].as_array_mut().expect("the parts");
    parts.insert(1, page);
}

/// The error with which the writer refuses the format sheet `format`.
pub(crate) fn files_error(format: &Value) -> String {
    files("toefl-itp", &sheet(format))
        .expect_err("the writer refuses the sheet")
        .to_string()
}

/// The text of the file `path` of the package written from `format`.
pub(crate) fn written_file(format: &Value, path: &str) -> String {
    let files = files("toefl-itp", &sheet(format)).expect("the package is written");
    String::from_utf8(files[path].clone()).expect("text")
}

/// The `SCORE` of the item `document` for each of `answers`, the values of its
/// responses by their identifiers.
pub(crate) fn scores_of(document: &str, answers: &[Value]) -> Vec<f64> {
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("item.xml");
    fs::write(&path, document).expect("the item is written");
    let request = json!({
        "subject": { "item": path.to_string_lossy() },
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
