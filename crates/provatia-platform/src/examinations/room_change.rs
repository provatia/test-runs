//! Entries of one room of an examination, or of none, given other rooms in
//! one request, as where candidates are divided among the rooms or a session
//! is cancelled (`specs/platform/entries` "Rooms given to many at once").

use axum::Json;
use axum::extract::State;
use provatia_api::{IfMatch, Members, member};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::changes::entity_tag;
use super::closing;
use super::endpoints::{refuse_closed, unknown};
use super::entries;
use super::rooms::MAX_ROOMS;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, ROOMS_NOT_ASSIGNED};
use crate::id::ExaminationId;
use crate::records::AuditRecord;
use crate::staff::assignments::{self, Room};
use crate::state::ApiState;

/// A request to give entries of one room, or of none, other rooms.
#[derive(Debug, ToSchema)]
struct ChangeRooms {
    /// The room whose entries are given others, of 1 to 100 characters, or
    /// `null` for the entries without a room.
    #[schema(value_type = Option<String>, required = true, min_length = 1, max_length = 100)]
    from: Option<Room>,
    /// The rooms they are given, each once, and none of them `from`.
    #[schema(min_items = 1, max_items = 1000)]
    to: Vec<RoomShare>,
}

/// How many entries are given one room.
#[derive(Debug, ToSchema)]
struct RoomShare {
    /// The room, of 1 to 100 characters.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    room: Room,
    /// How many entries it is given.
    #[schema(minimum = 1)]
    entries: i32,
}

impl ChangeRooms {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let from = members.required("from", |value| {
            if value.is_null() {
                Ok(None)
            } else {
                member::parsed::<Room>(value).map(Some)
            }
        });
        let mut named = Vec::from_iter(from.clone().flatten());
        let to = members.required_each("to", 1..=MAX_ROOMS, |share| {
            let room = share.required("room", member::parsed::<Room>);
            let entries = share.required("entries", member::positive_integer);
            let (room, entries) = (room?, entries?);
            if named.contains(&room) {
                share.fault("room", "must be named once, and not as from");
                return None;
            }
            named.push(room.clone());
            Some(RoomShare { room, entries })
        });
        members.finish(from.zip(to).map(|(from, to)| Self { from, to }))
    }
}

/// What a change of rooms did.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RoomsChanged {
    /// The entries that were given a room.
    #[schema(minimum = 0)]
    changed: i64,
    /// The entries that stay in the room `from`, or without one: those that
    /// the request leaves there, and those with an attempt; without those
    /// withdrawn.
    #[schema(minimum = 0)]
    left: i64,
}

impl RoomsChanged {
    /// `changed` entries given a room, with those that `transaction` finds
    /// left in the room `from` of `examination`, or without one.
    async fn load(
        transaction: &mut PgConnection,
        examination: ExaminationId,
        from: Option<&Room>,
        changed: i64,
    ) -> Result<Json<Self>, sqlx::Error> {
        let left = entries::count_in_room(transaction, examination, from).await?;
        Ok(Json(Self { changed, left }))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/room-change",
    operation_id = "change_rooms",
    tag = "examinations",
    summary = "Give entries of a room, or without one, other rooms",
    description = "Gives entries of the room `from`, or those without a room, the rooms `to`: the first `entries` \
                   of them, in the order in which they were entered, the first room, the next the second, and so \
                   on. An entry that is withdrawn, has an attempt, or has one that is starting is left out. The \
                   answer says how many were given a room and how many stay. The hours of its room are then the \
                   entry's, and its access code stays good. Where fewer entries can be given a room than the \
                   request names, as after a colleague's change, it gives none. It is made on the examination as \
                   it was read, by its entity tag, so that no entry is given a room that a colleague has renamed \
                   since. A repeat with the idempotency key of a request that completed changes none, and answers \
                   so.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey, IfMatch),
    request_body(content = ChangeRooms, content_type = "application/json"),
    responses(
        (status = 200, description = "What the change did", body = RoomsChanged),
        (status = 403, description = ROOMS_NOT_ASSIGNED),
        (status = 409, description = "Fewer entries can be given a room than the request names: `too_few_entries`; or the examination is closed or being closed: `examination_closed`"),
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn change_rooms(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    if_match: IfMatch,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<Json<RoomsChanged>, ApiError> {
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let scope = Scope::EntriesWrite;
    assignments::authorize_whole(state.pool(), organization, actor, scope, examination).await?;
    let members = members?;
    let once = key.of(members.fingerprint("change rooms", &[examination.uuid().as_bytes()]));
    let ChangeRooms { from, to } = ChangeRooms::read(members)?;
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(scope),
        &once,
        examination.to_string(),
        async |transaction| {
            let held = super::lock(transaction, examination).await?;
            let held = held.ok_or_else(|| unknown(examination))?;
            refuse_closed(transaction, &held).await?;
            if_match.check(&entity_tag(&held))?;
            if from.is_none() {
                let given = assignments::rooms_to_give(transaction, actor, examination).await?;
                for RoomShare { room, .. } in &to {
                    given.require(Some(room.as_str()))?;
                }
            }
            let asked = to.iter().map(|share| i64::from(share.entries)).sum();
            let entries =
                entries::lock_first_in_room(transaction, examination, from.as_ref(), asked).await?;
            let changed = i64::try_from(entries.len()).unwrap_or(i64::MAX);
            if changed < asked {
                return Err(ApiError::new(
                    Code::TooFewEntries,
                    format!(
                        "the request gives {asked} entries a room, and {changed} can be given one"
                    ),
                ));
            }
            // As many as there are entries, however many a request may name.
            let rooms: Vec<&str> = (to.iter())
                .flat_map(|share| (0..share.entries).map(|_| share.room.as_str()))
                .collect();
            entries::update_rooms(transaction, &entries, &rooms).await?;
            let given = to.iter().map(|share| Some(share.room.as_str()));
            closing::queue_after_rooms_given(transaction, &held, given).await?;
            let records = (entries.iter())
                .map(|entry| AuditRecord::new(entries::SET_ROOM, entry))
                .collect();
            let changed =
                RoomsChanged::load(transaction, examination, from.as_ref(), changed).await?;
            Ok(Changed::of_each(changed, records, Vec::new()))
        },
        async |transaction| {
            Ok(RoomsChanged::load(transaction, examination, from.as_ref(), 0).await?)
        },
    )
    .await
}
