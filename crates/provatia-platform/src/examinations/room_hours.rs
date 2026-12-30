//! The hours of an examination's rooms (`specs/platform/admission` "Hours of a
//! room"): within the window of the examination, from when the access codes of
//! a room's entries are accepted, and after when none of them starts an
//! attempt. An entry of any other room, or of none, has the window's.

use provatia_api::{InvalidField, Members, json_pointer, member};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::settings::ExaminationSettings;
use super::window::Window;
use crate::api::problem::ApiError;
use crate::staff::assignments::Room;

/// The member that holds the hours of an examination's rooms.
const ROOM_HOURS: &str = "room_hours";

/// The rooms of an examination with hours of their own at most. Chosen, not
/// measured.
const MAX_ROOMS_WITH_HOURS: usize = 1000;

/// The hours of one room of an examination, as the API writes them and the
/// database holds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct RoomHours {
    /// The room, as staff name it.
    #[schema(min_length = 1, max_length = 100)]
    pub(crate) room: String,
    /// From when the access codes of its entries are accepted, an RFC 3339
    /// time no earlier than the examination's `opens_at`.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    opens_at: OffsetDateTime,
    /// After when none of its entries starts an attempt, an RFC 3339 time
    /// after `opens_at` and no later than the examination's `closes_at`.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub(super) closes_at: OffsetDateTime,
}

/// The hours the member `room_hours` of `members` gives, when it is present:
/// each room once, and each `closes_at` after its `opens_at`. Each fault is
/// recorded at the member that holds it, as `/room_hours/1/closes_at`.
pub(crate) fn read(members: &mut Members<ApiError>) -> Option<Vec<RoomHours>> {
    let mut named = Vec::new();
    members.optional_each(ROOM_HOURS, 0..=MAX_ROOMS_WITH_HOURS, |entry| {
        let room = entry.required("room", member::parsed::<Room>);
        let opens_at = entry.required("opens_at", member::rfc3339_time);
        let closes_at = entry.required("closes_at", member::rfc3339_time);
        let (room, opens_at, closes_at) = (room?, opens_at?, closes_at?);
        if named.contains(&room) {
            entry.fault("room", "must be named once");
            return None;
        }
        if closes_at <= opens_at {
            entry.fault("closes_at", "must be after opens_at");
            return None;
        }
        named.push(room.clone());
        Some(RoomHours {
            room: room.as_str().to_owned(),
            opens_at,
            closes_at,
        })
    })
}

impl ExaminationSettings {
    /// The window of an entry in `room`, or in none: the hours of the room
    /// where it has its own, with the end of the examination.
    pub(crate) fn window_in(&self, room: Option<&str>) -> Window {
        self.room_hours
            .iter()
            .find(|hours| Some(hours.room.as_str()) == room)
            .map_or(self.window, |hours| {
                self.window.with_hours(hours.opens_at, hours.closes_at)
            })
    }

    /// The rooms with hours of their own whose access codes are not accepted
    /// at `time`.
    pub(crate) fn rooms_shut_at(&self, time: OffsetDateTime) -> Vec<&str> {
        self.room_hours
            .iter()
            .filter(|hours| {
                let window = self.window.with_hours(hours.opens_at, hours.closes_at);
                !window.is_open_at(time)
            })
            .map(|hours| hours.room.as_str())
            .collect()
    }

    /// The faults of the hours of rooms that are not within the window, each
    /// at the member that holds it.
    pub(super) fn hours_outside(&self) -> impl Iterator<Item = InvalidField> {
        (self.room_hours.iter().enumerate()).filter_map(|(index, hours)| {
            let (member, why) = if hours.opens_at < self.window.opens_at() {
                ("opens_at", "must not be before the examination's opens_at")
            } else if hours.closes_at > self.window.closes_at() {
                ("closes_at", "must not be after the examination's closes_at")
            } else {
                return None;
            };
            let field = json_pointer(&[ROOM_HOURS, &index.to_string(), member]);
            Some(InvalidField::new(field, why.to_owned()))
        })
    }
}
