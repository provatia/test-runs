//! How the answers of a question look, as a request states it.

use std::collections::HashSet;

use provatia_api::{Members, member};

use super::answers::number;
use crate::api::problem::ApiError;
use crate::content::questions::documents::Answers;
use crate::content::questions::documents::gaps::Filled;
use crate::content::questions::documents::look::{Look, MAX_COLUMNS, OptionLabels, Setting, Side};
use crate::text::check_one_line;

/// The settings that no member names at most.
const MAX_KEPT: usize = 20;

/// How `answers` look, unless they are at fault.
pub(super) fn read(members: &mut Members<ApiError>, answers: Option<&Answers>) -> Look {
    let look = members.optional_object("look", |look| {
        let mut kept_before = HashSet::new();
        let read = Look {
            labels: look.optional("labels", member::enumerated::<OptionLabels>),
            columns: look.optional("columns", |value| {
                let most = i32::try_from(MAX_COLUMNS).expect("a few columns");
                member::integer_within(value, 1..=most).map(i32::unsigned_abs)
            }),
            words_side: look.optional("words_side", member::enumerated::<Side>),
            width: look.optional("width", number),
            lines: look.optional("lines", number),
            kept: look
                .optional_list("kept", ..=MAX_KEPT, |value| {
                    let setting = member::parsed::<Setting>(value)?;
                    check_one_line(&setting.to_string()).map_err(|error| error.to_string())?;
                    if !kept_before.insert(setting.name().to_owned()) {
                        return Err("must not be a setting kept before".to_owned());
                    }
                    Ok(setting)
                })
                .unwrap_or_default(),
        };
        for (name, is_stated, is_of_kind) in [
            (
                "width",
                read.width.is_some(),
                matches!(answers, None | Some(Answers::Typed(_))),
            ),
            (
                "lines",
                read.lines.is_some(),
                matches!(answers, None | Some(Answers::Essay(_))),
            ),
        ] {
            if is_stated && !is_of_kind {
                look.fault(name, "must not be stated of a question of this kind");
            }
        }
        Some(read)
    });
    let look = look.unwrap_or_default();
    if !look.is_default() && answers.is_some_and(has_none) {
        members.fault(
            "look",
            "must not be stated of parts, which each have their own, or of gaps in a text",
        );
    }
    look
}

/// Whether nothing of an item takes the look of `answers`.
fn has_none(answers: &Answers) -> bool {
    match answers {
        Answers::Parts(_) => true,
        Answers::Gaps(gaps) => !matches!(gaps.filled, Filled::FromBank { .. }),
        _ => false,
    }
}
