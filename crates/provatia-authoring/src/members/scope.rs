//! What a question or a passage names once: the parts of a question and the
//! places in its texts, each of which may name a variable of the item, and
//! the files that its texts play.

use std::collections::HashSet;

use provatia_qti::Identifier;

use crate::questions::texts::Text;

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

/// What the texts read so far name.
#[derive(Debug, Default)]
pub(super) struct Scope {
    /// The parts and the places.
    names: HashSet<Identifier>,
    /// The files of the sounds.
    pub(super) sounds: Vec<String>,
    /// The files of the videos.
    pub(super) videos: Vec<String>,
}

impl Scope {
    /// Adds `name`, unless something of the item has it.
    pub(super) fn add(&mut self, name: Identifier) -> Result<Identifier, String> {
        let is_reserved = RESERVED.contains(&name.as_str()) || name.as_str().starts_with(PLAYS);
        if is_reserved || !self.names.insert(name.clone()) {
            return Err(format!("must not be {name}, which names something else"));
        }
        Ok(name)
    }

    /// Adds the files that `text` plays, unless one of them is played before.
    pub(super) fn play(&mut self, text: Text) -> Result<Text, String> {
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
