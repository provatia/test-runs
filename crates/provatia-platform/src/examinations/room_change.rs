//! Everyone of one room of an examination given another in one request, as
//! where a session is cancelled (`specs/platform/entries` "Another room for
//! everyone of one").

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, fingerprint, member};
use serde::Serialize;
use utoipa::ToSchema;

use super::closing;
use super::endpoints::{refuse_closed, unknown};
use super::entries::{self, EntryState};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, ROOMS_NOT_ASSIGNED};
use crate::id::ExaminationId;
use crate::records::AuditRecord;
use crate::staff::assignments::{self, Room};
use crate::state::ApiState;

/// A request to give everyone of one room another.
#[derive(Debug, ToSchema)]
struct ChangeRoom {
    /// The room whose entries are given another, of 1 to 100 characters.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    from: Room,
    /// The room they are given, of 1 to 100 characters.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    to: Room,
}

impl ChangeRoom {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let from = members.required("from", member::parsed);
        let to = members.required("to", member::parsed);
        members.finish(from.zip(to).map(|(from, to)| Self { from, to }))
    }
}

/// What a change of a room did.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RoomChanged {
    /// The entries that were given the other room, without those withdrawn,
    /// which were given it too.
    changed: usize,
    /// The entries left in the room, each of which has an attempt there,
    /// without those withdrawn.
    left: i64,
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/room-change",
    operation_id = "change_room",
    tag = "examinations",
    summary = "Give everyone of a room another",
    description = "Gives each entry of the room `from` that has no attempt, nor one that is starting, the room \
                   `to`, whose hours are then the entry's, and answers with how many it gave it to and how many \
                   stay, each with an attempt that the report of their room tells of. Their access codes stay \
                   good. A repeat with the idempotency key of a request that completed changes none, and answers \
                   so.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = ChangeRoom, content_type = "application/json"),
    responses(
        (status = 200, description = "What the change did", body = RoomChanged),
        (status = 403, description = ROOMS_NOT_ASSIGNED),
        (status = 409, description = "The examination is closed: `examination_closed`"),
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn change_room(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathId(examination): PathId<ExaminationId>,
    members: Result<Members<ApiError>, ApiError>,
) -> Result<Json<RoomChanged>, ApiError> {
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let scope = Scope::ExaminationsWrite;
    assignments::authorize_whole(state.pool(), organization, actor, scope, examination).await?;
    let ChangeRoom { from, to } = ChangeRoom::read(members?)?;
    let once = key.of(fingerprint(
        "change room",
        &[
            examination.uuid().as_bytes(),
            from.as_str().as_bytes(),
            to.as_str().as_bytes(),
        ],
    ));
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
            refuse_closed(&held)?;
            let changed = entries::update_rooms(transaction, examination, (&from, &to)).await?;
            closing::queue_after_rooms_given(transaction, &held, [Some(to.as_str())]).await?;
            let left = entries::count_in_room(transaction, examination, &from).await?;
            let records = (changed.iter())
                .map(|(entry, _)| AuditRecord::new("entry.update", entry))
                .collect();
            let entered = (changed.iter())
                .filter(|(_, state)| *state != EntryState::Withdrawn)
                .count();
            let changed = Json(RoomChanged {
                changed: entered,
                left,
            });
            Ok(Changed::of_each(changed, records, Vec::new()))
        },
        async |transaction| {
            Ok(Json(RoomChanged {
                changed: 0,
                left: entries::count_in_room(transaction, examination, &from).await?,
            }))
        },
    )
    .await
}
