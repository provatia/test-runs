//! What a question or a passage names once: the variables of its item, the
//! elements of its texts, and the files that these play.

use std::collections::HashSet;

use provatia_qti::Identifier;

use crate::questions::texts::{Line, Text};

/// The variables that every item has.
const BUILT_IN: [&str; 3] = ["completionStatus", "duration", "numAttempts"];

/// The variables by which a question is scored and explained.
const OUTCOMES: [&str; 2] = ["SCORE", "FEEDBACK"];

/// The response to a question that is no text with gaps and has no parts.
const RESPONSE: &str = "RESPONSE";

/// What the names begin with that count how often a sound was played.
const PLAYS: &str = "PLAYS";

/// What the members read so far name.
#[derive(Debug, Default)]
pub(super) struct Scope {
    /// The variables: the parts, and the gaps that have a response each.
    variables: HashSet<Identifier>,
    /// What a response holds, such as an option, which two parts may name
    /// alike.
    choices: HashSet<Identifier>,
    /// The elements of the texts, by their `id`, and the help.
    elements: HashSet<String>,
    /// The files of the sounds.
    pub(super) sounds: Vec<String>,
    /// The files of the videos.
    pub(super) videos: Vec<String>,
}

impl Scope {
    /// Adds the variable `name`, unless something of the item has the name.
    pub(super) fn variable(&mut self, name: Identifier) -> Result<Identifier, String> {
        let is_taken = is_own(&name)
            || BUILT_IN.contains(&name.as_str())
            || self.choices.contains(&name)
            || self.elements.contains(name.as_str());
        if is_taken || !self.variables.insert(name.clone()) {
            return Err(taken(&name));
        }
        Ok(name)
    }

    /// Adds the choice `name`, unless a variable has the name.
    pub(super) fn choice(&mut self, name: Identifier) -> Result<Identifier, String> {
        if is_own(&name) || name.as_str() == RESPONSE || self.variables.contains(&name) {
            return Err(taken(&name));
        }
        self.choices.insert(name.clone());
        Ok(name)
    }

    /// Adds the element `id`, unless a variable or another element has it.
    pub(super) fn element(&mut self, id: &str) -> Result<(), String> {
        let is_variable = self.variables.iter().any(|name| name.as_str() == id);
        if is_variable || !self.elements.insert(id.to_owned()) {
            return Err(format!(
                "must not hold the id {id}, which names something else"
            ));
        }
        Ok(())
    }

    /// Takes out the element `id`, which marks a gap or a word.
    pub(super) fn release(&mut self, id: &str) {
        self.elements.remove(id);
    }

    /// Adds the elements of `line`.
    pub(super) fn line(&mut self, line: Line) -> Result<Line, String> {
        line.ids().try_for_each(|id| self.element(id))?;
        Ok(line)
    }

    /// Adds the elements of `text` and the files that it plays, unless one of
    /// them is played before.
    pub(super) fn text(&mut self, text: Text) -> Result<Text, String> {
        text.ids().try_for_each(|id| self.element(id))?;
        for (media, files) in [("audio", &mut self.sounds), ("video", &mut self.videos)] {
            for file in text.played(media) {
                if files.iter().any(|played| played == file) {
                    return Err(format!("must hold the {media} {file} once"));
                }
                files.push(file.to_owned());
            }
        }
        Ok(text)
    }
}

/// Whether a question gives a variable of its own the name `name`.
fn is_own(name: &Identifier) -> bool {
    OUTCOMES.contains(&name.as_str()) || name.as_str().starts_with(PLAYS)
}

/// Why `name` is refused.
fn taken(name: &Identifier) -> String {
    format!("must not be {name}, which names something else")
}
