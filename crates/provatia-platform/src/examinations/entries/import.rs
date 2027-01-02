//! A list of candidates of an examination, such as those who passed an
//! earlier stage (`specs/platform/entries` "List of candidates"): each is
//! named by their reference, entered unless they are, and given the room, the
//! values of context variables, and the scores from elsewhere beside it, all
//! in one transaction.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use axum::extract::State;
use provatia_api::{
    EntityTag, IfMatch, InvalidField, Members, RequestError, Tagged, json_pointer, member,
};
use provatia_authoring::CohortScore;
use provatia_kernel_client::ContentDescription;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::MAX_RECORDS_ENTERED;
use super::given_scores::{self, GivenScore, GivenScores};
use super::{Entry, EntryQuery, EntryState, SET_ROOM};
use crate::access::Scope;
use crate::admission::unanswered_starts;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, authorized, change_from_list};
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::candidates::endpoints::require_records;
use crate::candidates::{
    self, CandidateName, CandidateRecord, CandidateReference, NewCandidateRecord,
};
use crate::examinations::context::{self, ContextValues};
use crate::examinations::endpoints::{refuse_closed, unknown};
use crate::examinations::offered_test::{read_description, refuse_changed};
use crate::examinations::publication::issue_codes;
use crate::examinations::{
    self, Examination, ExaminationSettings, ExaminationState, closing, held, needs,
};
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::marking::corrections;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::staff::assignments::{self, Room};
use crate::state::ApiState;

/// A candidate of a list.
#[derive(Debug, ToSchema)]
struct ListedCandidate {
    /// The candidate's reference, of 1 to 100 characters, which no other
    /// candidate of the list has.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    reference: CandidateReference,
    /// The candidate's name: that of the candidate record with the reference,
    /// or of the one to create, which needs it.
    #[schema(value_type = Option<String>, nullable = false, min_length = 1, max_length = 200)]
    name: Option<CandidateName>,
    /// The room, of 1 to 100 characters, the candidate sits in; kept when
    /// omitted.
    #[schema(value_type = Option<String>, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
    /// Values of context variables, by the variable's identifier, as a change
    /// of the entry takes them.
    #[schema(value_type = Option<BTreeMap<String, provatia_api::QtiValue>>, nullable = false)]
    context_values: Option<Value>,
    /// Scores from elsewhere, by the test outcome's identifier: each a number,
    /// or `null` for a candidate who has none.
    #[schema(value_type = Option<BTreeMap<String, Option<f64>>>, nullable = false)]
    outcomes: Option<BTreeMap<String, Value>>,
}

/// A list of candidates of an examination.
#[derive(Debug, ToSchema)]
struct CandidateList {
    /// The candidates, 1 to 1,000.
    #[schema(min_items = 1, max_items = 1000)]
    candidates: Vec<ListedCandidate>,
    /// Why the scores change, of 1 to 2,000 characters, none a control
    /// character but tabs and line breaks: required where the list replaces a
    /// score of an entry whose results are released.
    #[schema(min_length = 1, max_length = 2000, nullable = false)]
    reason: Option<String>,
    /// With `true`, the answer says what the list would do, and nothing
    /// changes.
    #[schema(nullable = false)]
    preview: Option<bool>,
}

impl CandidateList {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut place = 0;
        let candidates = members.required_each("candidates", 1..=MAX_RECORDS_ENTERED, |listed| {
            let reference = listed.required("reference", member::parsed::<CandidateReference>);
            if let Some(named) = &reference
                && let Some(earlier) = places.insert(named.as_str().to_owned(), place)
            {
                let detail = format!("is the reference of /candidates/{earlier} too");
                listed.fault("reference", &detail);
            }
            place += 1;
            let name = listed.optional("name", member::parsed);
            let room = listed.optional("room", member::parsed);
            let context_values = listed.optional("context_values", |value| {
                (value.is_object().then(|| value.clone()))
                    .ok_or_else(|| "must be an object of values by context variable".to_owned())
            });
            let outcomes = listed.optional_by_name("outcomes", |value| Ok(value.clone()));
            Some(ListedCandidate {
                reference: reference?,
                name,
                room,
                context_values,
                outcomes,
            })
        });
        let reason = members.optional("reason", corrections::reason);
        let preview = members.optional("preview", member::boolean);
        members.finish(candidates.map(|candidates| Self {
            candidates,
            reason,
            preview,
        }))
    }
}

/// What a list did with the candidates of an examination, or would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TakenList {
    /// The candidates it entered.
    entered: usize,
    /// Those of them whose candidate record it created.
    registered: usize,
    /// The candidates whose entry was as the list gives it.
    unchanged: usize,
    /// The candidates whose entry is withdrawn, which it stays.
    withdrawn: usize,
    /// The entries whose results are released of which it replaces a score.
    released: usize,
    /// Each entry it changed, in the order of the list.
    changes: Vec<ReplacedEntry>,
}

/// An entry that a list changed, as it was before.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ReplacedEntry {
    /// The candidate's reference.
    reference: String,
    /// The room, or `null` for none.
    #[schema(required = true)]
    room: Option<String>,
    /// The values of context variables, by the variable's identifier.
    #[schema(value_type = BTreeMap<String, provatia_api::QtiValue>)]
    context_values: Map<String, Value>,
    /// The scores from elsewhere, by the test outcome's identifier.
    outcomes: BTreeMap<String, Option<f64>>,
}

impl ReplacedEntry {
    /// `entry`, of the candidate with `reference`, as it is.
    fn of(reference: &CandidateReference, entry: &Entry) -> Self {
        Self {
            reference: reference.as_str().to_owned(),
            room: entry.room.clone(),
            context_values: entry.context_values.to_members(),
            outcomes: given_scores::numbers(&entry.outcomes),
        }
    }
}

/// The tag of what `entered` found of each candidate of `list`: nothing of one
/// whom the list entered.
fn entity_tag(list: &CandidateList, entered: &Entered) -> EntityTag {
    let found: Vec<Option<ReplacedEntry>> = (list.candidates.iter().zip(&entered.entries))
        .map(|(listed, entry)| {
            let is_added = entered.added.contains(&entry.id);
            (!is_added).then(|| ReplacedEntry::of(&listed.reference, entry))
        })
        .collect();
    EntityTag::of_value(&found)
}

/// `field`, at fault in the candidate at `place` of the list.
fn within(place: usize, field: &InvalidField) -> InvalidField {
    let candidate = json_pointer(&["candidates", &place.to_string()]);
    InvalidField::new(format!("{candidate}{}", field.field), field.detail.clone())
}

/// The fault `detail` of the member `name` of the candidate at `place`.
fn fault(place: usize, name: &str, detail: &str) -> InvalidField {
    within(place, &InvalidField::new(json_pointer(&[name]), detail))
}

/// Refuses the list for `faults`, unless there are none.
fn refuse(faults: Vec<InvalidField>) -> Result<(), ApiError> {
    if faults.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/import",
    operation_id = "import_entries",
    tag = "examinations",
    summary = "Give an examination a list of candidates",
    description = "Enters each candidate of the list who is not entered, creating the candidate record of a reference \
                   without one, and gives each entry the room, the values of context variables, and the scores from \
                   elsewhere that the list states for it, as a change of that entry does. What the list leaves out \
                   stays as it is. A list with a fault is refused whole. The access codes of those it enters are read \
                   as those of the others are. The results of completed attempts are computed again within a minute, \
                   or as soon as the kernel answers. The same list again changes nothing. A list that was looked at \
                   with `preview` is taken as it was looked at with the `ETag` of that answer as `If-Match`: it is \
                   refused whole where a candidate was entered since, or their room, values, or scores changed.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the answer to the list with `preview`; without it, the list is taken whatever changed since"),
    ),
    request_body(content = CandidateList, content_type = "application/json"),
    responses(
        (status = 200, description = "What the list did, or would do", body = TakenList, headers(
            ("ETag" = String, description = "The entity tag of what the list found of its candidates, on which it is taken"),
        )),
        (status = 403, description = "the staff session or the platform credential lacks `candidates:write` or `entries:write`, or, to give a score, `results:write`: `missing_scope`; or no assignment of the staff member covers the entry, in an examination with rooms, or the room that the request gives an entry without one: `not_assigned`"),
        (status = 409, description = "The examination is closed or being closed, and the list enters a candidate or changes a room or a value of a context variable: `examination_closed`; or the test or the cohort scores that the list was checked against were changed meanwhile: `examination_changed`"),
        (status = 422, description = "The list names a reference twice, a candidate by another name than their candidate record holds, or one without a candidate record by none, or gives a value that a change of the entry is refused for, one of a context variable once an attempt of the entry has started included, each named by its place, such as `/candidates/2/outcomes/SKD`; or it replaces a score of an entry whose results are released, and states no reason; or the item bank lacks the version of the examination's test, named as `/test_version`: `invalid_request`; or the examination is published and would have more than 999,999 entries: `too_many_entries`"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["candidates:write", "entries:write"]),
        ("platform_credential" = ["candidates:write", "entries:write"]),
    ),
)]
pub(crate) async fn import(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<ExaminationId>, ApiError>,
    if_match: IfMatch,
    members: Members<ApiError>,
) -> Result<Tagged<TakenList>, ApiError> {
    let PathId(examination) = named?;
    let if_match = if_match.given();
    let list = CandidateList::read(members)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let gives_scores = list
        .candidates
        .iter()
        .any(|listed| listed.outcomes.is_some());
    let gives_values = (list.candidates.iter()).any(|listed| listed.context_values.is_some());
    authorize(state.pool(), organization, actor, Scope::CandidatesWrite).await?;
    if gives_scores {
        authorize(state.pool(), organization, actor, Scope::ResultsWrite).await?;
    }
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::EntriesWrite).await?;
    let read = examinations::load(&mut transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    transaction.commit().await?;
    if gives_values {
        let references = list.references();
        let listed = (state.tenant(organization))
            .read(async |transaction| {
                super::list_by_references(transaction, examination, &references).await
            })
            .await?;
        unanswered_starts::settle(&state, organization, &listed).await?;
    }
    // Read before the change, which holds no transaction while the kernel is
    // asked.
    let is_checked = gives_scores || gives_values;
    let scores = if is_checked {
        let described = read_description(&state, organization, &read.settings).await?;
        let given_by = authenticated.staff_actor().to_string();
        list.check(&described, &read.settings.cohort_scores, &given_by)?
    } else {
        vec![GivenScores::new(); list.candidates.len()]
    };
    let work = async |transaction: &mut PgConnection| {
        take(
            transaction,
            &state,
            (organization, actor),
            (examination, is_checked.then_some(&read.settings)),
            if_match.as_ref(),
            &list,
            &scores,
        )
        .await
    };
    let access = Access::Scope(Scope::EntriesWrite);
    let is_preview = list.preview == Some(true);
    change_from_list(
        &state.database,
        organization,
        actor,
        access,
        is_preview,
        work,
    )
    .await
}

impl CandidateList {
    /// The reference of each candidate.
    fn references(&self) -> Vec<&str> {
        (self.candidates.iter())
            .map(|listed| listed.reference.as_str())
            .collect()
    }

    /// The scores of each candidate as the test `described`, of an examination
    /// that states `cohort_scores`, takes them, given by `given_by`; refuses
    /// each score and value of a context variable that it does not take.
    fn check(
        &self,
        described: &ContentDescription,
        cohort_scores: &[CohortScore],
        given_by: &str,
    ) -> Result<Vec<GivenScores>, ApiError> {
        let mut faults = Vec::new();
        let mut scores = Vec::new();
        for (place, listed) in self.candidates.iter().enumerate() {
            let values = listed
                .context_values
                .iter()
                .map(|values| ContextValues::default().patched_within(values, context::OF_ENTRY));
            for values in values {
                let refused = match values {
                    Ok(values) => held::undeclared(described, &values, &[]),
                    Err(error) => vec![error.field()],
                };
                faults.extend(refused.iter().map(|field| within(place, field)));
            }
            let mut given = GivenScores::new();
            for (outcome, value) in listed.outcomes.iter().flatten() {
                match needs::needed_value(described, outcome, value, cohort_scores) {
                    Ok(value) => {
                        let score = GivenScore {
                            value,
                            given_by: given_by.to_owned(),
                            reason: self.reason.clone(),
                        };
                        given.insert(outcome.clone(), score);
                    }
                    Err(detail) => {
                        let field = InvalidField::new(json_pointer(&["outcomes", outcome]), detail);
                        faults.push(within(place, &field));
                    }
                }
            }
            scores.push(given);
        }
        refuse(faults)?;
        Ok(scores)
    }
}

/// The candidates of a list, each entered in the examination.
struct Entered {
    /// The entry of each, in the order of the list, locked.
    entries: Vec<Entry>,
    /// The entries that the list added.
    added: HashSet<EntryId>,
    /// The candidate records that the list created.
    created: Vec<CandidateRecordId>,
}

/// Enters each candidate of `list` in `examination`, of the organisation
/// `organization`, which `transaction` acts for, unless they are, and creates
/// the candidate records there are not.
///
/// # Errors
///
/// Refuses `actor` a candidate whom their assignments do not cover, and then
/// names each candidate whose record holds another name, and each without a
/// record whom the list does not name.
async fn enter(
    transaction: &mut PgConnection,
    state: &ApiState,
    (organization, actor): (OrganizationId, Actor),
    examination: &Examination,
    list: &CandidateList,
) -> Result<Entered, ApiError> {
    let references = list.references();
    // Before the candidate records, as an erasure locks them (docs/platform.md,
    // "Locks").
    super::lock_by_references(transaction, examination.id, &references).await?;
    let mut records = candidates::lock_by_references(transaction, &references).await?;
    let held = records.iter().map(|record| record.id).collect::<Vec<_>>();
    let entries = super::list(transaction, &entries_of(examination.id, &held)).await?;
    let entered: HashSet<CandidateRecordId> =
        entries.iter().map(|entry| entry.candidate_record).collect();
    let covered = assignments::coverage(transaction, actor, examination.id).await?;
    for entry in &entries {
        covered.require(entry.room.as_deref())?;
    }
    let others: Vec<_> = (held.iter().copied())
        .filter(|record| !entered.contains(record))
        .collect();
    require_records(transaction, actor, &others).await?;
    let seated: HashSet<CandidateRecordId> = (entries.iter())
        .filter(|entry| entry.room.is_some())
        .map(|entry| entry.candidate_record)
        .collect();
    let given = assignments::rooms_to_give(transaction, actor, examination.id).await?;

    let by_reference: HashMap<&str, &CandidateRecord> = (records.iter())
        .map(|record| (record.reference.as_str(), record))
        .collect();
    let mut faults = Vec::new();
    let mut unregistered = Vec::new();
    for (place, listed) in list.candidates.iter().enumerate() {
        let record = by_reference.get(listed.reference.as_str());
        match (record, &listed.name) {
            (Some(record), Some(name)) if record.name != name.as_str() => {
                let detail = "is not the name of the candidate record with the reference";
                faults.push(fault(place, "name", detail));
            }
            (None, None) => {
                let detail = "is required, since no candidate record has the reference";
                faults.push(fault(place, "name", detail));
            }
            (None, Some(name)) => unregistered.push(NewCandidateRecord {
                name,
                reference: &listed.reference,
                pnp_document: None,
            }),
            (Some(_), _) => {}
        }
        if let (Some(room), false) = (
            &listed.room,
            record.is_some_and(|record| seated.contains(&record.id)),
        ) {
            given.require(Some(room.as_str()))?;
        }
    }
    refuse(faults)?;
    let created = candidates::insert_each(transaction, organization, &unregistered).await?;
    let created_records = created.iter().map(|record| record.id).collect();
    records.extend(created);

    let mut by_reference: HashMap<&str, CandidateRecordId> = (records.iter())
        .map(|record| (record.reference.as_str(), record.id))
        .collect();
    let records: Vec<CandidateRecordId> = references
        .iter()
        .filter_map(|reference| by_reference.remove(reference))
        .collect();
    let missing: Vec<_> = (records.iter().copied())
        .filter(|record| !entered.contains(record))
        .collect();
    if !missing.is_empty() {
        refuse_closed(transaction, examination).await?;
    }
    let added = super::insert(transaction, organization, examination.id, &missing, None).await?;
    let added: Vec<EntryId> = added.iter().map(|entry| entry.id).collect();
    if examination.state == ExaminationState::Published && !added.is_empty() {
        issue_codes(transaction, state, organization, examination.id, &added).await?;
    }
    // An entry whose candidate record was given a reference of the list after
    // the first lock is not locked yet.
    let held: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    super::lock_each(transaction, &held).await?;
    let locked = super::list(transaction, &entries_of(examination.id, &records)).await?;
    let mut by_record: HashMap<CandidateRecordId, Entry> = locked
        .into_iter()
        .map(|entry| (entry.candidate_record, entry))
        .collect();
    Ok(Entered {
        entries: records
            .iter()
            .filter_map(|record| by_record.remove(record))
            .collect(),
        added: added.into_iter().collect(),
        created: created_records,
    })
}

/// The entries of `records` in `examination`.
fn entries_of(examination: ExaminationId, records: &[CandidateRecordId]) -> EntryQuery<'_> {
    EntryQuery {
        candidate_records: Some(records),
        ..EntryQuery::of(examination)
    }
}

/// Gives `examination`, of the organisation `organization`, which
/// `transaction` acts for, the candidates of `list`, each with the scores at
/// their place of `scores`. Where the list was checked against a test, the
/// settings that named it stand beside the examination. A list that would
/// change something is taken on what `if_match` names, if it is given.
async fn take(
    transaction: &mut PgConnection,
    state: &ApiState,
    (organization, actor): (OrganizationId, Actor),
    (examination, checked): (ExaminationId, Option<&ExaminationSettings>),
    if_match: Option<&IfMatch>,
    list: &CandidateList,
    scores: &[GivenScores],
) -> Result<Changed<Tagged<TakenList>>, ApiError> {
    let examination = examinations::lock(transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    if let Some(checked) = checked {
        refuse_changed(&examination, checked)?;
    }
    let of = (organization, actor);
    let entered = enter(transaction, state, of, &examination, list).await?;
    let Entered {
        entries,
        added,
        created,
    } = &entered;
    let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    let starting = super::list_starting(transaction, &ids).await?;
    let mut faults = Vec::new();
    let mut settings = Vec::new();
    let mut changed = Vec::new();
    let mut given = Vec::new();
    let mut taken = TakenList {
        entered: added.len(),
        registered: created.len(),
        unchanged: 0,
        withdrawn: (entries.iter())
            .filter(|entry| entry.state == EntryState::Withdrawn)
            .count(),
        released: 0,
        changes: Vec::new(),
    };
    for (place, ((listed, entry), scores)) in
        (list.candidates.iter().zip(entries).zip(scores)).enumerate()
    {
        let room = (listed.room.as_ref()).map_or(entry.room.as_deref(), |room| Some(room.as_str()));
        let patch = listed.context_values.clone().unwrap_or_else(|| json!({}));
        let values = match entry
            .context_values
            .patched_within(&patch, context::OF_ENTRY)
        {
            Ok(values) => values,
            Err(error) => {
                faults.push(within(place, &error.field()));
                continue;
            }
        };
        let is_chosen_anew = values != entry.context_values;
        if is_chosen_anew && (entry.attempts > 0 || starting.contains(&entry.id)) {
            let detail = "changes only until an attempt of the entry starts";
            faults.push(fault(place, "context_values", detail));
        }
        let is_moved = room != entry.room.as_deref();
        let is_set = is_chosen_anew || is_moved;
        let scores = given_scores::changed(&entry.outcomes, scores);
        if !added.contains(&entry.id) {
            changed.extend(is_chosen_anew.then(|| super::context_set(entry, &values)));
            changed.extend(is_moved.then(|| AuditRecord::new(SET_ROOM, &entry.id)));
            if is_set || !scores.is_empty() {
                taken
                    .changes
                    .push(ReplacedEntry::of(&listed.reference, entry));
            } else {
                taken.unchanged += 1;
            }
        }
        taken.released += usize::from(entry.needs_reason(&scores));
        if is_set {
            settings.push((entry.id, room, values));
        }
        if !scores.is_empty() {
            given.push((entry.id, scores));
        }
    }
    refuse(faults)?;
    let tag = entity_tag(list, &entered);
    let is_held = added.is_empty() && settings.is_empty() && given.is_empty();
    if_match.map_or(Ok(()), |if_match| if_match.check_put(&tag, is_held))?;
    if !settings.is_empty() {
        refuse_closed(transaction, &examination).await?;
    }
    if taken.released > 0 && list.reason.is_none() && list.preview != Some(true) {
        refuse(vec![given_scores::no_reason()])?;
    }
    super::update_settings(transaction, &settings).await?;
    super::update_given_scores(transaction, &given, Duration::ZERO).await?;
    let rooms = settings.iter().map(|(_, room, _)| *room);
    closing::queue_after_rooms_given(transaction, &examination, rooms).await?;
    let trail = (!added.is_empty())
        .then(|| AuditRecord::new("entry.add", &examination.id))
        .into_iter()
        .chain((created.iter()).map(|record| AuditRecord::new("candidate.create", record)))
        .chain(changed)
        .chain((given.iter()).map(|(entry, scores)| given_scores::supplied(entry, scores)))
        .collect();
    let events = events_of(examination.id, &entered);
    Ok(Changed::of_each(Tagged::new(tag, taken), trail, events))
}

/// The events of the candidate records created, and of the entries added to
/// `examination`.
fn events_of(examination: ExaminationId, entered: &Entered) -> Vec<Event> {
    let created = entered.created.iter().map(|record| Event {
        kind: EventType::CandidateCreated,
        resource: record.to_string(),
        state: json!({}),
    });
    let added = (entered.entries.iter())
        .filter(|entry| entered.added.contains(&entry.id))
        .map(|entry| Event {
            kind: EventType::EntryAdded,
            resource: entry.id.to_string(),
            state: json!({ "examination": examination, "state": entry.state }),
        });
    created.chain(added).collect()
}
