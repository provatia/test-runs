//! Test material: the conformance README, whose Public sources table the
//! provenance check is written against, a sample runtime fixture the format
//! checks and the runner's tests are built from, and the directories the
//! tests write their files in.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use crate::fixtures::{Fixture, FixtureId};

pub(crate) const README: &str = include_str!("../../../conformance/README.md");

/// A directory of its own under the system's temporary directory, removed
/// when the value is dropped.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let directory = std::env::temp_dir().join(format!(
            "provatia-conformance-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).expect("the directory is created");
        Scratch(directory)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `text` to the file at `relative`, creating the directories
    /// that lead to it.
    pub(crate) fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the directory is created");
        }
        fs::write(&path, text).expect("the file is written");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory left behind holds only a test's files, so nothing is
        // lost when its removal fails.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A sample runtime fixture, written as a fixture file would be: a shuffled
/// choice item whose last choice is fixed, scored with `match_correct`.
pub(crate) fn example() -> Value {
    serde_json::json!(
    {
      "title": "A correct response to a shuffled choice interaction scores 1 under match_correct",
      "features": ["Q-2", "I-9b"],
      "sources": [
        {
          "document": "QTI 3.0.1 information model",
          "section": "5.30 ChoiceInteraction Class Description"
        }
      ],
      "scenarios": ["qti/item-processing#match_correct"],
      "subject": { "item": "item.xml" },
      "session": {
        "at": "2026-01-05T09:00:00Z",
        "seed": 7,
        "expect": {
          "item": {
            "state": "initial",
            "order": {
              "RESPONSE": {
                "$permutationOf": ["ChoiceA", "ChoiceB", "ChoiceC", "ChoiceD"],
                "$fixed": ["ChoiceD"],
                "$capture": "order"
              }
            },
            "variables": {
              "completionStatus": { "base": { "identifier": "not_attempted" } }
            }
          }
        }
      },
      "steps": [
        {
          "at": "2026-01-05T09:00:05Z",
          "input": { "type": "begin" },
          "expect": {
            "item": {
              "state": "interacting",
              "variables": {
                "numAttempts": { "base": { "integer": 1 } },
                "completionStatus": { "base": { "identifier": "unknown" } }
              }
            }
          }
        },
        {
          "at": "2026-01-05T09:00:20Z",
          "input": {
            "type": "respond",
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }
          }
        },
        {
          "at": "2026-01-05T09:00:25Z",
          "input": { "type": "submit" },
          "expect": {
            "item": {
              "variables": {
                "SCORE": { "base": { "float": 1 } },
                "duration": { "base": { "duration": "PT20S" } }
              },
              "order": { "RESPONSE": { "$captured": "order" } }
            }
          }
        },
        {
          "at": "2026-01-05T09:00:30Z",
          "input": {
            "type": "respond",
            "responses": { "RESPONSE": { "base": { "identifier": "ChoiceE" } } }
          },
          "expect": { "rejected": true }
        }
      ]
    }
    )
}

/// The fixture `runtime/example` in the directory
/// `/fixtures/runtime/example`, holding `document`.
pub(crate) fn fixture(document: Value) -> Fixture {
    Fixture {
        id: FixtureId::new("runtime/example"),
        directory: PathBuf::from("/fixtures/runtime/example"),
        document,
    }
}
