//! Incidents: what an invigilator or a proctoring service records of an
//! entry, of a room, or of a whole examination while it is held or after it.
//! Nothing changes an incident but the renaming of its room, and it goes with
//! its entry or its examination. The module owns the table `incidents`.

use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{
    InvalidField, Members, Page, PageQuery, PageRequest, RequestError, ResourceIdError, member,
};
use provatia_kernel_client::AttemptId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, QueryBuilder};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change_once};
use crate::api::idempotency::{IdempotencyKey, Once, recorded};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, ENTRY_NOT_ASSIGNED};
use crate::api::{Created, created};
use crate::database::{Database, read_time};
use crate::examinations::endpoints::{found, unknown};
use crate::examinations::entries::endpoints::{lock_entry, readable_records};
use crate::examinations::entries::{self, EntryQuery};
use crate::examinations::{self, rooms};
use crate::id::{EntryId, ExaminationId, IncidentId, OrganizationId};
use crate::kernel::HeldIdentifier;
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::staff::assignments::{self, Room};

/// What an incident is recorded of.
#[derive(Debug, Clone)]
enum Concerned {
    Entry(EntryId),
    /// Everybody in a room.
    Room(Room),
    /// Everybody in the examination.
    Everybody,
}

/// An incident, as the API writes it. It is removed with its entry, or, of a
/// room or of the whole examination, with that examination. Its text may hold
/// personal data, so neither the audit trail nor the event log holds it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct Incident {
    /// Its identifier.
    #[sqlx(rename = "incident_id")]
    pub(crate) id: IncidentId,
    /// The entry it is recorded of, unless it concerns a room or the whole
    /// examination.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[sqlx(rename = "entry_id")]
    #[schema(value_type = EntryId, required = false)]
    pub(crate) entry: Option<EntryId>,
    /// The room it is recorded of. An incident with neither an entry nor a
    /// room concerns the whole examination.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) room: Option<String>,
    /// The entry's attempt open when it occurred, in the kernel, if one was.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[sqlx(rename = "attempt_id", try_from = "HeldIdentifier")]
    #[schema(value_type = crate::id::AttemptId, required = false)]
    pub(crate) attempt: Option<AttemptId>,
    /// What happened.
    pub(crate) text: String,
    /// How grave it is, from 0 to 1, if its recorder rated it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0, maximum = 1)]
    pub(crate) severity: Option<f64>,
    /// Its recorder's code for its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) code: Option<String>,
    /// When it occurred.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) occurred_at: OffsetDateTime,
    /// The staff member or the platform credential that recorded it.
    #[schema(value_type = String)]
    #[sqlx(flatten)]
    pub(crate) recorder: Actor,
    /// When it was recorded.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) recorded_at: OffsetDateTime,
}

/// An incident as a list of them gives it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ListedIncident {
    /// The incident.
    #[serde(flatten)]
    incident: Incident,
    /// The name of its entry's candidate, for a request with
    /// `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// The reference of its entry's candidate, for a request with
    /// `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reference: Option<String>,
}

/// The columns of an [`Incident`], named `incident`.
macro_rules! columns {
    () => {
        "incident.incident_id, incident.entry_id, incident.room, incident.attempt_id,
         incident.text, incident.severity, incident.code, incident.recorder AS actor,
         incident.recorder_id AS actor_id,
         incident.occurred_at, incident.recorded_at"
    };
}

/// Records `given` of `concerned` in `examination`, of the organisation
/// `organization`, which `transaction` acts for, with the attempt of an
/// entry open when it occurred, and returns the incident. The
/// time of the request is the database's, by whose clock an attempt is
/// recorded as open and as completed, and no incident occurred after it.
async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    (examination, concerned): (ExaminationId, &Concerned),
    given: &RecordIncident,
    recorder: Actor,
) -> Result<Incident, sqlx::Error> {
    let (entry, room) = match concerned {
        Concerned::Entry(entry) => (Some(entry), None),
        Concerned::Room(room) => (None, Some(room.as_str())),
        Concerned::Everybody => (None, None),
    };
    sqlx::query_as(concat!(
        "INSERT INTO incidents AS incident
             (organization_id, incident_id, entry_id, attempt_id, text, severity, code, recorder,
              recorder_id, occurred_at, recorded_at, examination_id, room)
         VALUES ($1, $2, $3,
                 (SELECT attempt_id FROM entry_attempts
                  WHERE entry_id = $3 AND admitted_at <= least($9, now())
                    AND (completed_at IS NULL OR completed_at >= least($9, now()))
                  ORDER BY admitted_at DESC LIMIT 1),
                 $4, $5, $6, $7, $8, least($9, now()), now(), $10, $11)
         RETURNING ",
        columns!()
    ))
    .bind(organization)
    .bind(IncidentId::generate())
    .bind(entry)
    .bind(&given.text)
    .bind(given.severity)
    .bind(&given.code)
    .bind(recorder.kind())
    .bind(recorder.id())
    .bind(given.occurred_at)
    .bind(examination)
    .bind(room)
    .fetch_one(transaction)
    .await
}

/// The incident `incident`, of the organisation `transaction` acts for, or
/// `None`.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    incident: IncidentId,
) -> Result<Option<Incident>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM incidents AS incident WHERE incident.incident_id = $1"
    ))
    .bind(incident)
    .fetch_optional(transaction)
    .await
}

/// Which incidents a list holds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IncidentQuery<'a> {
    /// The examination they were recorded in.
    pub(crate) examination: ExaminationId,
    /// Only those of this entry, if given.
    pub(crate) entry: Option<EntryId>,
    /// Only those of these rooms, of the entries in one, and of the whole
    /// examination, if given.
    pub(crate) rooms: Option<&'a [String]>,
    /// The page, or every incident when `None`.
    pub(crate) page: Option<PageRequest>,
}

/// The incidents `query` names, of the organisation `transaction` acts for,
/// in the order of the times they occurred, then of their identifiers. A
/// page starts after the incident its cursor names. The statement holds the
/// conditions given alone, so that its plan is one for them.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    query: &IncidentQuery<'_>,
) -> Result<Vec<Incident>, sqlx::Error> {
    let mut statement = QueryBuilder::new(concat!(
        "SELECT ",
        columns!(),
        " FROM incidents AS incident WHERE incident.examination_id = "
    ));
    statement.push_bind(query.examination);
    if let Some(entry) = query.entry {
        statement.push(" AND incident.entry_id = ").push_bind(entry);
    }
    if let Some(rooms) = query.rooms {
        statement
            .push(
                " AND (incident.entry_id IS NULL
                       AND (incident.room IS NULL OR incident.room = ANY(",
            )
            .push_bind(rooms)
            .push(
                ")) OR incident.entry_id IN (SELECT entry_id FROM entries WHERE examination_id = ",
            )
            .push_bind(query.examination)
            .push(" AND room = ANY(")
            .push_bind(rooms)
            .push(")))");
    }
    if let Some(after) = query.page.and_then(PageRequest::after) {
        statement
            .push(
                " AND (incident.occurred_at, incident.incident_id) >
                      (SELECT occurred_at, incident_id FROM incidents WHERE incident_id = ",
            )
            .push_bind(after)
            .push(")");
    }
    statement.push(" ORDER BY incident.occurred_at, incident.incident_id");
    if let Some(page) = query.page {
        statement.push(" LIMIT ").push_bind(page.rows_to_fetch());
    }
    statement.build_query_as().fetch_all(transaction).await
}

/// The entries of `examination`, of the organisation `transaction` acts for,
/// of which an incident is recorded.
pub(crate) async fn list_entries(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let entries: Vec<EntryId> = sqlx::query_scalar(
        "SELECT DISTINCT entry_id FROM incidents
         WHERE examination_id = $1 AND entry_id IS NOT NULL",
    )
    .bind(examination)
    .fetch_all(transaction)
    .await?;
    Ok(entries.into_iter().collect())
}

/// The incidents of `examination`, of the organisation `transaction` acts
/// for, that concern everybody in `room`, or in none: those of that room and
/// of the whole examination, in the order of the times they occurred.
pub(crate) async fn list_shared(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    room: Option<&str>,
) -> Result<Vec<Incident>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM incidents AS incident
         WHERE incident.examination_id = $1 AND incident.entry_id IS NULL
           AND (incident.room IS NULL OR incident.room = $2)
         ORDER BY incident.occurred_at, incident.incident_id"
    ))
    .bind(examination)
    .bind(room)
    .fetch_all(transaction)
    .await
}

/// Gives each incident of the first room of one of `names` of `examination`,
/// of the organisation `transaction` acts for, the second.
pub(crate) async fn rename_rooms(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    names: &[(&Room, &Room)],
) -> Result<(), sqlx::Error> {
    let (from, to): (Vec<&str>, Vec<&str>) =
        (names.iter().map(|(from, to)| (from.as_str(), to.as_str()))).unzip();
    sqlx::query(
        "UPDATE incidents AS incident SET room = renamed.new_name
         FROM unnest($2::text[], $3::text[]) AS renamed (name, new_name)
         WHERE incident.examination_id = $1 AND incident.entry_id IS NULL
           AND incident.room = renamed.name",
    )
    .bind(examination)
    .bind(from)
    .bind(to)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The characters the text of an incident holds at most.
const MAX_TEXT_CHARACTERS: usize = 2_000;

/// The characters an incident's code holds at most.
const MAX_CODE_CHARACTERS: usize = 100;

/// How far the clock of a client, such as a proctoring service, may be ahead:
/// an incident that occurred so much later than its request occurred with it.
const CLOCK_TOLERANCE: Duration = Duration::minutes(1);

/// A request to record an incident.
#[derive(Debug, ToSchema)]
struct RecordIncident {
    /// What happened, in 1 to 2,000 characters, none a control character but
    /// tabs and line breaks.
    #[schema(min_length = 1, max_length = 2000)]
    text: String,
    /// When it occurred, the time of the request when omitted. A time up to a
    /// minute later, as by a clock that is ahead, is that of the request.
    #[schema(value_type = String, format = DateTime, required = false, nullable = false)]
    occurred_at: Option<OffsetDateTime>,
    /// How grave it is, from 0 to 1.
    #[schema(required = false, nullable = false, minimum = 0, maximum = 1)]
    severity: Option<f64>,
    /// The recorder's code for its kind, such as `second_person`, of 1 to
    /// 100 characters, none a control character.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 100)]
    code: Option<String>,
}

impl RecordIncident {
    /// What `members` hold of the incident, for a request made at `now`.
    fn read(members: &mut Members<ApiError>, now: OffsetDateTime) -> Option<Self> {
        let text = members.required("text", |value| member::lines(value, MAX_TEXT_CHARACTERS));
        let occurred_at = members.optional("occurred_at", |value| {
            let occurred_at = member::rfc3339_time(value)?;
            if occurred_at <= now + CLOCK_TOLERANCE {
                Ok(occurred_at)
            } else {
                Err("must not be later than the request".to_owned())
            }
        });
        let severity = members.optional("severity", severity);
        let code = members.optional("code", |value| member::line(value, MAX_CODE_CHARACTERS));
        Some(Self {
            text: text?,
            occurred_at,
            severity,
            code,
        })
    }
}

/// A request to record an incident of a room, or of the whole examination.
#[derive(Debug, ToSchema)]
struct RecordSharedIncident {
    /// The room it concerns, one of the examination, of 1 to 100 characters;
    /// the whole examination when omitted.
    #[schema(value_type = Option<String>, required = false, nullable = false, min_length = 1, max_length = 100)]
    room: Option<Room>,
    /// What happened.
    #[schema(inline)]
    #[serde(flatten)]
    incident: RecordIncident,
}

impl RecordSharedIncident {
    /// The request `members` hold, made at `now`.
    fn read(mut members: Members<ApiError>, now: OffsetDateTime) -> Result<Self, ApiError> {
        let room = members.optional("room", member::parsed);
        let incident = RecordIncident::read(&mut members, now);
        members.finish(incident.map(|incident| Self { room, incident }))
    }
}

/// The severity `value` holds, a number from 0 to 1.
fn severity(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|severity| (0.0..=1.0).contains(severity))
        .ok_or_else(|| "must be a number from 0 to 1".to_owned())
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/incidents",
    operation_id = "record_incident",
    tag = "invigilation",
    summary = "Record an incident",
    description = "Records what happened to an entry, in an examination of any state, a closed one included, with \
                   who records it and the entry's attempt open at the time it occurred. An incident is never \
                   changed or deleted: another corrects it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body(content = RecordIncident, content_type = "application/json"),
    responses(
        (status = 201, description = "The incident", body = Incident, headers(
            ("Location" = String, description = "The path of the record of the entry, which lists the incident"),
        )),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 422, description = "The text is missing, a member is outside its bounds or holds a control character, or the time is more than a minute later than the request: `invalid_request`"),
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn record(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathIds<ExaminationId, EntryId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Created<Incident>, ApiError> {
    let PathIds(examination, entry) = named?;
    let once = key.of(members.fingerprint(
        "record incident",
        &[examination.uuid().as_bytes(), entry.uuid().as_bytes()],
    ));
    let mut members = members;
    let given = RecordIncident::read(&mut members, read_time(database.pool()).await?);
    let given = members.finish(given)?;
    let of = (examination, Concerned::Entry(entry));
    let incident = record_once(&database, &authenticated, &once, of, &given).await?;
    let read_at = format!("/v1/examinations/{examination}/entries/{entry}/record");
    Ok(created(read_at, incident))
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/incidents",
    operation_id = "record_shared_incident",
    tag = "invigilation",
    summary = "Record an incident of a room or an examination",
    description = "Records what happened to everybody in the room the request names or, where it names none, in the \
                   whole examination, such as a power cut, once for all of them: the report, and the record of \
                   each entry it concerns, list it. The examination may be of any state, a closed one included. \
                   An invigilator or a coordinator who is not an administrator records it of a room they are \
                   assigned to, in an examination with rooms. An incident is never changed or deleted: another \
                   corrects it. What concerns one candidate is recorded of their entry, with which it is erased.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
    ),
    request_body(content = RecordSharedIncident, content_type = "application/json"),
    responses(
        (status = 201, description = "The incident", body = Incident, headers(
            ("Location" = String, description = "The path of the incidents of the examination"),
        )),
        (status = 403, description = "no assignment of the staff member covers the room, or, where the request names none, every room, in an examination with rooms: `not_assigned`"),
        (status = 422, description = "The examination has no such room, the text is missing, a member is outside its bounds or holds a control character, or the time is more than a minute later than the request: `invalid_request`"),
    ),
    security(("staff_session" = ["invigilation:write"]), ("platform_credential" = ["invigilation:write"])),
)]
pub(crate) async fn record_shared(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Created<Incident>, ApiError> {
    let PathId(examination) = named?;
    let once =
        key.of(members.fingerprint("record shared incident", &[examination.uuid().as_bytes()]));
    let RecordSharedIncident { room, incident } =
        RecordSharedIncident::read(members, read_time(database.pool()).await?)?;
    let of = (
        examination,
        room.map_or(Concerned::Everybody, Concerned::Room),
    );
    let incident = record_once(&database, &authenticated, &once, of, &incident).await?;
    let read_at = format!("/v1/examinations/{examination}/incidents");
    Ok(created(read_at, incident))
}

/// Locks `concerned` in `examination` against a change that would leave an
/// incident of it behind, such as the renaming of its room or the deletion of
/// the examination, once `recorder` may record one of it.
async fn lock_concerned(
    transaction: &mut PgConnection,
    recorder: Actor,
    (examination, concerned): (ExaminationId, &Concerned),
) -> Result<(), ApiError> {
    let held = examinations::lock_shared(transaction, examination)
        .await?
        .ok_or_else(|| unknown(examination))?;
    let room = match concerned {
        Concerned::Entry(entry) => {
            lock_entry(transaction, recorder, examination, *entry).await?;
            return Ok(());
        }
        Concerned::Room(room) => Some(room),
        Concerned::Everybody => None,
    };
    assignments::coverage(transaction, recorder, examination)
        .await?
        .require(room.map(Room::as_str))?;
    if let Some(room) = room
        && !rooms::has(transaction, &held, room).await?
    {
        let fault = InvalidField::new("/room", "must be a room of the examination".to_owned());
        return Err(RequestError::Invalid(vec![fault]).into());
    }
    Ok(())
}

/// Records `given` of what `of` names in its examination, once for the
/// request `once` of `authenticated`.
async fn record_once(
    database: &Database,
    authenticated: &Authenticated,
    once: &Once,
    of: (ExaminationId, Concerned),
    given: &RecordIncident,
) -> Result<Incident, ApiError> {
    let of = (of.0, &of.1);
    let organization = authenticated.organization();
    let recorder = authenticated.actor();
    change_once(
        database,
        organization,
        recorder,
        Access::Scope(Scope::InvigilationWrite),
        once,
        async |transaction| {
            lock_concerned(transaction, recorder, of).await?;
            let incident = insert(transaction, organization, of, given, recorder).await?;
            let mut state = json!({ "examination": of.0 });
            match of.1 {
                Concerned::Entry(entry) => {
                    state["entry"] = json!(entry);
                    state["attempt"] = json!(incident.attempt);
                }
                Concerned::Room(room) => state["room"] = json!(room.as_str()),
                Concerned::Everybody => {}
            }
            let event = Event {
                kind: EventType::IncidentRecorded,
                resource: incident.id.to_string(),
                state,
            };
            let record = AuditRecord::new("incident.record", &incident.id);
            Ok((
                incident.id.to_string(),
                Changed::new(incident, record, vec![event]),
            ))
        },
        async |transaction, incident| {
            let incident: IncidentId = recorded(&incident)?;
            load(transaction, incident)
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no incident is {incident}")))
        },
    )
    .await
}

/// The incidents a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct IncidentFilter {
    /// Only the incidents of this entry.
    #[param(value_type = Option<EntryId>, nullable = false)]
    entry: Option<String>,
}

impl IncidentFilter {
    /// The entry the list is limited to, or the invalid parameter.
    fn entry(self) -> Result<Option<EntryId>, Vec<InvalidField>> {
        self.entry
            .map(|entry| entry.parse())
            .transpose()
            .map_err(|error: ResourceIdError| vec![InvalidField::new("entry", error.to_string())])
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/incidents",
    operation_id = "list_incidents",
    tag = "invigilation",
    summary = "List the incidents of an examination",
    description = "The incidents recorded in the examination, in the order of the times they occurred, a page at a \
                   time, limited to those of an entry, when given, each with its candidate's name and reference \
                   when the request also has `candidates:read`. In an examination with rooms, an invigilator or a \
                   coordinator who is not an administrator lists those of the entries and the rooms their \
                   assignments cover, and those of the whole examination.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IncidentFilter, PageQuery),
    responses(
        (status = 200, description = "A page of incidents", body = Page<ListedIncident>),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 422, description = "The entry, the limit, or the cursor is invalid, or the cursor names an incident erased with its entry: `invalid_request`"),
    ),
    security(("staff_session" = ["invigilation:read"]), ("platform_credential" = ["invigilation:read"])),
)]
pub(crate) async fn list_incidents(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<IncidentFilter>, QueryRejection>,
) -> Result<Json<Page<ListedIncident>>, ApiError> {
    let (page, entry) = page?.0.validate_with(filter?.0.entry())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, held) =
        authorized(&pool, organization, actor, Scope::InvigilationRead).await?;
    found(&mut transaction, examination).await?;
    let covered = assignments::coverage(&mut transaction, actor, examination).await?;
    if let Some(entry) = entry
        && let Some(held) = entries::load(&mut transaction, entry).await?
        && held.examination == examination
    {
        covered.require(held.room.as_deref())?;
    }
    if let Some(after) = page.after() {
        refuse_unknown(&mut transaction, IncidentId::from(after)).await?;
    }
    let query = IncidentQuery {
        examination,
        entry,
        rooms: covered.rooms(),
        page: Some(page),
    };
    let rows = list(&mut transaction, &query).await?;
    let page = page.page(rows, |incident| incident.id.uuid().as_u128());
    let names = names(&mut transaction, &held, examination, &page.data).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .map(|incident| {
                let candidate = incident.entry.and_then(|entry| names.get(&entry));
                let (name, reference) = candidate.cloned().unzip();
                ListedIncident {
                    incident,
                    name,
                    reference,
                }
            })
            .collect(),
        next_cursor: page.next_cursor,
    }))
}

/// The name and the reference of the candidate of each entry of
/// `incidents`, of `examination`, when the scopes `held` read candidate
/// records, and none otherwise.
async fn names(
    transaction: &mut PgConnection,
    held: &[Scope],
    examination: ExaminationId,
    incidents: &[Incident],
) -> Result<HashMap<EntryId, (String, String)>, sqlx::Error> {
    let named: Vec<EntryId> = incidents
        .iter()
        .filter_map(|incident| incident.entry)
        .collect();
    let entries = entries::list(
        transaction,
        &EntryQuery {
            entries: Some(&named),
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let records = readable_records(transaction, held, &entries).await?;
    Ok(entries
        .iter()
        .filter_map(|entry| {
            let record = records.get(&entry.candidate_record)?;
            Some((entry.id, (record.name.clone(), record.reference.clone())))
        })
        .collect())
}

/// Refuses a cursor whose incident `after` is gone, with which the rest of
/// the list would be taken for empty.
async fn refuse_unknown(transaction: &mut PgConnection, after: IncidentId) -> Result<(), ApiError> {
    if load(transaction, after).await?.is_some() {
        Ok(())
    } else {
        Err(RequestError::Invalid(vec![InvalidField::new(
            "cursor",
            "names an incident that is gone; read the list from its beginning",
        )])
        .into())
    }
}
