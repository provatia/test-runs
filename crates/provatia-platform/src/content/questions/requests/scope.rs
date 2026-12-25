//! The names of an item that a question gives beside those of its answers:
//! its parts and the places in its texts.

use std::collections::HashSet;

use provatia_qti::Identifier;

/// The names an item gives its variables itself.
const RESERVED: [&str; 5] = [
    "SCORE",
    "FEEDBACK",
    "completionStatus",
    "duration",
    "numAttempts",
];

/// What the names begin with that count how often a sound was played.
const PLAYS: &str = "PLAYS";

/// The names of the parts of a question and of the places in its texts, each
/// of which may name a variable of the item.
#[derive(Debug, Default)]
pub(super) struct Scope(HashSet<Identifier>);

impl Scope {
    /// Adds `name`, unless something of the item has it.
    pub(super) fn add(&mut self, name: Identifier) -> Result<Identifier, String> {
        let is_reserved = RESERVED.contains(&name.as_str()) || name.as_str().starts_with(PLAYS);
        if is_reserved || !self.0.insert(name.clone()) {
            return Err(format!("must not be {name}, which names something else"));
        }
        Ok(name)
    }
}
