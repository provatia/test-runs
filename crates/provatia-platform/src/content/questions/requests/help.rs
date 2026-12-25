//! The help with words that a request states.

use std::collections::{BTreeMap, HashSet};

use provatia_api::{Members, member};
use provatia_qti::{Identifier, Language};
use serde_json::Value;

use super::{path, silent_text};
use crate::api::problem::ApiError;
use crate::content::questions::documents::help::{Help, SignedVideo, Translation};

/// The words of a question or a passage with help at most.
const MAX_HELP: usize = 50;

/// The translations of the same words at most.
const MAX_TRANSLATIONS: usize = 20;

/// The help that `members` state, unless an entry of it is at fault.
pub(super) fn read(members: &mut Members<ApiError>) -> Option<Vec<Help>> {
    let mut has_entries = false;
    let mut identifiers = HashSet::new();
    let help = members.optional_each("help", ..=MAX_HELP, |entry| {
        has_entries = true;
        let id = entry.required("id", |value| id(value, &mut identifiers));
        // Set by what is stated, at fault or not, so that one fault is not
        // told as two.
        let mut helps = false;
        let explanation = entry.optional("explanation", |value| {
            helps = true;
            silent_text(value)
        });
        let mut languages = HashSet::new();
        let translations = entry
            .optional_each("translations", 1..=MAX_TRANSLATIONS, |entry| {
                helps = true;
                let language = entry.required("language", |value| {
                    let language = member::parsed::<Language>(value)?;
                    if languages.insert(language.as_str().to_ascii_lowercase()) {
                        Ok(language)
                    } else {
                        Err("must not be that of another translation".to_owned())
                    }
                });
                let text = entry.required("text", silent_text);
                Some(Translation {
                    language: language?,
                    text: text?,
                })
            })
            .unwrap_or_default();
        let signed = entry.optional_object("signed", |entry| {
            helps = true;
            let language = entry.required("language", member::parsed::<Language>);
            let file = entry.required("file", path);
            Some(SignedVideo {
                language: language?,
                file: file?,
            })
        });
        if !helps {
            entry.fault(
                "explanation",
                "is required, unless translations or signed are stated",
            );
        }
        Some(Help {
            id: id?,
            explanation,
            translations,
            signed,
        })
    });
    help.or_else(|| (!has_entries).then(Vec::new))
}

/// Refuses `help` that no text names, and what the texts name, `named`, that
/// is none of it or stands elsewhere than in a `span`.
pub(super) fn match_with(
    members: &mut Members<ApiError>,
    help: &[Help],
    named: &BTreeMap<String, bool>,
) {
    for unnamed in help
        .iter()
        .filter(|help| !named.contains_key(help.id.as_str()))
    {
        members.fault(
            "help",
            &format!(
                "must not hold {}, which no text names in the data-catalog-idref of a span",
                unnamed.id
            ),
        );
    }
    for (name, is_of_spans) in named {
        if !is_of_spans {
            members.fault(
                "text",
                &format!("must name the help {name} in a span alone"),
            );
        } else if !help.iter().any(|help| help.id.as_str() == name) {
            members.fault("help", &format!("must hold {name}, which a text names"));
        }
    }
}

/// The name of a help, none of `identifiers`, to which it is added, nor one
/// that the catalogs of sounds and videos take.
fn id(value: &Value, identifiers: &mut HashSet<Identifier>) -> Result<Identifier, String> {
    let id = member::parsed::<Identifier>(value)?;
    let is_of_media = ["sound-", "video-"]
        .iter()
        .any(|prefix| id.as_str().starts_with(prefix));
    if is_of_media {
        return Err("must not begin with sound- or video-".to_owned());
    }
    if !identifiers.insert(id.clone()) {
        return Err("must not be an id used before".to_owned());
    }
    Ok(id)
}
