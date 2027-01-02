//! The entries of an examination: added for the candidate records a request
//! names or the members of a group it names, listed and read with each
//! candidate's name and reference for a staff member who may read candidate
//! records, changed, and deleted from a draft.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::slice;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{
    InvalidField, Members, MergePatch, Page, PageQuery, RequestError, json_pointer, member,
};
use provatia_kernel_client::{AttemptId, ContentDescription};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa::openapi::schema::{Object, ObjectBuilder, SchemaType, Type};

use super::{
    ADDITIONAL_SECONDS, Entry, EntryQuery, EntryState, SET_ADDITIONAL_TIME, SET_ROOM, given_scores,
};
use crate::access::Scope;
use crate::admission::unanswered_starts;
use crate::api::authenticated::Authenticated;
use crate::api::change::{
    Access, Changed, act_once, authorize, authorized, change, held_scopes, preview,
};
use crate::api::filter_text;
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    ApiError, Code, ENTRY_NOT_ASSIGNED, ENTRY_OR_ROOM_NOT_ASSIGNED, KernelProblems, ProblemEntry,
};
use crate::candidates::endpoints::{covers_records, refuse_unknown};
use crate::candidates::{self, CandidateQuery, CandidateRecord, groups, photos};
use crate::examinations::context::{self, ContextError, ContextValues, values_patch_schema};
use crate::examinations::endpoints::{filter_state, refuse_closed, unknown};
use crate::examinations::moves::no_other;
use crate::examinations::offered_test::{read_description, refuse_changed};
use crate::examinations::publication::{Issued, issue_codes};
use crate::examinations::taken_along::{self, LeftOut, ReadTest};
use crate::examinations::{
    self, Examination, ExaminationSettings, ExaminationState, closing, held,
};
use crate::id::{CandidateRecordId, EntryId, ExaminationId, GroupId, OrganizationId};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event, field_change};
use crate::staff::assignments::{self, Coverage, Room};
use crate::state::ApiState;
use crate::text::{deserialize_name, deserialize_plain};
use provatia_api::{EntityTag, IfMatch, Tagged};

/// The timed units an entry gives seconds of their own at most.
const MAX_UNITS: usize = 100;

/// The candidate records one request enters at most.
pub(super) const MAX_RECORDS_ENTERED: usize = 1_000;

/// An entry, as the API writes it.
#[derive(Serialize, ToSchema)]
#[schema(as = Entry)]
pub(crate) struct EntryView {
    /// Its identifier.
    id: EntryId,
    /// The candidate record it enters.
    candidate_record: CandidateRecordId,
    /// The candidate's name, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// The candidate's reference, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reference: Option<String>,
    /// Its state.
    state: EntryState,
    /// Its number, by which a page that names no candidate shows it, drawn at
    /// random with its first access code; absent in a draft.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    entry_number: Option<i32>,
    /// Its last attempt, in the kernel; absent until one has started.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    attempt: Option<AttemptId>,
    /// The number of its attempts.
    #[schema(minimum = 0)]
    attempt_count: i64,
    /// Whether an attempt of it is open; an admitted entry without one waits
    /// for its candidate to start.
    attempt_open: bool,
    /// The value of each context variable its attempts start with in the
    /// place of the examination's, by the variable's identifier, in the JSON
    /// binding of QTI values; absent when it states none.
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>, required = false)]
    context_values: Map<String, Value>,
    /// The whole seconds its attempts add to each timed unit named, by the
    /// unit's identifier; absent when it names none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false)]
    additional_seconds: BTreeMap<String, u32>,
    /// The scores from elsewhere it holds, by the test outcome's identifier,
    /// such as `SKD`: a number, or `null` for a candidate who has none;
    /// absent when it holds none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false)]
    outcomes: BTreeMap<String, Option<f64>>,
    /// When its results were released; absent until they are. From then on a
    /// change of a score it holds states its reason.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    released_at: Option<OffsetDateTime>,
    /// The room its candidate sits in, or `null` for none.
    #[schema(required = true, min_length = 1, max_length = 100)]
    room: Option<String>,
    /// Its access code, in the answer of the request that adds it to a
    /// published examination, where a download of the access codes would
    /// give that request the code; absent elsewhere, and from the answer to
    /// a repeat, since the code is disclosed there once.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    access_code: Option<String>,
    /// The link that enters with its access code by itself; beside the code
    /// alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    entry_url: Option<String>,
    /// Whether its candidate's record holds a photo, beside its access code,
    /// for a request with `admission:write`, which reads the photo.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    has_photo: Option<bool>,
    /// When it was added.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl EntryView {
    /// The view of `entry`, with the name and the reference of `record`,
    /// its candidate record, when it is given.
    pub(crate) fn new(entry: Entry, record: Option<&CandidateRecord>) -> Self {
        let (name, reference) = record.map_or((None, None), |record| {
            (Some(record.name.clone()), Some(record.reference.clone()))
        });
        Self {
            id: entry.id,
            candidate_record: entry.candidate_record,
            name,
            reference,
            state: entry.state,
            entry_number: entry.number,
            attempt: entry.attempt,
            attempt_count: entry.attempts,
            attempt_open: entry.open_attempt,
            context_values: entry.context_values.to_members(),
            additional_seconds: entry.additional_seconds,
            outcomes: given_scores::numbers(&entry.outcomes),
            released_at: entry.released_at,
            room: entry.room,
            access_code: None,
            entry_url: None,
            has_photo: None,
            created_at: entry.created_at,
        }
    }

    /// The view of `entry`, just added to a published examination, given
    /// `issued`, where `covered` covers it with its access code, and with
    /// whether its candidate's record is among those of `photos`, which hold
    /// one, when they are given.
    fn issued(
        mut entry: Entry,
        issued: Issued,
        covered: &Coverage,
        photos: Option<&HashSet<CandidateRecordId>>,
    ) -> Self {
        entry.number = Some(issued.number);
        if !covered.covers(entry.room.as_deref()) {
            return Self::new(entry, None);
        }
        Self {
            access_code: Some(issued.access_code),
            entry_url: Some(issued.entry_url),
            has_photo: photos.map(|photos| photos.contains(&entry.candidate_record)),
            ..Self::new(entry, None)
        }
    }
}

/// The entity tag of `entry`, of what a `PATCH` of it and a score from
/// elsewhere change.
pub(super) fn entity_tag(entry: &EntryView) -> EntityTag {
    EntityTag::of_value(&(EntityTag::of::<EntryChange>(entry), &entry.outcomes))
}

/// `entry` with its entity tag.
fn tagged(entry: EntryView) -> Tagged<EntryView> {
    Tagged::new(entity_tag(&entry), entry)
}

/// The entry `entry` of `examination`, of the organisation `transaction`
/// acts for, locked until the transaction ends, on which `actor` acts;
/// refused with 404 when the examination has no such entry, and with 403
/// and `not_assigned` when no assignment of the actor covers it.
pub(crate) async fn lock_entry(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
    entry: EntryId,
) -> Result<Entry, ApiError> {
    let locked = super::lock(transaction, entry)
        .await?
        .filter(|locked| locked.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(transaction, actor, &locked).await?;
    Ok(locked)
}

/// The view of the entry `entry` of `examination` as it now stands, without
/// the candidate's name.
pub(crate) async fn read_entry(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    entry: EntryId,
) -> Result<EntryView, ApiError> {
    let found = super::load(transaction, entry)
        .await?
        .ok_or_else(|| no_entry(examination, entry))?;
    Ok(EntryView::new(found, None))
}

/// The view with which a repeat of a request of `actor` on the entry
/// `entry` of `examination` is answered, unless no assignment of theirs
/// covers it any more.
pub(crate) async fn read_entry_again(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
    entry: EntryId,
) -> Result<EntryView, ApiError> {
    let found = super::load(transaction, entry)
        .await?
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(transaction, actor, &found).await?;
    Ok(EntryView::new(found, None))
}

/// The refusal of an identifier no entry of `examination` has.
pub(crate) fn no_entry(examination: ExaminationId, entry: EntryId) -> ApiError {
    ApiError::not_found(format!(
        "the examination {examination} has no entry {entry}"
    ))
}

/// A request to enter candidate records in an examination, which names
/// either the records or a group they belong to. A record entered already
/// keeps its entry.
#[derive(Debug, ToSchema)]
struct AddEntries {
    /// The candidate records to enter, 1 to 1,000.
    #[schema(min_items = 1, max_items = 1000, nullable = false)]
    candidate_records: Option<Vec<CandidateRecordId>>,
    /// The group whose members, as they are now, to enter.
    #[schema(nullable = false)]
    group: Option<GroupId>,
    /// The room, of 1 to 100 characters, the entries added are in; none
    /// when omitted.
    #[schema(value_type = Option<String>, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
    /// Another examination: each entry added states the additional time, the
    /// values of context variables, and the scores from elsewhere of the
    /// entry there of the same candidate record, as an entry moved does.
    #[schema(nullable = false)]
    take_along_from: Option<ExaminationId>,
    /// Whether to answer what the request would do, and enter nobody.
    #[schema(nullable = false)]
    preview: Option<bool>,
}

impl AddEntries {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let candidate_records = members.optional_list(
            "candidate_records",
            1..=MAX_RECORDS_ENTERED,
            member::identifier,
        );
        let group = members.optional("group", member::identifier::<GroupId>);
        let room = members.optional("room", member::parsed);
        let take_along_from = members.optional("take_along_from", member::identifier);
        let preview = members.optional("preview", member::boolean);
        match (&candidate_records, &group) {
            (None, None) => {
                members.fault("candidate_records", "is required, or group in its place");
            }
            (Some(_), Some(_)) => members.fault("group", "must not stand beside candidate_records"),
            _ => {}
        }
        members.finish(Some(Self {
            candidate_records,
            group,
            room,
            take_along_from,
            preview,
        }))
    }

    /// The candidate records the request names, or the members its group
    /// has now, of the organisation `transaction` acts for.
    async fn named(
        &self,
        transaction: &mut PgConnection,
    ) -> Result<Vec<CandidateRecordId>, sqlx::Error> {
        match self.group {
            Some(group) => groups::list_members(transaction, group).await,
            None => Ok(self.candidate_records.clone().unwrap_or_default()),
        }
    }

    /// Those [`named`](Self::named), none of which is erased until the
    /// transaction ends: it refuses a record that the organisation does not
    /// hold, and leaves out a member of its group erased meanwhile.
    async fn records(
        &self,
        transaction: &mut PgConnection,
    ) -> Result<Vec<CandidateRecordId>, ApiError> {
        let records = self.named(transaction).await?;
        let Some(group) = self.group else {
            refuse_unknown(transaction, "candidate_records", &records).await?;
            return Ok(records);
        };
        if groups::load(transaction, group).await?.is_none() {
            let unknown =
                InvalidField::new(json_pointer(&["group"]), format!("no group is {group}"));
            return Err(RequestError::Invalid(vec![unknown]).into());
        }
        let held = candidates::lock_held(transaction, &records).await?;
        Ok((records.into_iter())
            .filter(|record| held.contains(record))
            .collect())
    }

    /// The test of `examination`, where it may not take what the entries to
    /// take along from state.
    async fn read_test(
        &self,
        state: &ApiState,
        (organization, actor): (OrganizationId, Actor),
        examination: ExaminationId,
    ) -> Result<Option<ReadTest>, ApiError> {
        let Some(from) = self.take_along_from else {
            return Ok(None);
        };
        let (mut transaction, _) =
            authorized(state.pool(), organization, actor, Scope::EntriesWrite).await?;
        let records = self.named(&mut transaction).await?;
        let named = EntryQuery {
            candidate_records: Some(&records),
            ..EntryQuery::of(from)
        };
        taken_along::read_test(
            state,
            organization,
            transaction,
            (from, examination),
            &named,
        )
        .await
    }

    /// Gives `added`, entries just added to `to`, what the entries to take
    /// along from state, each of which the assignments of `actor` must cover.
    async fn take_along(
        &self,
        transaction: &mut PgConnection,
        actor: Actor,
        to: &Examination,
        test: Option<&ReadTest>,
        added: &mut [Entry],
    ) -> Result<Vec<LeftOut>, ApiError> {
        let Some(from) = self.take_along_from else {
            return Ok(Vec::new());
        };
        let from = examinations::load(transaction, from)
            .await?
            .filter(|from| from.id != to.id)
            .ok_or_else(|| no_other("/take_along_from", from))?;
        let records: Vec<_> = added.iter().map(|entry| entry.candidate_record).collect();
        let named = EntryQuery {
            candidate_records: Some(&records),
            ..EntryQuery::of(from.id)
        };
        let former = super::list(transaction, &named).await?;
        let covered = assignments::coverage(transaction, actor, from.id).await?;
        for entry in &former {
            covered.require(entry.room.as_deref())?;
        }
        taken_along::take_along(transaction, (&from, to), test, &former, added).await
    }

    /// Refuses `actor` the request, which names `records`, when their
    /// assignments do not cover one that `examination` holds no entry of
    /// yet: entered in an examination of their own, it would be theirs to
    /// read. The refusal of a group says no more than that it holds one.
    async fn refuse_uncovered(
        &self,
        transaction: &mut PgConnection,
        actor: Actor,
        examination: ExaminationId,
        records: &[CandidateRecordId],
    ) -> Result<(), ApiError> {
        let named = EntryQuery {
            candidate_records: Some(records),
            ..EntryQuery::of(examination)
        };
        let entered: HashSet<CandidateRecordId> = super::list(transaction, &named)
            .await?
            .into_iter()
            .map(|entry| entry.candidate_record)
            .collect();
        let new: Vec<_> = records
            .iter()
            .copied()
            .filter(|record| !entered.contains(record))
            .collect();
        if covers_records(transaction, actor, &new).await? {
            return Ok(());
        }
        if self.group.is_none() {
            return Err(assignments::not_assigned());
        }
        let detail = "the group holds candidate records no assignment of the staff member covers";
        let group = InvalidField::new(json_pointer(&["group"]), detail);
        Err(ApiError::new(Code::NotAssigned, detail).with_errors([ProblemEntry::from(group)]))
    }
}

/// The entries one request added, or, for a repeat with the idempotency
/// key of a request that completed, which adds none, the entries of the
/// candidate records it names, or of the members its group has now, as they
/// now stand.
#[derive(Default, Serialize, ToSchema)]
pub(crate) struct AddedEntries {
    /// Each entry added, none for a candidate record entered already; for a
    /// repeat, each entry of a candidate record the request names, or of a
    /// member of its group.
    added: Vec<EntryView>,
    /// What the entries to take along from state and the test of this
    /// examination does not take, so that no entry added states it; for a
    /// repeat, nothing.
    left_out: Vec<LeftOut>,
    /// How many of the candidates have an entry that is withdrawn, which it
    /// stays.
    withdrawn: usize,
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries",
    operation_id = "add_entries",
    tag = "examinations",
    summary = "Enter candidate records",
    description = "Enters in the examination, once, each candidate record the request names, or each that belongs to \
                   the group it names, in the room it names, if any; a later change to the group leaves the entries \
                   as they are. An entry added to a published examination receives its number and its access code, \
                   which the answer discloses once, where a download of the access codes would. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator enters \
                   candidates in no room or in one they are assigned to; and in any examination, no candidate record \
                   their list of candidate records leaves out. A group that holds one is refused whole, and `errors` \
                   names `/group`. With `take_along_from`, the entries added state what those of that examination \
                   do, but for what the test of this one does not take, which the answer names; with `preview`, \
                   the answer says so before anybody is entered, and discloses no access code.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = AddEntries, content_type = "application/json"),
    responses(
        (status = 200, description = "The entries added", body = AddedEntries),
        (status = 403, description = ENTRY_OR_ROOM_NOT_ASSIGNED),
        (status = 409, description = "The examination is closed or being closed: `examination_closed`; or what the entries take along, or the test that takes it, was changed meanwhile: `examination_changed`"),
        (status = 422, description = "The body names neither candidate records nor a group, or both, or one the organisation does not hold, or a room outside 1 to 100 characters, or takes along from what is no other examination of the organisation, or the item bank lacks the version of the examination's test, named as `/test_version`: `invalid_request`; or the examination is published and would have more than 999,999 entries: `too_many_entries`"),
        KernelProblems,
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn add(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<AddedEntries>, ApiError> {
    let PathId(examination) = named?;
    let once = key.of(members.fingerprint("add entries", &[examination.uuid().as_bytes()]));
    let request = AddEntries::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let test = request
        .read_test(&state, (organization, actor), examination)
        .await?;
    let is_preview = request.preview == Some(true);
    let work = async |transaction: &mut PgConnection| {
        let examination = examinations::lock(transaction, examination)
            .await?
            .ok_or_else(|| unknown(examination))?;
        refuse_closed(transaction, &examination).await?;
        if let Some(room) = &request.room {
            assignments::rooms_to_give(transaction, actor, examination.id)
                .await?
                .require(Some(room.as_str()))?;
        }
        let records = request.records(transaction).await?;
        request
            .refuse_uncovered(transaction, actor, examination.id, &records)
            .await?;
        let mut added = super::insert(
            transaction,
            organization,
            examination.id,
            &records,
            request.room.as_ref(),
        )
        .await?;
        let named = EntryQuery {
            candidate_records: Some(&records),
            state: Some(EntryState::Withdrawn),
            ..EntryQuery::of(examination.id)
        };
        let withdrawn = super::list(transaction, &named).await?.len();
        if added.is_empty() {
            return Ok(Changed::unchanged(Json(AddedEntries {
                withdrawn,
                ..AddedEntries::default()
            })));
        }
        let left_out = request
            .take_along(transaction, actor, &examination, test.as_ref(), &mut added)
            .await?;
        let events = added
            .iter()
            .map(|entry| Event {
                kind: EventType::EntryAdded,
                resource: entry.id.to_string(),
                state: json!({ "examination": examination.id, "state": entry.state }),
            })
            .collect();
        let added = if examination.state == ExaminationState::Published && !is_preview {
            issue(
                transaction,
                &state,
                (organization, actor),
                examination.id,
                added,
            )
            .await?
        } else {
            added
                .into_iter()
                .map(|entry| EntryView::new(entry, None))
                .collect()
        };
        Ok(Changed::new(
            Json(AddedEntries {
                added,
                left_out,
                withdrawn,
            }),
            AuditRecord::new("entry.add", &examination.id),
            events,
        ))
    };
    let access = Access::Scope(Scope::EntriesWrite);
    if is_preview {
        return preview(&state.database, organization, actor, access, work).await;
    }
    act_once(
        &state.database,
        organization,
        actor,
        access,
        &once,
        examination.to_string(),
        work,
        async |transaction| added_before(transaction, actor, examination, &request).await,
    )
    .await
}

/// The answer to a repeat of `request`, by which `actor` entered candidate
/// records in `examination`.
async fn added_before(
    transaction: &mut PgConnection,
    actor: Actor,
    examination: ExaminationId,
    request: &AddEntries,
) -> Result<Json<AddedEntries>, ApiError> {
    let records = request.records(transaction).await?;
    let named = EntryQuery {
        candidate_records: Some(&records),
        ..EntryQuery::of(examination)
    };
    // Of a record entered before in a room the request's assignments do not
    // cover, the first answer held nothing.
    let covered = assignments::coverage(transaction, actor, examination).await?;
    let room = request.room.as_ref().map(Room::as_str);
    let added: Vec<EntryView> = super::list(transaction, &named)
        .await?
        .into_iter()
        .filter(|entry| {
            let entered_in = entry.room.as_deref();
            entered_in == room || covered.covers(entered_in)
        })
        .map(|entry| EntryView::new(entry, None))
        .collect();
    let is_withdrawn = |entry: &&EntryView| entry.state == EntryState::Withdrawn;
    Ok(Json(AddedEntries {
        withdrawn: added.iter().filter(is_withdrawn).count(),
        added,
        left_out: Vec::new(),
    }))
}

/// `added`, entries just added to `examination`, which is published, by
/// `actor` of `organization`, each with the number and the access code it is
/// issued here.
pub(crate) async fn issue(
    transaction: &mut PgConnection,
    state: &ApiState,
    (organization, actor): (OrganizationId, Actor),
    examination: ExaminationId,
    added: Vec<Entry>,
) -> Result<Vec<EntryView>, ApiError> {
    let (ids, records): (Vec<_>, Vec<_>) = added
        .iter()
        .map(|entry| (entry.id, entry.candidate_record))
        .unzip();
    let mut issued = issue_codes(transaction, state, organization, examination, &ids).await?;
    let covered = assignments::coverage(transaction, actor, examination).await?;
    let scopes = held_scopes(transaction, actor).await?;
    let photos = photos::list_readable(transaction, &scopes, &records).await?;
    Ok(added
        .into_iter()
        .map(|entry| {
            let given = issued.remove(&entry.id).expect("an entry added is issued");
            EntryView::issued(entry, given, &covered, photos.as_ref())
        })
        .collect())
}

/// The candidate records of `entries` by their identifiers, when the scopes
/// `held` of the request let it read candidate records, and none otherwise.
pub(crate) async fn readable_records(
    transaction: &mut PgConnection,
    held: &[Scope],
    entries: &[Entry],
) -> Result<HashMap<CandidateRecordId, CandidateRecord>, sqlx::Error> {
    if !held.contains(&Scope::CandidatesRead) {
        return Ok(HashMap::new());
    }
    let named: Vec<_> = entries.iter().map(|entry| entry.candidate_record).collect();
    let records = candidates::list(transaction, &CandidateQuery::of(&named)).await?;
    Ok(records
        .into_iter()
        .map(|record| (record.id, record))
        .collect())
}

/// The entries a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct EntryFilter {
    /// Only the entries in this state.
    #[param(value_type = Option<EntryState>, nullable = false)]
    state: Option<String>,
    /// Only the entries in this room.
    #[serde(default, deserialize_with = "deserialize_name")]
    #[param(nullable = false)]
    room: Option<String>,
    /// Only the entries, not withdrawn, that hold no score from elsewhere for
    /// the test outcome of this identifier, such as `SKD`.
    #[param(nullable = false)]
    without_outcome: Option<String>,
    /// Only the entry of the candidate with this reference, whose case
    /// counts, for a request with `candidates:read`.
    #[serde(default, deserialize_with = "deserialize_plain")]
    #[param(nullable = false)]
    reference: Option<String>,
    /// Only the entries of candidates who did not take this other
    /// examination: whose entry there is `absent` or `refused`, and one that
    /// the assignments of the staff member cover.
    #[param(value_type = Option<ExaminationId>, nullable = false)]
    absent_from: Option<String>,
}

impl EntryFilter {
    /// The state and the other examination asked for, or each invalid
    /// parameter.
    fn check(&self) -> Result<(Option<EntryState>, Option<ExaminationId>), Vec<InvalidField>> {
        let refused: Vec<_> = [
            ("room", &self.room),
            ("without_outcome", &self.without_outcome),
            ("reference", &self.reference),
        ]
        .into_iter()
        .filter_map(|(parameter, text)| filter_text(parameter, text.as_deref()).err())
        .collect();
        let absent_from = (self.absent_from.clone())
            .map(|from| member::identifier(&Value::from(from)))
            .transpose()
            .map_err(|detail| InvalidField::new("absent_from", detail));
        match (filter_state(self.state.clone()), absent_from) {
            (Ok(state), Ok(absent_from)) if refused.is_empty() => Ok((state, absent_from)),
            (state, absent_from) => Err((state.err().into_iter().flatten())
                .chain(refused)
                .chain(absent_from.err())
                .collect()),
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/entries",
    operation_id = "list_entries",
    tag = "examinations",
    summary = "List the entries of an examination",
    description = "The examination's entries, oldest first, a page at a time, limited to those in a state, in a \
                   room, without a score, of a reference, and of who did not take another examination, when given, \
                   each with the candidate's name and \
                   reference when the request also has `candidates:read`. In an examination with rooms, an \
                   invigilator or a coordinator who is not an administrator lists the entries their assignments \
                   cover alone.",
    params(("examination" = ExaminationId, Path, description = "The examination"), EntryFilter, PageQuery),
    responses(
        (status = 200, description = "A page of entries", body = Page<EntryView>),
        (status = 403, description = "the staff session or the platform credential lacks `examinations:read`, or, to limit the entries to a reference, `candidates:read`: `missing_scope`"),
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<EntryFilter>, QueryRejection>,
) -> Result<Json<Page<EntryView>>, ApiError> {
    let Query(filter) = filter?;
    let (page, (in_state, absent_from)) = page?.0.validate_with(filter.check())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    if filter.reference.is_some() {
        authorize(state.pool(), organization, actor, Scope::CandidatesRead).await?;
    }
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ExaminationsRead).await?;
    if examinations::load(&mut transaction, examination)
        .await?
        .is_none()
    {
        return Err(unknown(examination));
    }
    let covered = assignments::coverage(&mut transaction, actor, examination).await?;
    let rooms = covered.limited_to(filter.room);
    let absent_from = match absent_from {
        Some(from) => {
            let covered = assignments::coverage(&mut transaction, actor, from).await?;
            Some((from, covered.limited_to(None)))
        }
        None => None,
    };
    let rows = super::list(
        &mut transaction,
        &EntryQuery {
            state: in_state,
            rooms: rooms.as_deref(),
            without_outcome: filter.without_outcome.as_deref(),
            reference: filter.reference.as_deref(),
            absent_from: (absent_from.as_ref()).map(|(from, rooms)| (*from, rooms.as_deref())),
            page: Some(page),
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let page = page.page(rows, |entry| entry.id.uuid().as_u128());
    let records = readable_records(&mut transaction, &held, &page.data).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .map(|entry| {
                let record = records.get(&entry.candidate_record);
                EntryView::new(entry, record)
            })
            .collect(),
        next_cursor: page.next_cursor,
    }))
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/entries/{entry}",
    operation_id = "get_entry",
    tag = "examinations",
    summary = "Retrieve an entry",
    description = "The entry as a list of the examination's entries gives it, with the candidate's name and \
                   reference when the request also has `candidates:read`. In an examination with rooms, an \
                   invigilator or a coordinator who is not an administrator reads an entry their assignments cover \
                   alone.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
    ),
    responses(
        (status = 200, description = "The entry", body = EntryView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the entry changes"),
        )),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Tagged<EntryView>, ApiError> {
    let actor = authenticated.actor();
    let (mut transaction, held) = authorized(
        state.pool(),
        authenticated.organization(),
        actor,
        Scope::ExaminationsRead,
    )
    .await?;
    let found = super::load(&mut transaction, entry)
        .await?
        .filter(|found| found.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    assignments::require_entry(&mut transaction, actor, &found).await?;
    let records = readable_records(&mut transaction, &held, slice::from_ref(&found)).await?;
    transaction.commit().await?;
    let record = records.get(&found.candidate_record);
    Ok(tagged(EntryView::new(found, record)))
}

#[utoipa::path(
    delete,
    path = "/examinations/{examination}/entries/{entry}",
    operation_id = "delete_entry",
    tag = "examinations",
    summary = "Delete an entry of a draft",
    description = "Takes a candidate record off a draft, which can enter it again. An entry of a published \
                   examination is withdrawn instead. In an examination with rooms, an invigilator or a coordinator \
                   who is not an administrator deletes an entry their assignments cover, unless it is the last in a \
                   room and none of them is to the whole examination. With `If-Match`, it is deleted only as its \
                   client read it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the entry as the client read it; without it, the entry is deleted as it is"),
    ),
    responses(
        (status = 204, description = "The entry is deleted"),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The examination is published: `examination_published`; or it is closed: `examination_closed`"),
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn delete(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
    if_match: IfMatch,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated.actor();
    let read = if_match.given();
    change(
        &state.database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::EntriesWrite),
        async |transaction| {
            // Locked, so that no other removes a room meanwhile.
            let held_in = examinations::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            let locked = lock_entry(transaction, actor, examination, entry).await?;
            refuse_closed(transaction, &held_in).await?;
            if held_in.state == ExaminationState::Published {
                return Err(ApiError::new(
                    Code::ExaminationPublished,
                    format!(
                        "the examination {examination} is published, so its entries are withdrawn \
                         and not deleted"
                    ),
                ));
            }
            assignments::require_another_room(transaction, actor, &locked).await?;
            if let Some(read) = &read {
                read.check(&entity_tag(&EntryView::new(locked, None)))?;
            }
            photos::update_due(transaction, examination, Some(&[entry])).await?;
            super::delete(transaction, &[entry]).await?;
            let event = Event {
                kind: EventType::EntryDeleted,
                resource: entry.to_string(),
                state: json!({ "examination": examination }),
            };
            Ok(Changed::new(
                StatusCode::NO_CONTENT,
                AuditRecord::new("entry.delete", &entry),
                vec![event],
            ))
        },
    )
    .await
}

/// A change to an entry, as a JSON merge patch.
#[derive(Debug, ToSchema)]
#[schema(as = UpdateEntry)]
struct EntryChange {
    /// A merge patch of the values of context variables, as
    /// [`context_values_schema`] describes it.
    #[schema(schema_with = context_values_schema)]
    context_values: Option<Value>,
    /// A merge patch of the whole seconds the entry's attempt adds to each
    /// timed unit, as [`additional_seconds_schema`] describes it.
    #[schema(schema_with = additional_seconds_schema)]
    additional_seconds: Option<Value>,
    /// The room, of 1 to 100 characters, the entry's candidate sits in, or
    /// `null` for none; kept when omitted.
    #[schema(value_type = Option<String>, required = false, min_length = 1, max_length = 100)]
    room: Option<member::Change<Room>>,
}

/// The schema of [`EntryChange::context_values`].
fn context_values_schema() -> Object {
    values_patch_schema(
        "A merge patch of the values of context variables the entry's attempts start with in the place of \
         the examination's, by the variable's identifier: a value sets its variable's, and `null` removes \
         it, or, in place of the object, every one; at most 4,096 bytes of JSON and 100 values in all. They go \
         to the kernel, which learns no candidate's name, so none of them holds one.",
    )
}

/// The schema of the additional seconds of a change: `null`, or whole numbers
/// of seconds that fit a `u32`, or `null`, by unit.
fn additional_seconds_schema() -> Object {
    ObjectBuilder::new()
        .description(Some(
            "A merge patch of the whole seconds the entry's attempt adds to each timed unit of the test it \
             names, by the unit's identifier, in place of what its candidate's PNP document adds there: 0 to \
             4,294,967,295 seconds set a unit's, and `null` removes them, or, in place of the object, those \
             of every unit; up to 100 units in all. It changes only while no attempt of the entry has \
             started or is being started.",
        ))
        .schema_type(SchemaType::from_iter([Type::Object, Type::Null]))
        .property_names(Some(ObjectBuilder::new().schema_type(Type::String)))
        .additional_properties(Some(
            ObjectBuilder::new()
                .schema_type(SchemaType::from_iter([Type::Integer, Type::Null]))
                .minimum(Some(0))
                .maximum(Some(u32::MAX)),
        ))
        .build()
}

/// Reads the seconds of each timed unit, `null` for none.
fn seconds_by_unit(value: &Value) -> Result<BTreeMap<String, u32>, String> {
    if value.is_null() {
        return Ok(BTreeMap::new());
    }
    let fault = || {
        "must be an object of up to 100 whole numbers of seconds, each of 0 or more, by the \
         identifier of a timed unit, or null"
            .to_owned()
    };
    let units = value
        .as_object()
        .filter(|units| units.len() <= MAX_UNITS)
        .ok_or_else(fault)?;
    units
        .iter()
        .map(|(unit, seconds)| {
            let seconds = seconds
                .as_u64()
                .and_then(|seconds| u32::try_from(seconds).ok())
                .ok_or_else(fault)?;
            unit.parse::<provatia_qti::Identifier>()
                .map_err(|_| fault())?;
            Ok((unit.clone(), seconds))
        })
        .collect()
}

impl EntryChange {
    /// The request `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let context_values = context::read_patch(&mut members);
        let additional_seconds = members.optional(ADDITIONAL_SECONDS, |patch| {
            // What is no number of seconds is none whatever the entry holds.
            let mut given = Value::Null;
            provatia_api::merge_patch(&mut given, patch);
            seconds_by_unit(&given).map(|_| patch.clone())
        });
        let room = members.optional("room", member::removable(member::parsed));
        members.finish(Some(Self {
            context_values,
            additional_seconds,
            room,
        }))
    }

    /// The context values of `entry` once the change is made to them, or
    /// `None` when it makes none.
    ///
    /// # Errors
    ///
    /// Refuses values of no binding, or longer than an entry's bound,
    /// naming the member.
    fn context_values(&self, entry: &Entry) -> Result<Option<ContextValues>, ApiError> {
        let Some(merged) = &self.context_values else {
            return Ok(None);
        };
        entry
            .context_values
            .patched_within(merged, context::OF_ENTRY)
            .map(Some)
            .map_err(|error: ContextError| RequestError::Invalid(vec![error.field()]).into())
    }

    /// The additional seconds of `entry` once the change is made to them, or
    /// `None` when it makes none.
    ///
    /// # Errors
    ///
    /// Refuses what is no number of seconds, or too many units, naming the
    /// member.
    fn additional_seconds(&self, entry: &Entry) -> Result<Option<BTreeMap<String, u32>>, ApiError> {
        let Some(patch) = &self.additional_seconds else {
            return Ok(None);
        };
        let mut merged = json!(entry.additional_seconds);
        provatia_api::merge_patch(&mut merged, patch);
        let changed = seconds_by_unit(&merged).map_err(|detail| {
            let member = json_pointer(&[ADDITIONAL_SECONDS]);
            RequestError::Invalid(vec![InvalidField::new(member, detail)])
        })?;
        Ok(Some(changed))
    }

    /// Whether the change gives `entry` a value of a context variable or
    /// seconds of a timed unit it does not have, which the examination's
    /// test must then hold.
    fn gives_settings(&self, entry: &Entry) -> Result<bool, ApiError> {
        let held = entry.context_values.by_variable();
        let values = self.context_values(entry)?.is_some_and(|values| {
            values
                .by_variable()
                .iter()
                .any(|(variable, value)| held.get(variable) != Some(value))
        });
        let seconds = self.additional_seconds(entry)?.is_some_and(|seconds| {
            seconds
                .keys()
                .any(|unit| !entry.additional_seconds.contains_key(unit))
        });
        Ok(values || seconds)
    }
}

/// Asks the kernel for what the change `asked` of the settings of `entry`, of
/// `examination`, rests on, before the change, which holds no transaction
/// meanwhile: whether an unanswered start made the attempt, and the
/// description of the test version with the settings that name it, or `None`
/// where the change gives nothing that the test must hold.
async fn ask_kernel(
    state: &ApiState,
    (organization, actor): (OrganizationId, Actor),
    (examination, entry): (ExaminationId, EntryId),
    asked: &EntryChange,
) -> Result<Option<(ExaminationSettings, Arc<ContentDescription>)>, ApiError> {
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::EntriesWrite).await?;
    let read = examinations::load(&mut transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    let current = super::load(&mut transaction, entry)
        .await?
        .filter(|current| current.examination == examination)
        .ok_or_else(|| no_entry(examination, entry))?;
    refuse_closed(&mut transaction, &read).await?;
    transaction.commit().await?;
    unanswered_starts::settle(state, organization, &[entry]).await?;
    if !asked.gives_settings(&current)? {
        return Ok(None);
    }
    let described = read_description(state, organization, &read.settings).await?;
    Ok(Some((read.settings, described)))
}

#[utoipa::path(
    patch,
    path = "/examinations/{examination}/entries/{entry}",
    operation_id = "update_entry",
    tag = "examinations",
    summary = "Change an entry",
    description = "Changes the values of context variables an entry's attempts start with, in the place of the \
                   examination's for each variable it names, such as the subjects its candidate chose, and the \
                   seconds its attempt adds to each timed unit, until an attempt of it has started; and the room its \
                   candidate sits in, until the examination is closed. In an examination with rooms, an invigilator or a coordinator \
                   who is not an administrator changes an entry their assignments cover alone, and removes the last \
                   room of the examination only with an assignment to the whole of it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IfMatch,
    ),
    request_body(content = EntryChange, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The entry, changed", body = EntryView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the entry changes"),
        )),
        (status = 403, description = ENTRY_OR_ROOM_NOT_ASSIGNED),
        (status = 409, description = "The examination is closed or being closed: `examination_closed`; or the context values or the additional seconds change once an attempt of the entry has started, also where the kernel's answer to its start was lost, or while its start waits for the kernel: `attempt_started`; or the test that the change was checked against was changed meanwhile: `examination_changed`"),
        (status = 422, description = "A member is unknown or invalid, a value of a context variable is none, the values are longer than the bound, or the examination's test does not declare a variable, holds no such unit or gives it no time limit, or declares the variable otherwise than the value is, named as `/context_values/COHRT` or `/additional_seconds/P3`, or the item bank lacks the version of the examination's test, named as `/test_version`: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn update(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<EntryView>, ApiError> {
    let PathIds(examination, entry) = named?;
    let asked = EntryChange::read(patch)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let described = if asked.context_values.is_some() || asked.additional_seconds.is_some() {
        ask_kernel(&state, (organization, actor), (examination, entry), &asked).await?
    } else {
        None
    };
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::EntriesWrite),
        async |transaction| {
            // Whether an examination has rooms decides who reads its entries,
            // so of two changes of a room at once the second sees the first.
            let held = if asked.room.is_some() {
                examinations::lock(transaction, examination).await?
            } else {
                examinations::lock_shared(transaction, examination).await?
            };
            let held = held.ok_or_else(|| unknown(examination))?;
            refuse_closed(transaction, &held).await?;
            if let Some((read, _)) = &described {
                refuse_changed(&held, read)?;
            }
            let locked = lock_entry(transaction, actor, examination, entry).await?;
            if let Some(room) = &asked.room {
                assignments::require_room(transaction, actor, &locked, room.value()).await?;
            }
            if_match.check(&entity_tag(&EntryView::new(locked.clone(), None)))?;
            let mut records = Vec::new();
            let mut faults = Vec::new();
            let values = asked
                .context_values(&locked)?
                .filter(|values| *values != locked.context_values);
            let seconds = asked
                .additional_seconds(&locked)?
                .filter(|seconds| *seconds != locked.additional_seconds);
            // A start that has read them holds them while the kernel is asked
            // (`specs/platform/entries` "Settings changed before the start").
            if (values.is_some() || seconds.is_some())
                && (locked.attempts > 0
                    || !(super::list_starting(transaction, &[entry]).await?).is_empty())
            {
                return Err(ApiError::new(
                    Code::AttemptStarted,
                    format!(
                        "an attempt of the entry {entry} has started, or is starting, with the \
                         context and the time it was given then"
                    ),
                ));
            }
            if let Some(values) = values {
                if let Some((_, described)) = &described {
                    faults.extend(held::undeclared(described, &values, &[]));
                }
                super::update_context_values(transaction, entry, &values).await?;
                records.push(super::context_set(&locked, &values));
            }
            if let Some(seconds) = seconds {
                if let Some((_, described)) = &described {
                    faults.extend(held::untimed(described, &seconds, &[]));
                }
                super::update_additional_seconds(transaction, entry, &seconds).await?;
                let changes = field_change::between(
                    &json!({ ADDITIONAL_SECONDS: locked.additional_seconds }),
                    &json!({ ADDITIONAL_SECONDS: seconds }),
                    &|_| true,
                );
                records.push(AuditRecord::new(SET_ADDITIONAL_TIME, &entry).naming(changes));
            }
            if !faults.is_empty() {
                return Err(RequestError::Invalid(faults).into());
            }
            if let Some(room) = &asked.room {
                let room = room.value();
                if super::update_room(transaction, entry, room).await? {
                    records.push(AuditRecord::new(SET_ROOM, &entry));
                }
                let given = [room.map(Room::as_str)];
                closing::queue_after_rooms_given(transaction, &held, given).await?;
            }
            if records.is_empty() {
                return Ok(Changed::unchanged(tagged(EntryView::new(locked, None))));
            }
            let changed = tagged(read_entry(transaction, examination, entry).await?);
            Ok(Changed::of_each(changed, records, Vec::new()))
        },
    )
    .await
}
