//! The rooms of an examination (`specs/platform/examinations` "Rooms of an
//! examination"): those it names, each with hours of its own
//! (`specs/platform/admission` "Hours of a room") or the examination's, and
//! after them every other in which one of its entries is, as a list of
//! candidates may give it one.

use std::collections::{BTreeMap, HashSet};
use std::mem;

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::Examination;
use super::entries::{self, RoomEntries};
use super::settings::ExaminationSettings;
use super::window::Window;
use crate::api::problem::ApiError;
use crate::id::ExaminationId;
use crate::invigilation::incidents;
use crate::records::field_change::FieldChange;
use crate::staff::assignments::{self, Room};

/// The member that holds the rooms of an examination.
const ROOMS: &str = "rooms";

/// The rooms an examination names at most. Chosen, not measured.
pub(super) const MAX_ROOMS: usize = 1000;

/// A room that an examination names, as a request gives it and the database
/// holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct NamedRoom {
    /// The room, as staff name it.
    #[schema(min_length = 1, max_length = 100)]
    name: String,
    /// From when the access codes of its entries are accepted, an RFC 3339
    /// time no earlier than the examination's `opens_at`; the examination's
    /// when omitted, with `closes_at`.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    opens_at: Option<OffsetDateTime>,
    /// After when none of its entries starts an attempt, an RFC 3339 time
    /// after `opens_at` and no later than the examination's `closes_at`.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    pub(super) closes_at: Option<OffsetDateTime>,
}

/// A room as a change of an examination gives it.
#[derive(Debug, Clone, ToSchema)]
pub(crate) struct UpdateRoom {
    /// The room, as staff name it.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    name: Room,
    /// From when the access codes of its entries are accepted, an RFC 3339
    /// time no earlier than the examination's `opens_at`; the examination's
    /// when `null` or omitted, with `closes_at`.
    #[schema(value_type = Option<String>, format = DateTime)]
    opens_at: Option<OffsetDateTime>,
    /// After when none of its entries starts an attempt, an RFC 3339 time
    /// after `opens_at` and no later than the examination's `closes_at`.
    #[schema(value_type = Option<String>, format = DateTime)]
    closes_at: Option<OffsetDateTime>,
    /// The room of the examination that has this name from now on, by its
    /// former one: its entries, those with an attempt included, and the
    /// assignments to it take the name.
    #[schema(value_type = Option<String>, nullable = false, min_length = 1, max_length = 100)]
    renamed_from: Option<Room>,
}

impl From<UpdateRoom> for NamedRoom {
    fn from(room: UpdateRoom) -> Self {
        Self {
            name: room.name.as_str().to_owned(),
            opens_at: room.opens_at,
            closes_at: room.closes_at,
        }
    }
}

/// A room of an examination, with its entries, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExaminationRoom {
    #[serde(flatten)]
    named: NamedRoom,
    #[serde(flatten)]
    entries: RoomEntries,
}

/// The rooms that the member `rooms` of a creation gives, when it is present.
pub(super) fn read(members: &mut Members<ApiError>) -> Option<Vec<NamedRoom>> {
    let mut named = HashSet::new();
    members.optional_each(ROOMS, 0..=MAX_ROOMS, |entry| {
        let time = |entry: &mut Members<ApiError>, name| entry.optional(name, member::rfc3339_time);
        read_room(entry, &mut named, time).map(NamedRoom::from)
    })
}

/// The rooms that the member `rooms` of a change gives, when it is present.
pub(super) fn read_change(members: &mut Members<ApiError>) -> Option<Vec<UpdateRoom>> {
    let mut named = HashSet::new();
    members.optional_each(ROOMS, 0..=MAX_ROOMS, |entry| {
        let time = |entry: &mut Members<ApiError>, name| {
            let time = entry.optional(name, member::removable(member::rfc3339_time));
            time.and_then(member::Change::into_value)
        };
        let renamed_from = entry.optional("renamed_from", member::parsed);
        let room = read_room(entry, &mut named, time)?;
        Some(UpdateRoom {
            renamed_from,
            ..room
        })
    })
}

/// The room that `entry` gives: one that `named` does not hold yet, with both
/// times, as `time` reads each, or neither, and `closes_at` after `opens_at`.
/// Each fault is recorded at the member that holds it, as
/// `/rooms/1/closes_at`.
fn read_room(
    entry: &mut Members<ApiError>,
    named: &mut HashSet<String>,
    time: impl Fn(&mut Members<ApiError>, &'static str) -> Option<OffsetDateTime>,
) -> Option<UpdateRoom> {
    let name = entry.required("name", member::parsed::<Room>);
    let opens_at = time(entry, "opens_at");
    let closes_at = time(entry, "closes_at");
    if entry.has_faults() {
        return None;
    }
    let name = name?;
    match (opens_at, closes_at) {
        (Some(_), None) => entry.fault("closes_at", "must be given with opens_at"),
        (None, Some(_)) => entry.fault("opens_at", "must be given with closes_at"),
        (Some(opens_at), Some(closes_at)) if closes_at <= opens_at => {
            entry.fault("closes_at", "must be after opens_at");
        }
        _ => {}
    }
    if !named.insert(name.as_str().to_owned()) {
        entry.fault("name", "must be named once");
    }
    (!entry.has_faults()).then_some(UpdateRoom {
        name,
        opens_at,
        closes_at,
        renamed_from: None,
    })
}

/// The rooms `named`, in their order, and after them each other room of
/// `counted` by its name, each with its entries, and the entries without one.
pub(super) fn with_entries(
    named: Vec<NamedRoom>,
    mut counted: BTreeMap<Option<String>, RoomEntries>,
) -> (Vec<ExaminationRoom>, RoomEntries) {
    let without = counted.remove(&None).unwrap_or_default();
    let mut rooms: Vec<_> = (named.into_iter())
        .map(|named| ExaminationRoom {
            entries: (counted.remove(&Some(named.name.clone()))).unwrap_or_default(),
            named,
        })
        .collect();
    let others = counted.into_iter().filter_map(|(name, entries)| {
        let named = NamedRoom {
            name: name?,
            opens_at: None,
            closes_at: None,
        };
        Some(ExaminationRoom { named, entries })
    });
    rooms.extend(others);
    (rooms, without)
}

/// The former and the new name of each room that `given` renames, with its
/// position there.
fn renamed(given: &[UpdateRoom]) -> impl Iterator<Item = (usize, &Room, &Room)> {
    (given.iter().enumerate())
        .filter_map(|(index, room)| Some((index, room.renamed_from.as_ref()?, &room.name)))
}

/// Refuses `given`, the rooms that a change gives `examination`, as
/// `transaction` holds it, where they rename a room it has not, one of them
/// twice, or one to the name of another
/// (`specs/platform/examinations` "Renaming a room").
///
/// # Errors
///
/// Returns 422 naming each, or the database's error.
pub(super) async fn check_renamed(
    transaction: &mut PgConnection,
    examination: &Examination,
    given: &[UpdateRoom],
) -> Result<(), ApiError> {
    if renamed(given).next().is_none() {
        return Ok(());
    }
    let counted = entries::count_by_room(transaction, examination.id, None).await?;
    let has = |room: &Room| {
        examination.settings.names(room) || counted.contains_key(&Some(room.as_str().to_owned()))
    };
    let mut former = HashSet::new();
    let mut faults = Vec::new();
    for (index, from, to) in renamed(given) {
        let mut fault = |member, why: &str| {
            let field = json_pointer(&[ROOMS, &index.to_string(), member]);
            faults.push(InvalidField::new(field, why.to_owned()));
        };
        if !has(from) {
            fault("renamed_from", "must be a room of the examination");
        } else if !former.insert(from.as_str()) {
            fault("renamed_from", "must be renamed once");
        }
        if has(to) {
            fault("name", "is another room of the examination");
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// Whether `examination`, as `transaction` holds it, has the room `room`.
pub(crate) async fn has(
    transaction: &mut PgConnection,
    examination: &Examination,
    room: &Room,
) -> Result<bool, sqlx::Error> {
    Ok(examination.settings.names(room)
        || entries::count_in_room(transaction, examination.id, Some(room)).await? > 0)
}

/// Gives the entries of `examination` in each room that `given` renames, the
/// assignments to it, and its incidents its new name. [`check_renamed`] has
/// let the names through.
pub(super) async fn rename(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    given: &[UpdateRoom],
) -> Result<(), sqlx::Error> {
    let names: Vec<_> = renamed(given).map(|(_, from, to)| (from, to)).collect();
    if names.is_empty() {
        return Ok(());
    }
    entries::rename_rooms(transaction, examination, &names).await?;
    assignments::rename_rooms(transaction, examination, &names).await?;
    incidents::rename_rooms(transaction, examination, &names).await
}

/// Gives each room of `held` that `given` renames its new name, and returns
/// these changes of names, each at its place in `given`.
pub(super) fn take_names(held: &mut [NamedRoom], given: &[UpdateRoom]) -> Vec<FieldChange> {
    (renamed(given))
        .map(|(index, from, to)| {
            for room in held.iter_mut().filter(|room| room.name == from.as_str()) {
                to.as_str().clone_into(&mut room.name);
            }
            FieldChange::alone(json_pointer(&[ROOMS, &index.to_string(), "name"]))
        })
        .collect()
}

/// Names in `examination`, after the rooms it names, each other in which one
/// of its entries is, as it is answered with them.
pub(super) async fn name_each(
    transaction: &mut PgConnection,
    examination: &mut Examination,
) -> Result<(), sqlx::Error> {
    let counted = entries::count_by_room(transaction, examination.id, None).await?;
    let (rooms, _) = with_entries(mem::take(&mut examination.settings.rooms), counted);
    examination.settings.rooms = rooms.into_iter().map(|room| room.named).collect();
    Ok(())
}

impl Examination {
    /// The window by which an entry in `room`, or in none, was judged as this
    /// was read: that of the settings, but for a suspension of every attempt,
    /// which holds the end of admission.
    pub(crate) fn window_in(&self, room: Option<&str>) -> Window {
        let window = self.settings.window_in(room);
        (self.suspended_at).map_or(window, |suspended_at| window.held_since(suspended_at))
    }

    /// The rooms it names whose access codes were not accepted as it was read.
    pub(crate) fn rooms_shut(&self) -> Vec<&str> {
        (self.settings.rooms.iter())
            .map(|named| named.name.as_str())
            .filter(|&name| !self.window_in(Some(name)).is_open_at(self.read_at))
            .collect()
    }
}

impl ExaminationSettings {
    /// Whether they name the room `room`.
    fn names(&self, room: &Room) -> bool {
        self.rooms.iter().any(|named| named.name == room.as_str())
    }

    /// The window of an entry in `room`, or in none: the hours of the room
    /// where it has its own, with the end of the examination. What is refused
    /// by them, [`Examination::window_in`] says.
    pub(crate) fn window_in(&self, room: Option<&str>) -> Window {
        (self.rooms.iter())
            .find(|named| Some(named.name.as_str()) == room)
            .and_then(|named| named.opens_at.zip(named.closes_at))
            .map_or(self.window, |(opens_at, closes_at)| {
                self.window.with_hours(opens_at, closes_at)
            })
    }

    /// The settings with the window and the hours of each room as `moved` moves
    /// them, those of a room within the window.
    pub(super) fn moved(&self, moved: impl Fn(Window) -> Window) -> Self {
        let mut after = self.clone();
        after.window = moved(self.window);
        for named in &mut after.rooms {
            named.closes_at = (named.opens_at.zip(named.closes_at)).map(|(opens_at, closes_at)| {
                let hours = after.window.with_hours(opens_at, closes_at);
                (moved(hours).closes_at()).min(after.window.closes_at())
            });
        }
        after
    }

    /// Leaves the rooms whose name `covers` alone.
    pub(super) fn retain_rooms(&mut self, covers: impl Fn(&str) -> bool) {
        self.rooms.retain(|named| covers(&named.name));
    }

    /// The faults of the hours of rooms that are not within the window, each
    /// at the member that holds it.
    pub(super) fn hours_outside(&self) -> impl Iterator<Item = InvalidField> {
        (self.rooms.iter().enumerate()).filter_map(|(index, named)| {
            let (member, why) = if named.opens_at? < self.window.opens_at() {
                ("opens_at", "must not be before the examination's opens_at")
            } else if named.closes_at? > self.window.closes_at() {
                ("closes_at", "must not be after the examination's closes_at")
            } else {
                return None;
            };
            let field = json_pointer(&[ROOMS, &index.to_string(), member]);
            Some(InvalidField::new(field, why.to_owned()))
        })
    }
}
