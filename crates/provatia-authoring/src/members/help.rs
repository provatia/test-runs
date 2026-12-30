//! The help with words that a request states.

use std::collections::{BTreeSet, HashSet};

use provatia_api::{Members, RequestError, member};
use provatia_qti::{Identifier, Language};
use serde_json::Value;

use super::scope::Scope;
use super::{path, silent_text, states};
use crate::questions::help::{Help, SignedVideo, Translation};
use crate::questions::limits::{MAX_HELP, MAX_TRANSLATIONS};

/// The help that `members` state.
pub(super) fn read<E: From<RequestError>>(
    members: &mut Members<E>,
    scope: &mut Scope,
) -> Vec<Help> {
    let help = members.optional_each("help", ..=MAX_HELP, |entry| {
        let id = entry.required("id", |value| id(value, scope));
        let explanation = entry.optional("explanation", |value| silent_text(value, scope));
        let mut languages = HashSet::new();
        let translations = entry
            .optional_each("translations", 1..=MAX_TRANSLATIONS, |entry| {
                let language = entry.required("language", |value| {
                    let language = member::parsed::<Language>(value)?;
                    if languages.insert(language.as_str().to_ascii_lowercase()) {
                        Ok(language)
                    } else {
                        Err("must not be that of another translation".to_owned())
                    }
                });
                let text = entry.required("text", |value| silent_text(value, scope));
                Some(Translation {
                    language: language?,
                    text: text?,
                })
            })
            .unwrap_or_default();
        let signed = entry.optional_object("signed", |entry| {
            let language = entry.required("language", member::parsed::<Language>);
            let file = entry.required("file", path);
            Some(SignedVideo {
                language: language?,
                file: file?,
            })
        });
        let what_helps = ["explanation", "translations", "signed"];
        if !what_helps.iter().any(|name| states(entry, name)) {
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
    help.unwrap_or_default()
}

/// Refuses `help` that no text names, and what the texts name, `named`, that
/// is none of it, unless a member is at fault already, such as the help.
pub(super) fn match_with<E: From<RequestError>>(
    members: &mut Members<E>,
    help: &[Help],
    named: &BTreeSet<String>,
) {
    if members.has_faults() {
        return;
    }
    let stated: BTreeSet<_> = help.iter().map(|help| help.id.to_string()).collect();
    for unnamed in stated.difference(named) {
        members.fault(
            "help",
            &format!(
                "must not hold {unnamed}, which no text names in the data-catalog-idref of a span"
            ),
        );
    }
    for lacking in named.difference(&stated) {
        members.fault("help", &format!("must hold {lacking}, which a text names"));
    }
}

/// The name of a help, which is added to `scope`, none that the catalogs of
/// sounds and videos take.
fn id(value: &Value, scope: &mut Scope) -> Result<Identifier, String> {
    let id = member::parsed::<Identifier>(value)?;
    let is_of_media = ["sound-", "video-"]
        .iter()
        .any(|prefix| id.as_str().starts_with(prefix));
    if is_of_media {
        return Err("must not begin with sound- or video-".to_owned());
    }
    scope.element(id.as_str())?;
    Ok(id)
}
