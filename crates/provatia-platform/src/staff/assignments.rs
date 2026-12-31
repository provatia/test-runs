//! The assignments of staff members to examinations, or to one room of one,
//! which an administrator gives as a change of the staff member or in an import
//! of staff members, and the creation of an examination to who creates it; and
//! what they cover: in an examination one of whose entries has a room, an
//! invigilator or a coordinator who is not an administrator acts on and reads
//! only the entries their assignments cover (`specs/platform/assignments`
//! "Operations within the assignments"). Every other request is bound by none.

use std::collections::HashSet;
use std::str::FromStr;

use provatia_api::{InvalidField, Members, RequestError, json_pointer, member};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::access::Scope;
use crate::api::change::authorized;
use crate::api::problem::{ApiError, Code};
use crate::examinations::entries::Entry;
use crate::id::{CandidateRecordId, ExaminationId, OrganizationId, StaffMemberId};
use crate::records::Actor;
use crate::text::{CellError, cell};

/// The characters a room's name holds at most.
const MAX_ROOM_CHARACTERS: usize = 100;
/// The assignments a staff member holds at most.
pub(crate) const MAX_ASSIGNMENTS: usize = 1000;

/// The room in which an entry's candidate sits, as staff name it: 1 to 100
/// characters, none a control character, not starting as a formula, since
/// a file of an examination's entries writes it in a cell.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Room(String);

impl Room {
    /// The room's name.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Room {
    type Err = CellError;

    fn from_str(room: &str) -> Result<Self, Self::Err> {
        cell(room, MAX_ROOM_CHARACTERS).map(Self)
    }
}

/// What a request that acts on every room, or on the one it names, holds; one
/// without a body acts on every room.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct InRoom {
    /// The room alone to act on, of 1 to 100 characters; every room when
    /// omitted.
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 100)]
    pub(crate) room: Option<Room>,
}

impl InRoom {
    /// What `members` hold, if the request has a body.
    ///
    /// # Errors
    ///
    /// Returns 422 naming each member that does not read.
    pub(crate) fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let room = members.optional("room", member::parsed);
        members.finish(Some(Self { room }))
    }
}

/// An assignment of a staff member, as the API writes it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(from = "StoredAssignment")]
pub(crate) struct Assignment {
    /// The examination.
    pub(crate) examination: ExaminationId,
    /// The room of the examination whose entries the assignment covers, or
    /// `null` for every entry of the examination.
    #[schema(value_type = Option<String>, required = true, min_length = 1, max_length = 100)]
    pub(crate) room: Option<String>,
}

/// An assignment as the database aggregates it.
#[derive(Debug, Deserialize)]
struct StoredAssignment {
    examination: Uuid,
    room: String,
}

impl From<StoredAssignment> for Assignment {
    fn from(stored: StoredAssignment) -> Self {
        Self {
            examination: ExaminationId::from(stored.examination),
            room: (!stored.room.is_empty()).then_some(stored.room),
        }
    }
}

/// The column of a staff member's assignments, as JSON, in a statement on
/// `staff_members`.
macro_rules! assignments_column {
    () => {
        "(SELECT coalesce(jsonb_agg(jsonb_build_object(
                 'examination', assignment.examination_id, 'room', assignment.room)
                 ORDER BY assignment.examination_id, assignment.room), '[]')
          FROM staff_assignments AS assignment
          WHERE assignment.staff_member_id = staff_members.staff_member_id)"
    };
}
pub(super) use assignments_column;

/// Gives `staff_member`, of the organisation `transaction` acts for,
/// `assignments` in the place of theirs, and returns whether that changed
/// them.
///
/// # Errors
///
/// Returns the database's error, an examination the organisation does not
/// hold included.
pub(crate) async fn replace(
    transaction: &mut PgConnection,
    staff_member: StaffMemberId,
    assignments: &[(ExaminationId, Option<Room>)],
) -> Result<bool, sqlx::Error> {
    let examinations: Vec<ExaminationId> = assignments
        .iter()
        .map(|(examination, _)| *examination)
        .collect();
    let rooms: Vec<&str> = assignments
        .iter()
        .map(|(_, room)| room.as_ref().map_or("", Room::as_str))
        .collect();
    // Removes the assignments the staff member no longer holds.
    let removed = sqlx::query(
        "DELETE FROM staff_assignments
         WHERE staff_member_id = $1
           AND (examination_id, room) NOT IN (SELECT * FROM unnest($2::uuid[], $3::text[]))",
    )
    .bind(staff_member)
    .bind(&examinations)
    .bind(&rooms)
    .execute(&mut *transaction)
    .await?;
    let given: Vec<_> = assignments
        .iter()
        .map(|(examination, room)| (staff_member, *examination, room.as_ref()))
        .collect();
    let added = insert_each(transaction, &given).await?;
    Ok(removed.rows_affected() > 0 || !added.is_empty())
}

/// Deletes each assignment to the examination `examination`, of the
/// organisation `transaction` acts for, or to a room of it.
pub(crate) async fn delete_by_examination(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM staff_assignments WHERE examination_id = $1")
        .bind(examination)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Gives each assignment to the first room of one of `names` of the
/// examination `examination`, of the organisation `transaction` acts for, the
/// second, and returns the staff members who hold one.
pub(crate) async fn rename_rooms(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    names: &[(&Room, &Room)],
) -> Result<Vec<StaffMemberId>, sqlx::Error> {
    let (from, to): (Vec<&str>, Vec<&str>) =
        (names.iter().map(|(from, to)| (from.as_str(), to.as_str()))).unzip();
    // Who was assigned to a room of the new name before there was one holds
    // it already.
    sqlx::query_scalar(
        "WITH held AS (
             DELETE FROM staff_assignments AS assignment
             USING unnest($2::text[], $3::text[]) AS renamed (name, new_name)
             WHERE assignment.examination_id = $1 AND assignment.room = renamed.name
             RETURNING assignment.staff_member_id, renamed.new_name),
         given AS (
             INSERT INTO staff_assignments (organization_id, staff_member_id, examination_id, room)
             SELECT provatia_current_organization(), staff_member_id, $1, new_name FROM held
             ON CONFLICT DO NOTHING)
         SELECT DISTINCT staff_member_id FROM held",
    )
    .bind(examination)
    .bind(from)
    .bind(to)
    .fetch_all(transaction)
    .await
}

/// Adds to the assignments of staff members of the organisation
/// `transaction` acts for each of `assignments` that its staff member does
/// not hold, and returns the staff member of each one added.
///
/// # Errors
///
/// Returns the database's error, an examination the organisation does not
/// hold included.
pub(super) async fn insert_each(
    transaction: &mut PgConnection,
    assignments: &[(StaffMemberId, ExaminationId, Option<&Room>)],
) -> Result<Vec<StaffMemberId>, sqlx::Error> {
    let staff_members: Vec<StaffMemberId> = assignments.iter().map(|given| given.0).collect();
    let examinations: Vec<ExaminationId> = assignments.iter().map(|given| given.1).collect();
    let rooms: Vec<&str> = assignments
        .iter()
        .map(|given| given.2.map_or("", Room::as_str))
        .collect();
    sqlx::query_scalar(
        "INSERT INTO staff_assignments (organization_id, staff_member_id, examination_id, room)
         SELECT provatia_current_organization(), *
         FROM unnest($1::uuid[], $2::uuid[], $3::text[])
         ON CONFLICT DO NOTHING
         RETURNING staff_member_id",
    )
    .bind(&staff_members)
    .bind(&examinations)
    .bind(&rooms)
    .fetch_all(transaction)
    .await
}

/// Assigns `actor` to the whole of the examination `examination`, which
/// `transaction` creates for them, and returns the staff member it assigned:
/// none where assignments do not bind the actor, or where they hold
/// [`MAX_ASSIGNMENTS`], since a change of theirs could not name one more
/// (`specs/platform/assignments` "Assignment of who creates an examination").
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn insert_for_creator(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<Option<StaffMemberId>, sqlx::Error> {
    let Some(creator) = bound_staff_member(transaction, actor).await? else {
        return Ok(None);
    };
    // Two creations at once are counted one after the other.
    super::lock(transaction, creator).await?;
    let held: i64 =
        sqlx::query_scalar("SELECT count(*) FROM staff_assignments WHERE staff_member_id = $1")
            .bind(creator)
            .fetch_one(&mut *transaction)
            .await?;
    if usize::try_from(held).is_ok_and(|held| held < MAX_ASSIGNMENTS) {
        insert_each(transaction, &[(creator, examination, None)]).await?;
        Ok(Some(creator))
    } else {
        Ok(None)
    }
}

/// Those of `staff_members`, of the organisation `transaction` acts for,
/// who hold more than [`MAX_ASSIGNMENTS`].
pub(super) async fn list_beyond_bound(
    transaction: &mut PgConnection,
    staff_members: &HashSet<StaffMemberId>,
) -> Result<HashSet<StaffMemberId>, sqlx::Error> {
    let staff_members: Vec<StaffMemberId> = staff_members.iter().copied().collect();
    let counts: Vec<(StaffMemberId, i64)> = sqlx::query_as(
        "SELECT staff_member_id, count(*) FROM staff_assignments
         WHERE staff_member_id = ANY($1) GROUP BY staff_member_id",
    )
    .bind(&staff_members)
    .fetch_all(transaction)
    .await?;
    Ok(counts
        .into_iter()
        .filter(|(_, count)| usize::try_from(*count).is_ok_and(|count| count > MAX_ASSIGNMENTS))
        .map(|(staff_member, _)| staff_member)
        .collect())
}

/// Refuses `assignments` that name an examination the organisation
/// `transaction` acts for does not hold, naming each by its position, and
/// keeps those held from being deleted until the transaction ends.
///
/// # Errors
///
/// Returns 422 naming each, or the database's error.
pub(crate) async fn refuse_unknown(
    transaction: &mut PgConnection,
    assignments: &[(ExaminationId, Option<Room>)],
) -> Result<(), ApiError> {
    let named: Vec<ExaminationId> = assignments
        .iter()
        .map(|(examination, _)| *examination)
        .collect();
    let held: Vec<ExaminationId> = sqlx::query_scalar(
        "SELECT examination_id FROM examinations WHERE examination_id = ANY($1) FOR KEY SHARE",
    )
    .bind(&named)
    .fetch_all(transaction)
    .await?;
    let unknown: Vec<InvalidField> = assignments
        .iter()
        .enumerate()
        .filter(|(_, (examination, _))| !held.contains(examination))
        .map(|(position, (examination, _))| {
            InvalidField::new(
                json_pointer(&["assignments", &position.to_string(), "examination"]),
                format!("no examination is {examination}"),
            )
        })
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(unknown).into())
    }
}

/// The entries of an examination a request acts on and reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// Every entry: the request is bound by no assignment.
    Every,
    /// The entries of these rooms alone, of none when there are none.
    Rooms(Vec<String>),
}

impl Coverage {
    /// Whether an entry in `room`, or in none, is covered.
    pub(crate) fn covers(&self, room: Option<&str>) -> bool {
        match self {
            Self::Every => true,
            Self::Rooms(rooms) => room.is_some_and(|room| rooms.iter().any(|held| held == room)),
        }
    }

    /// The staff member `actor` where their assignments leave an entry out.
    pub(crate) fn bound(&self, actor: Actor) -> Option<StaffMemberId> {
        match (self, actor) {
            (Self::Rooms(_), Actor::StaffMember(staff_member)) => Some(staff_member),
            _ => None,
        }
    }

    /// The rooms a list is limited to, `None` for every entry.
    pub(crate) fn rooms(&self) -> Option<&[String]> {
        match self {
            Self::Every => None,
            Self::Rooms(rooms) => Some(rooms),
        }
    }

    /// The rooms a list is limited to, those of `room` alone when given;
    /// `None` for every entry.
    pub(crate) fn limited_to(&self, room: Option<String>) -> Option<Vec<String>> {
        match (room, self.rooms()) {
            (Some(room), None) => Some(vec![room]),
            (Some(room), Some(rooms)) => Some(
                rooms
                    .iter()
                    .filter(|held| **held == room)
                    .cloned()
                    .collect(),
            ),
            (None, rooms) => rooms.map(<[String]>::to_vec),
        }
    }

    /// Refuses an entry in `room`, or in none, that is not covered, with 403
    /// and `not_assigned`.
    ///
    /// # Errors
    ///
    /// As described.
    pub(crate) fn require(&self, room: Option<&str>) -> Result<(), ApiError> {
        if self.covers(room) {
            Ok(())
        } else {
            Err(not_assigned())
        }
    }
}

/// Whether the assignments of the staff member `$1` bind them, in SQL: an
/// invigilator or a coordinator who is not an administrator, and one who is
/// no longer stored.
macro_rules! is_bound {
    () => {
        "coalesce((SELECT roles && ARRAY['invigilator', 'coordinator']
                       AND NOT 'administrator' = ANY (roles)
                   FROM staff_members WHERE staff_member_id = $1), true)"
    };
}

/// What the assignments of `actor` cover of the examination
/// `examination`, of the organisation `transaction` acts for: every entry,
/// but for a staff member they bind in an examination one of whose entries
/// has a room.
pub(crate) async fn coverage(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<Coverage, sqlx::Error> {
    let (assigned, with_rooms) = load_assigned(transaction, actor, examination).await?;
    Ok(if with_rooms {
        assigned
    } else {
        Coverage::Every
    })
}

/// The rooms that `actor` gives an entry without one in the examination
/// `examination`: what [`coverage`] is once an entry has a room, so that
/// nobody shuts themselves out by giving the first
/// (`specs/platform/assignments` "Room given within the assignments").
pub(crate) async fn rooms_to_give(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<Coverage, sqlx::Error> {
    let (assigned, _) = load_assigned(transaction, actor, examination).await?;
    Ok(assigned)
}

/// What `actor` is assigned to in the examination `examination`, every entry
/// when assignments do not bind them, and whether one of its entries has a
/// room.
async fn load_assigned(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<(Coverage, bool), sqlx::Error> {
    let Actor::StaffMember(staff_member) = actor else {
        return Ok((Coverage::Every, false));
    };
    let (bound, with_rooms, rooms): (bool, bool, Vec<String>) = sqlx::query_as(concat!(
        "SELECT ",
        is_bound!(),
        ", EXISTS (SELECT FROM entries WHERE examination_id = $2 AND room IS NOT NULL),
           ARRAY(SELECT room FROM staff_assignments
                 WHERE staff_member_id = $1 AND examination_id = $2)"
    ))
    .bind(staff_member)
    .bind(examination)
    .fetch_one(transaction)
    .await?;
    let assigned = if !bound || rooms.iter().any(String::is_empty) {
        Coverage::Every
    } else {
        Coverage::Rooms(rooms)
    };
    Ok((assigned, with_rooms))
}

/// Refuses `actor` the entry `entry` when no assignment of theirs covers
/// it.
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(crate) async fn require_entry(
    transaction: &mut PgConnection,
    actor: Actor,
    entry: &Entry,
) -> Result<(), ApiError> {
    coverage(transaction, actor, entry.examination)
        .await?
        .require(entry.room.as_deref())
}

/// Refuses `actor` what the staff of each room do for the examination
/// `examination`, as releasing its start code, unless their assignments cover
/// one of its entries (`specs/platform/assignments` "Operations on an
/// examination within the assignments").
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(crate) async fn require_examination(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
) -> Result<(), ApiError> {
    let Coverage::Rooms(rooms) = coverage(transaction, actor, examination).await? else {
        return Ok(());
    };
    let covered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entries WHERE examination_id = $1 AND room = ANY($2))",
    )
    .bind(examination)
    .bind(&rooms)
    .fetch_one(transaction)
    .await?;
    if covered { Ok(()) } else { Err(not_assigned()) }
}

/// Refuses `actor`, of `organization`, an operation that needs `scope` and
/// reaches every entry of the examination `examination`, as closing it, unless
/// they hold the scope and are bound to no room of it
/// (`specs/platform/assignments` "Operations on the whole of an examination").
///
/// # Errors
///
/// Returns 403 and `missing_scope` or `not_assigned`, or the database's
/// error.
pub(crate) async fn authorize_whole(
    pool: &PgPool,
    organization: OrganizationId,
    actor: Actor,
    scope: Scope,
    examination: ExaminationId,
) -> Result<(), ApiError> {
    let (mut transaction, _) = authorized(pool, organization, actor, scope).await?;
    let covered = coverage(&mut transaction, actor, examination).await?;
    transaction.commit().await?;
    if covered == Coverage::Every {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::NotAssigned,
            "the operation reaches every room of the examination, and no assignment of the \
             staff member covers them all",
        ))
    }
}

/// Refuses `actor`, whose assignments cover `entry`, to give it `room` where
/// it has none and they are not assigned to that room, and to take its room
/// away with `None` where [`require_another_room`] refuses it. An entry with
/// a room may go to any other (`specs/platform/assignments` "Room given within
/// the assignments").
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(crate) async fn require_room(
    transaction: &mut PgConnection,
    actor: Actor,
    entry: &Entry,
    room: Option<&Room>,
) -> Result<(), ApiError> {
    match room {
        None => require_another_room(transaction, actor, entry).await,
        Some(room) if entry.room.is_none() => rooms_to_give(transaction, actor, entry.examination)
            .await?
            .require(Some(room.as_str())),
        Some(_) => Ok(()),
    }
}

/// Refuses `actor`, whose assignments cover `entry`, to take the last room of
/// its examination away with it, which would bind them to none
/// (`specs/platform/assignments` "Last room of an examination"). The caller
/// has locked the examination, so that no other removal is at work.
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(crate) async fn require_another_room(
    transaction: &mut PgConnection,
    actor: Actor,
    entry: &Entry,
) -> Result<(), ApiError> {
    if coverage(transaction, actor, entry.examination).await? == Coverage::Every {
        return Ok(());
    }
    let another: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM entries
                        WHERE examination_id = $1 AND room IS NOT NULL AND entry_id <> $2)",
    )
    .bind(entry.examination)
    .bind(entry.id)
    .fetch_one(transaction)
    .await?;
    if another {
        Ok(())
    } else {
        Err(ApiError::new(
            Code::NotAssigned,
            "the entry is the last of the examination in a room, and no assignment of the staff \
             member covers the whole examination",
        ))
    }
}

/// The staff member whose assignments bind a request: an invigilator or a
/// coordinator who is not an administrator; `None` for any other request.
pub(crate) async fn bound_staff_member(
    transaction: &mut PgConnection,
    actor: Actor,
) -> Result<Option<StaffMemberId>, sqlx::Error> {
    let Actor::StaffMember(staff_member) = actor else {
        return Ok(None);
    };
    let bound: bool = sqlx::query_scalar(concat!("SELECT ", is_bound!()))
        .bind(staff_member)
        .fetch_one(transaction)
        .await?;
    Ok(bound.then_some(staff_member))
}

/// Adds to `statement` the condition that the assignments of `staff_member`,
/// which bind them, cover the entry named `entry`: one in a room of theirs, or
/// in an examination that they are assigned to whole or that has no room. An
/// `EXISTS` of the latter could be answered from every entry with a room of
/// the organisation at once.
pub(crate) fn push_covered(
    statement: &mut QueryBuilder<Postgres>,
    entry: &'static str,
    staff_member: StaffMemberId,
) {
    statement
        .push(
            "(EXISTS (SELECT FROM staff_assignments AS assignment
                      WHERE assignment.staff_member_id = ",
        )
        .push_bind(staff_member)
        .push(" AND assignment.examination_id = ")
        .push(entry)
        .push(".examination_id AND assignment.room IN ('', ")
        .push(entry)
        .push(
            ".room))
              OR ",
        )
        .push(entry)
        .push(
            ".room IS NULL
                 AND (SELECT true FROM entries AS seated
                      WHERE seated.room IS NOT NULL AND seated.examination_id = ",
        )
        .push(entry)
        .push(".examination_id LIMIT 1) IS NULL)");
}

/// Refuses `actor` the candidate record `record`, of the organisation
/// `transaction` acts for, when its assignments cover none of the record's
/// entries and every one of them is in an examination with rooms.
///
/// # Errors
///
/// Returns 403 and `not_assigned`, or the database's error.
pub(crate) async fn require_record(
    transaction: &mut PgConnection,
    actor: Actor,
    record: CandidateRecordId,
) -> Result<(), ApiError> {
    let Some(staff_member) = bound_staff_member(transaction, actor).await? else {
        return Ok(());
    };
    let covered: Option<bool> = sqlx::query_scalar(
        "SELECT NOT record.bound OR EXISTS (
             SELECT FROM staff_assignments AS assignment
             JOIN entries AS entry USING (organization_id, examination_id)
             WHERE assignment.staff_member_id = $2
               AND entry.candidate_record_id = record.candidate_record_id
               AND assignment.room IN ('', entry.room))
         FROM candidate_records AS record WHERE record.candidate_record_id = $1",
    )
    .bind(record)
    .bind(staff_member)
    .fetch_optional(transaction)
    .await?;
    // A record the organisation does not hold is answered as unknown by the
    // operation.
    if covered.unwrap_or(true) {
        Ok(())
    } else {
        Err(not_assigned())
    }
}

/// The refusal of an entry, or of what it holds, that no assignment of the
/// staff member covers.
pub(crate) fn not_assigned() -> ApiError {
    ApiError::new(
        Code::NotAssigned,
        "the entry is in a room no assignment of the staff member covers",
    )
}
