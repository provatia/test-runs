//! The section configuration of the test CAT engine, in a format of its own:
//! the CAT 1.0 REST binding, section 6.1, leaves the `sectionConfiguration`
//! of Create Section to each engine.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The configuration of an adaptive section on the test CAT engine, which a
/// test packages as the file its `qti-adaptive-settings-ref` names: the item
/// pool Get Section reports, the stages the engine answers with in order,
/// and the outcome variables each Submit Results answer reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionSettings {
    /// The identifiers of the items of the pool, as Get Section reports them.
    pub pool: Vec<String>,
    /// The identifiers of the items of each stage: the first answers Create
    /// Session, and each later one a Submit Results; a Submit Results after
    /// the last ends the session.
    pub stages: Vec<Vec<String>>,
    /// The outcome variables, each in the JSON form of the binding's
    /// `OutcomeVariable` (section 5.3.6), that the test result of each
    /// Submit Results answer reports; none when empty.
    #[serde(default)]
    pub outcomes: Vec<Value>,
    /// The outcome variables, in the same form, that the item results of
    /// each Submit Results answer report, by the identifier of the item;
    /// none when empty.
    #[serde(default)]
    pub item_outcomes: BTreeMap<String, Vec<Value>>,
    /// Whether the engine holds its answer to each Create Session and
    /// Submit Results of the section until a release lets it go, as an
    /// engine still selecting the stage would; false when absent.
    #[serde(default)]
    pub held: bool,
}

impl SectionSettings {
    /// The settings as the file a test packages: a JSON document.
    ///
    /// # Panics
    ///
    /// Panics if an outcome variable cannot be written, which a JSON value
    /// always can.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("settings of JSON values are written")
    }
}
