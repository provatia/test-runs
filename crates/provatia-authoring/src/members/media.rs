//! What a request states of the sounds and the videos of its texts.

use std::collections::HashMap;

use provatia_api::{Members, RequestError, member};
use provatia_qti::Language;

use super::scope::Scope;
use super::{path, silent_text, states};
use crate::questions::sounds::{MAX_PLAYS, PlayedSound, Sound};
use crate::questions::videos::{Captions, Video};

/// What each sound needs.
const TRANSCRIPT: &str = "the transcript or the tests_listening";

/// What each video needs.
const CAPTIONS: &str = "the captions or the says_nothing";

/// What `members` state of the sounds `files` of a question, which are not
/// known where a text of it is at fault.
pub(super) fn sounds_of_question<E: From<RequestError>>(
    members: &mut Members<E>,
    files: Option<&[String]>,
    scope: &mut Scope,
) -> Vec<PlayedSound> {
    each(members, "sounds", files, TRANSCRIPT, |entry, file| {
        let sound = sound(entry, file, scope);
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

/// The same of the sounds `files` of a passage.
pub(super) fn sounds_of_passage<E: From<RequestError>>(
    members: &mut Members<E>,
    files: Option<&[String]>,
    scope: &mut Scope,
) -> Vec<Sound> {
    each(members, "sounds", files, TRANSCRIPT, |entry, file| {
        sound(entry, file, scope)
    })
}

/// What `entry` states of the sound `file`.
fn sound<E: From<RequestError>>(entry: &mut Members<E>, file: String, scope: &mut Scope) -> Sound {
    let transcript = entry.optional("transcript", |value| silent_text(value, scope));
    let tests_listening = has_none(entry, "transcript", "tests_listening");
    Sound {
        file,
        transcript,
        tests_listening,
    }
}

/// What `members` state of the videos `files` of a question or a passage,
/// which are not known where a text of it is at fault.
pub(super) fn videos<E: From<RequestError>>(
    members: &mut Members<E>,
    files: Option<&[String]>,
) -> Vec<Video> {
    each(members, "videos", files, CAPTIONS, |entry, file| {
        let captions = entry.optional_object("captions", |captions| {
            let file = captions.required("file", path);
            let language = captions.required("language", member::parsed::<Language>);
            Some(Captions {
                file: file?,
                language: language?,
            })
        });
        let says_nothing = has_none(entry, "captions", "says_nothing");
        Video {
            file,
            captions,
            says_nothing,
        }
    })
}

/// Whether `entry` states by `none` that it has no `name`, refused where it
/// states both or neither.
fn has_none<E: From<RequestError>>(
    entry: &mut Members<E>,
    name: &'static str,
    none: &'static str,
) -> bool {
    let has_none = entry.optional(none, member::boolean);
    let is_known = has_none.is_some() || !states(entry, none);
    let has_none = has_none.unwrap_or_default();
    match (states(entry, name), has_none) {
        (true, true) => entry.fault(none, &format!("must not be true beside the {name}")),
        (false, false) if is_known => {
            entry.fault(name, &format!("is required, unless {none} is true"));
        }
        _ => {}
    }
    has_none
}

/// What `read` makes of the entries of the member `name`, one for each of
/// `files`, which needs `needed`. They are in the order of `files`, whatever
/// theirs is, since the document numbers them as its texts play them.
fn each<E: From<RequestError>, T>(
    members: &mut Members<E>,
    name: &'static str,
    files: Option<&[String]>,
    needed: &str,
    mut read: impl FnMut(&mut Members<E>, String) -> T,
) -> Vec<T> {
    let mut stated = HashMap::new();
    members.optional_each(name, .., |entry| {
        let file = entry.required("file", |value| {
            let file = member::string(value)?;
            if files.is_some_and(|files| !files.contains(&file)) {
                return Err("must be the src of one that a text plays".to_owned());
            }
            if stated.contains_key(&file) {
                return Err("must not be that of another entry".to_owned());
            }
            Ok(file)
        });
        let entry = read(entry, file.clone().unwrap_or_default());
        stated.insert(file?, entry);
        Some(())
    });
    let in_order = files.into_iter().flatten().filter_map(|file| {
        let entry = stated.remove(file);
        if entry.is_none() {
            members.fault(name, &format!("must state {needed} of {file}"));
        }
        entry
    });
    in_order.collect()
}
