//! The access needs a request states.

use std::collections::HashSet;
use std::ops::RangeBounds;

use provatia_api::{Members, ObjectPatch, member};
use provatia_qti::Language;
use serde_json::{Value, json};

use super::{AccessNeeds, MoreTime, Need, SupportNeed};
use crate::api::problem::ApiError;

/// The languages of the interface that a change states at most.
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

/// A change of access needs.
pub(crate) type UpdateAccessNeeds = ObjectPatch<AccessNeeds>;

/// The change that the member `name` of `members`, a merge patch, gives, when
/// it is present.
pub(crate) fn read_change(
    members: &mut Members<ApiError>,
    name: &'static str,
) -> Option<UpdateAccessNeeds> {
    UpdateAccessNeeds::read(members, name, |needs| stated(needs, ..=MAX_LANGUAGES))
}

/// What `change` makes of the access needs `held`.
///
/// # Errors
///
/// Refuses needs that then lack a member, or hold one that is none, naming it.
pub(crate) fn changed(
    held: &AccessNeeds,
    change: &UpdateAccessNeeds,
) -> Result<AccessNeeds, ApiError> {
    let mut held = held.clone();
    // A time of another kind keeps nothing of the one it replaces.
    if let Some(kind) = change.given("/more_time/kind") {
        held.more_time = held.more_time.filter(|time| json!(time)["kind"] == *kind);
    }
    // Languages that the change leaves as they are may be more than it could
    // state, since a PNP document names any number.
    change.made_to(Some(&held), |needs| stated(needs, ..))
}

/// The access needs whose members `needs` holds, with as many languages of
/// the interface as `languages` holds.
fn stated(
    needs: &mut Members<ApiError>,
    languages: impl RangeBounds<usize>,
) -> Option<AccessNeeds> {
    let more_time = needs.optional_object("more_time", more_time);
    let breaks = needs.required("breaks", member::boolean);
    let interface_languages =
        needs.required_list("interface_languages", languages, member::parsed::<Language>);
    let mut seen = HashSet::new();
    let active = needs.required_each("active", ..=Need::ALL.len(), |entry| {
        support(entry, &mut seen)
    });
    let offered = needs.required_each("offered", ..=Need::ALL.len(), |entry| {
        support(entry, &mut seen)
    });
    Some(AccessNeeds {
        more_time,
        breaks: breaks?,
        interface_languages: interface_languages?,
        active: active?,
        offered: offered?,
    })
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

/// The support `entry` states, none that `seen` holds, and none that a PNP
/// document states by the same element as one of these.
fn support(entry: &mut Members<ApiError>, seen: &mut HashSet<Need>) -> Option<SupportNeed> {
    let support = entry.required("support", |value| {
        let need = member::enumerated::<Need>(value)?;
        match (seen.iter()).find(|stated| stated.support_name() == need.support_name()) {
            None => {
                seen.insert(need);
                Ok(need)
            }
            Some(stated) if *stated == need => Err("must not be stated twice".to_owned()),
            Some(stated) => Err(format!(
                "must not be stated beside {stated}, since a PNP document holds one of the two"
            )),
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

/// The additional testing time `time` states, with the number of its kind
/// alone.
fn more_time(time: &mut Members<ApiError>) -> Option<MoreTime> {
    let kind = time.required("kind", member::enumerated::<TimeKind>);
    let multiplier = number(time, (kind, TimeKind::Multiplier), |value| {
        value
            .as_f64()
            .filter(|multiplier| *multiplier >= 1.0)
            .ok_or_else(|| "must be a number of at least 1".to_owned())
    });
    let minutes = number(time, (kind, TimeKind::Minutes), |value| {
        value
            .as_u64()
            .and_then(|minutes| u32::try_from(minutes).ok())
            .ok_or_else(|| "must be a whole number from 0".to_owned())
    });
    Some(match kind? {
        TimeKind::Multiplier => MoreTime::Multiplier {
            multiplier: multiplier?,
        },
        TimeKind::Minutes => MoreTime::Minutes { minutes: minutes? },
        TimeKind::Unlimited => MoreTime::Unlimited,
    })
}

/// The number that a testing time of the kind `of` has, a member named as its
/// kind is, read by `read`: a time known to be of another `kind` has none.
fn number<T>(
    time: &mut Members<ApiError>,
    (kind, of): (Option<TimeKind>, TimeKind),
    read: impl FnOnce(&Value) -> Result<T, String>,
) -> Option<T> {
    match kind {
        None => time.optional(of.name(), read),
        Some(kind) if kind == of => time.required(of.name(), read),
        Some(kind) => time.optional(of.name(), |_| {
            Err(format!("belongs to the kind {of}, and the kind is {kind}"))
        }),
    }
}

/// Reads a member that must be a number above 0.
fn above_zero(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|number| *number > 0.0)
        .ok_or_else(|| "must be a number above 0".to_owned())
}
