//! The access needs a request states.

use std::collections::HashSet;

use provatia_api::{Members, member};
use provatia_qti::Language;
use serde_json::Value;

use super::{AccessNeeds, MoreTime, Need, SupportNeed};
use crate::api::problem::ApiError;

/// The languages of the interface at most.
const MAX_LANGUAGES: usize = 20;

provatia_api::named_values! {
    /// The kind of additional testing time.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TimeKind("a kind of additional testing time", "The kind of additional testing time.") {
        /// Each maximum time is multiplied.
        Multiplier = "multiplier",
        /// Minutes are added to each maximum time.
        Minutes = "minutes",
        /// No maximum time applies.
        Unlimited = "unlimited",
    }
}

impl AccessNeeds {
    /// The access needs the member `name` of `members` states whole, where
    /// it is present and nothing of it is at fault.
    pub(crate) fn of_member(members: &mut Members<ApiError>, name: &'static str) -> Option<Self> {
        members.optional_object(name, |needs| {
            let more_time = needs.optional_object("more_time", more_time);
            let breaks = needs.required("breaks", member::boolean);
            let interface_languages = needs.required_list(
                "interface_languages",
                ..=MAX_LANGUAGES,
                member::parsed::<Language>,
            );
            let mut seen = HashSet::new();
            let active = needs.required_each("active", ..=Need::ALL.len(), |entry| {
                support(entry, &mut seen)
            });
            let offered = needs.required_each("offered", ..=Need::ALL.len(), |entry| {
                support(entry, &mut seen)
            });
            Some(Self {
                more_time,
                breaks: breaks?,
                interface_languages: interface_languages?,
                active: active?,
                offered: offered?,
            })
        })
    }
}

/// The supports the member `name` of `members` offers, where it is present
/// and no entry of it is at fault.
pub(crate) fn offered(
    members: &mut Members<ApiError>,
    name: &'static str,
) -> Option<Vec<SupportNeed>> {
    let mut seen = HashSet::new();
    members.optional_each(name, ..=Need::ALL.len(), |entry| support(entry, &mut seen))
}

/// The support `entry` states, none that `seen` holds.
fn support(entry: &mut Members<ApiError>, seen: &mut HashSet<Need>) -> Option<SupportNeed> {
    let support = entry.required("support", |value| {
        let need = member::enumerated::<Need>(value)?;
        if seen.insert(need) {
            Ok(need)
        } else {
            Err("must not be stated twice".to_owned())
        }
    })?;
    let mut stated = SupportNeed::of(support);
    match support {
        Need::TextAppearance => stated.font_size = Some(entry.required("font_size", above_zero)?),
        Need::Magnification => stated.zoom = Some(entry.required("zoom", above_zero)?),
        Need::KeywordTranslation | Need::SignLanguage => {
            stated.language = Some(entry.required("language", member::parsed)?);
        }
        _ => {}
    }
    Some(stated)
}

/// The additional testing time `time` states.
fn more_time(time: &mut Members<ApiError>) -> Option<MoreTime> {
    Some(
        match time.required("kind", member::enumerated::<TimeKind>)? {
            TimeKind::Multiplier => MoreTime::Multiplier {
                multiplier: time.required("multiplier", |value| {
                    value
                        .as_f64()
                        .filter(|multiplier| *multiplier >= 1.0)
                        .ok_or_else(|| "must be a number of at least 1".to_owned())
                })?,
            },
            TimeKind::Minutes => MoreTime::Minutes {
                minutes: time.required("minutes", |value| {
                    value
                        .as_u64()
                        .and_then(|minutes| u32::try_from(minutes).ok())
                        .ok_or_else(|| "must be a whole number from 0".to_owned())
                })?,
            },
            TimeKind::Unlimited => MoreTime::Unlimited,
        },
    )
}

/// Reads a member that must be a number above 0.
fn above_zero(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|number| *number > 0.0)
        .ok_or_else(|| "must be a number above 0".to_owned())
}
