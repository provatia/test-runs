//! The sounds of a text, and what a request states of each.

use std::collections::HashSet;

use provatia_api::{Members, member};
use serde_json::Value;

use super::silent_text;
use crate::api::problem::ApiError;
use crate::content::questions::documents::sounds::{MAX_PLAYS, PlayedSound, Sound};
use crate::content::questions::documents::texts::Text;

/// What `members` state of the sounds of `texts`, those of a question, unless
/// one of these is at fault.
pub(super) fn of_question(
    members: &mut Members<ApiError>,
    texts: Option<&[&Text]>,
) -> Vec<PlayedSound> {
    each(members, texts, |entry, sound| {
        let plays = entry.optional("plays", |value| {
            let plays = member::integer_within(value, 1..=i32::from(MAX_PLAYS))?;
            Ok(u8::try_from(plays).expect("a number of plays is at most 10"))
        });
        let starts_by_itself = entry.optional("starts_by_itself", member::boolean);
        let repeats_by_itself = entry.optional("repeats_by_itself", member::boolean);
        PlayedSound {
            sound,
            plays,
            starts_by_itself: starts_by_itself.unwrap_or_default(),
            repeats_by_itself: repeats_by_itself.unwrap_or_default(),
        }
    })
}

/// What `members` state of the sounds of `texts`, those of a passage, unless
/// one of these is at fault.
pub(super) fn of_passage(members: &mut Members<ApiError>, texts: Option<&[&Text]>) -> Vec<Sound> {
    each(members, texts, |_, sound| sound)
}

/// What `read` makes of each entry of the member `sounds` and the sound it
/// states, one for each sound of `texts`, unless one of these is at fault.
fn each<T>(
    members: &mut Members<ApiError>,
    texts: Option<&[&Text]>,
    mut read: impl FnMut(&mut Members<ApiError>, Sound) -> T,
) -> Vec<T> {
    let mut files: Vec<&str> = Vec::new();
    for file in texts.into_iter().flatten().flat_map(|text| text.sounds()) {
        match file {
            None => members.fault("text", "must name the file of each audio in its src"),
            Some(file) if files.contains(&file) => {
                members.fault("text", &format!("must hold the sound {file} once"));
            }
            Some(file) => files.push(file),
        }
    }
    let mut described = HashSet::new();
    let mut is_known = |value: &Value| {
        let file = member::string(value)?;
        // A text at fault is named itself, and may hold the sound.
        if texts.is_some() && !files.contains(&file.as_str()) {
            return Err("must be the src of an audio of the text".to_owned());
        }
        if !described.insert(file.clone()) {
            return Err("must not be that of another entry".to_owned());
        }
        Ok(file)
    };
    let entries = members.optional_each("sounds", .., |entry| {
        let file = entry.required("file", &mut is_known);
        let mut is_silent = true;
        let transcript = entry.optional("transcript", |value| {
            is_silent = false;
            silent_text(value)
        });
        let tests_listening = entry
            .optional("tests_listening", member::boolean)
            .unwrap_or_default();
        if !is_silent && tests_listening {
            entry.fault("tests_listening", "must not be true beside a transcript");
        } else if is_silent && !tests_listening {
            entry.fault("transcript", "is required, unless tests_listening is true");
        }
        let sound = Sound {
            file: file.unwrap_or_default(),
            transcript,
            tests_listening,
        };
        Some(read(entry, sound))
    });
    for file in files {
        if !described.contains(file) {
            members.fault(
                "sounds",
                &format!("must state a transcript of {file}, or that it tests listening"),
            );
        }
    }
    entries.unwrap_or_default()
}
