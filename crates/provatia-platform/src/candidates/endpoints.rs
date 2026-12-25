//! Candidate records: created, retrieved, and listed by a staff session or
//! a platform credential with the scope, each with the candidate
//! identifier of its attempts in the kernel.

use std::collections::HashSet;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{
    InvalidField, Members, MergePatch, Page, PageQuery, RequestError, json_pointer, member,
    note_omitted,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{
    CandidateName, CandidateQuery, CandidateRecord, CandidateReference, MAX_PNP_DOCUMENT_BYTES,
    NewCandidateRecord, PnpDocumentError, PnpDocumentText, StorageError, groups,
};
use crate::access::Scope;
use crate::access_needs::{self, AccessNeeds, OtherNeeds};
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, CandidatesReadAssignedProblems, CandidatesReadProblems,
    CandidatesWriteAssignedChangeProblems, CandidatesWriteChangeProblems, Code, JsonProblems,
    MergePatchProblems, Problem, ProblemEntry, ServiceProblems,
};
use crate::api::{Created, created, filter_text};
use crate::database::Database;
use crate::id::{CandidateRecordId, GroupId};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::score_reports;
use crate::staff::assignments;
use crate::text::deserialize_composed;
use provatia_api::{EntityTag, IfMatch, Tagged};

/// A candidate record, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CandidateRecord)]
pub(crate) struct CandidateRecordView {
    /// Its identifier.
    id: CandidateRecordId,
    /// The candidate's name.
    name: String,
    /// The candidate's reference, such as a registration number.
    reference: String,
    /// The candidate identifier of the candidate's attempts in the kernel,
    /// random, holding no part of the name or the reference.
    candidate: String,
    /// The PNP document each attempt of the candidate starts with, as XML
    /// text, or `null` for none.
    #[schema(required = true)]
    pnp_document: Option<String>,
    /// The access needs the PNP document states.
    access_needs: AccessNeeds,
    /// What the PNP document states besides, which stays in it when the
    /// access needs change.
    other_needs: OtherNeeds,
    /// Whether it holds a photo, which is read only for an entry.
    has_photo: bool,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl CandidateRecordView {
    /// The view of `record`, whose PNP document is `pnp_document`, and which
    /// holds a photo where `has_photo`.
    fn new(record: CandidateRecord, pnp_document: Option<String>, has_photo: bool) -> Self {
        let (access_needs, other_needs) = access_needs::stated_in(pnp_document.as_deref());
        Self {
            id: record.id,
            name: record.name,
            reference: record.reference,
            candidate: record.candidate.to_string(),
            pnp_document,
            access_needs,
            other_needs,
            has_photo,
            created_at: record.created_at,
        }
    }

    /// The view, holding a photo where `has_photo`.
    pub(super) fn holding_photo(self, has_photo: bool) -> Self {
        Self { has_photo, ..self }
    }
}

/// A candidate record in a list: what a list of them shows. Reading it
/// alone gives the rest.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ListedCandidateRecord {
    /// Its identifier.
    id: CandidateRecordId,
    /// The candidate's name.
    name: String,
    /// The candidate's reference, such as a registration number.
    reference: String,
    /// Whether it holds a PNP document.
    has_pnp_document: bool,
    /// Whether it holds a photo.
    has_photo: bool,
}

/// A request to create a candidate record.
#[derive(Debug, ToSchema)]
pub(crate) struct CreateCandidateRecord {
    /// The candidate's name, of 1 to 200 characters.
    #[schema(value_type = String, min_length = 1, max_length = 200)]
    name: CandidateName,
    /// The candidate's reference, of 1 to 100 characters.
    #[schema(value_type = String, min_length = 1, max_length = 100)]
    reference: CandidateReference,
    /// The PNP document each attempt of the candidate starts with, as XML
    /// text of at most 65,536 bytes in the QTI 3 profile of AccessForAll
    /// PNP 3.0.
    #[schema(value_type = Option<String>, nullable = false, required = false, max_length = 65536)]
    pnp_document: Option<PnpDocumentText>,
}

impl CreateCandidateRecord {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let name = members.required("name", member::parsed);
        let reference = members.required("reference", member::parsed);
        let pnp_document = members.optional("pnp_document", pnp_text);
        let (name, reference) = members.finish(name.zip(reference))?;
        Ok(Self {
            name,
            reference,
            pnp_document: pnp_document.map(checked).transpose()?,
        })
    }
}

/// A change to a candidate record, as a JSON merge patch.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateCandidateRecord {
    /// The candidate's name, of 1 to 200 characters; kept when omitted.
    #[schema(value_type = Option<String>, nullable = false, required = false, min_length = 1, max_length = 200)]
    name: Option<CandidateName>,
    /// The candidate's reference, of 1 to 100 characters; kept when
    /// omitted.
    #[schema(value_type = Option<String>, nullable = false, required = false, min_length = 1, max_length = 100)]
    reference: Option<CandidateReference>,
    /// The PNP document each attempt started from now on starts with, as
    /// XML text of at most 65,536 bytes in the QTI 3 profile of
    /// AccessForAll PNP 3.0, or `null` for none.
    #[schema(value_type = Option<String>, required = false, max_length = 65536)]
    pnp_document: PnpChange,
    /// The access needs from now on, whole, which are written into the PNP
    /// document; not beside a `pnp_document`.
    #[schema(nullable = false, required = false)]
    access_needs: Option<AccessNeeds>,
}

/// What a change does to a candidate record's PNP document.
#[derive(Debug)]
enum PnpChange {
    /// Keeps it, the member being absent.
    Kept,
    /// Sets it, the member holding a document.
    Set(PnpDocumentText),
    /// Removes it, the member being `null`.
    Removed,
}

impl UpdateCandidateRecord {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let name = members.optional("name", member::parsed);
        let reference = members.optional("reference", member::parsed);
        let pnp_document = members.optional("pnp_document", |value| {
            if value.is_null() {
                Ok(None)
            } else {
                pnp_text(value).map(Some)
            }
        });
        let access_needs = AccessNeeds::of_member(&mut members, "access_needs");
        if pnp_document.is_some() && access_needs.is_some() {
            members.fault("access_needs", "must not be stated beside pnp_document");
        }
        members.finish(Some(()))?;
        let pnp_document = match pnp_document {
            None => PnpChange::Kept,
            Some(None) => PnpChange::Removed,
            Some(Some(text)) => PnpChange::Set(checked(text)?),
        };
        Ok(Self {
            name,
            reference,
            pnp_document,
            access_needs,
        })
    }
}

#[utoipa::path(
    post,
    path = "/candidate-records",
    operation_id = "create_candidate_record",
    tag = "candidates",
    summary = "Create a candidate record",
    description = "Creates a candidate record with a random candidate identifier for the kernel.",
    params(IdempotencyKey),
    request_body(content = CreateCandidateRecord, content_type = "application/json"),
    responses(
        (status = 201, description = "The candidate record", body = CandidateRecordView, headers(("Location" = String, description = "The path of the candidate record"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteChangeProblems,
        JsonProblems,
        (status = 409, description = "Another candidate record of the organisation has the reference: `reference_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The name or the reference is missing, of a length outside its bounds, holds a control character, or starts as a spreadsheet's formula, the PNP document is longer than 65,536 bytes or violates the profile, each violation named with its line and column, or declares additional testing time that adds none, or the idempotency key is not one: `invalid_request`; or the idempotency key was used for another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn create(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<CandidateRecordView>, ApiError> {
    let once = key.of(members.fingerprint("create candidate record", &[]));
    let request = CreateCandidateRecord::read(members)?;
    let organization = authenticated.organization();
    change_once(
        &database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::CandidatesWrite),
        &once,
        async |transaction| {
            let record = super::insert(
                transaction,
                organization,
                &NewCandidateRecord {
                    name: &request.name,
                    reference: &request.reference,
                    pnp_document: request.pnp_document.as_ref(),
                },
            )
            .await?;
            let created = AuditRecord::new("candidate.create", &record.id);
            let event = Event {
                kind: EventType::CandidateCreated,
                resource: record.id.to_string(),
                state: json!({}),
            };
            let pnp_document = request
                .pnp_document
                .as_ref()
                .map(|document| document.as_str().to_owned());
            Ok((
                record.id.to_string(),
                Changed::new(
                    (
                        StatusCode::CREATED,
                        Json(CandidateRecordView::new(record, pnp_document, false)),
                    ),
                    created,
                    vec![event],
                ),
            ))
        },
        async |transaction, record| {
            let created = found(transaction, recorded(&record)?).await?;
            Ok((StatusCode::CREATED, Json(created)))
        },
    )
    .await
    .map(|(_, Json(record))| created(format!("/v1/candidate-records/{}", record.id), record))
}

#[utoipa::path(
    get,
    path = "/candidate-records/{record}",
    operation_id = "get_candidate_record",
    tag = "candidates",
    summary = "Retrieve a candidate record",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    responses(
        (status = 200, description = "The candidate record", body = CandidateRecordView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the candidate record changes"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesReadAssignedProblems,
        (status = 404, description = "No candidate record of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:read"]), ("platform_credential" = ["candidates:read"])),
)]
pub(crate) async fn get(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
) -> Result<Tagged<CandidateRecordView>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(&pool, organization, actor, Scope::CandidatesRead).await?;
    assignments::require_record(&mut transaction, actor, record).await?;
    let record = found(&mut transaction, record).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateCandidateRecord>(record))
}

/// The candidate records a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct CandidateFilter {
    /// Only the members of this group.
    #[param(value_type = Option<GroupId>, nullable = false)]
    group: Option<String>,
    /// Only the candidate records whose name or reference starts with this
    /// text, compared without regard to case.
    #[serde(default, deserialize_with = "deserialize_composed")]
    #[param(nullable = false)]
    starts_with: Option<String>,
}

impl CandidateFilter {
    /// The group, or each invalid parameter.
    fn check(&self) -> Result<Option<GroupId>, Vec<InvalidField>> {
        let group = self
            .group
            .as_deref()
            .map(|group| {
                group
                    .parse::<GroupId>()
                    .map_err(|error| InvalidField::new("group", error.to_string()))
            })
            .transpose();
        let starts_with = filter_text("starts_with", self.starts_with.as_deref());
        match (group, starts_with) {
            (Ok(group), Ok(())) => Ok(group),
            (group, starts_with) => Err([group.err(), starts_with.err()]
                .into_iter()
                .flatten()
                .collect()),
        }
    }
}

#[utoipa::path(
    get,
    path = "/candidate-records",
    operation_id = "list_candidate_records",
    tag = "candidates",
    summary = "List candidate records",
    description = "The organisation's candidate records, oldest first, a page at a time, limited to the members of \
                   a group and to those whose name or reference starts with a text, when given. An invigilator or a \
                   coordinator who is not an administrator lists no record whose every entry is in an examination \
                   with rooms and is covered by no assignment of theirs.",
    params(CandidateFilter, PageQuery),
    responses(
        (status = 200, description = "A page of candidate records", body = Page<ListedCandidateRecord>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesReadProblems,
        (status = 422, description = "The group names no group of the organisation, `starts_with` holds a control character, or the limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:read"]), ("platform_credential" = ["candidates:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<CandidateFilter>, QueryRejection>,
) -> Result<Json<Page<ListedCandidateRecord>>, ApiError> {
    let Query(filter) = filter?;
    let (page, group) = page?.0.validate_with(filter.check())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let (mut transaction, _) =
        authorized(&pool, organization, actor, Scope::CandidatesRead).await?;
    let within_assignments_of = assignments::bound_staff_member(&mut transaction, actor).await?;
    if let Some(group) = group {
        groups::load(&mut transaction, group)
            .await?
            .ok_or_else(|| {
                RequestError::Invalid(vec![InvalidField::new(
                    "group",
                    format!("no group is {group}"),
                )])
            })?;
    }
    let rows = super::list(
        &mut transaction,
        &CandidateQuery {
            group,
            starting: filter.starts_with.as_deref(),
            within_assignments_of,
            page: Some(page),
            ..CandidateQuery::default()
        },
    )
    .await?;
    let page = page.page(rows, |record| record.id.uuid().as_u128());
    let listed: Vec<_> = page.data.iter().map(|record| record.id).collect();
    let with_pnp_document = super::list_with_pnp_document(&mut transaction, &listed).await?;
    let with_photo = super::photos::list_held(&mut transaction, &listed).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .map(|record| ListedCandidateRecord {
                has_pnp_document: with_pnp_document.contains(&record.id),
                has_photo: with_photo.contains(&record.id),
                id: record.id,
                name: record.name,
                reference: record.reference,
            })
            .collect(),
        next_cursor: page.next_cursor,
    }))
}

#[utoipa::path(
    patch,
    path = "/candidate-records/{record}",
    operation_id = "update_candidate_record",
    tag = "candidates",
    summary = "Change a candidate record",
    description = "Changes the name, the reference, the PNP document or the access needs it states, or any of them, of a candidate record. Every \
                   list, export, and page shows the new name and reference from then on, and each score report issued \
                   with the earlier ones is withdrawn and issued again under a new number. The attempts started from \
                   then on start with the PNP document; an attempt open meanwhile keeps the one it started with.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record"), IfMatch),
    request_body(content = UpdateCandidateRecord, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The candidate record, changed", body = CandidateRecordView, headers(
            ("ETag" = String, description = "The entity tag of what a change of the candidate record changes"),
        )),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No candidate record of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another candidate record of the organisation has the reference: `reference_in_use`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "A member is unknown, the name or the reference is of a length outside its bounds, holds a control character, or starts as a spreadsheet's formula, or the PNP document is longer than 65,536 bytes or violates the profile, each violation named with its line and column, or declares additional testing time that adds none: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn update(
    State(database): State<Database>,
    authenticated: Authenticated,
    named: Result<PathId<CandidateRecordId>, ApiError>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<CandidateRecordView>, ApiError> {
    let PathId(record) = named?;
    let request = UpdateCandidateRecord::read(patch)?;
    let actor = authenticated.actor();
    change(
        &database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            assignments::require_record(transaction, actor, record).await?;
            super::lock(transaction, record).await?;
            let held = found(transaction, record).await?;
            if_match.check(&EntityTag::of::<UpdateCandidateRecord>(&held))?;
            let named = super::update_name_and_reference(
                transaction,
                record,
                request.name.as_ref(),
                request.reference.as_ref(),
            )
            .await?;
            if named {
                score_reports::queue_records(transaction, &[record]).await?;
            }
            let pnp_document = match &request.access_needs {
                None => request.pnp_document,
                Some(needs) => match needs.written_into(held.pnp_document.as_deref()) {
                    None => PnpChange::Removed,
                    Some(text) => PnpChange::Set(written(text)?),
                },
            };
            let supported = match &pnp_document {
                PnpChange::Kept => false,
                PnpChange::Set(document) => {
                    super::update_pnp_document(transaction, record, Some(document)).await?
                }
                PnpChange::Removed => super::update_pnp_document(transaction, record, None).await?,
            };
            let view = Tagged::of::<UpdateCandidateRecord>(found(transaction, record).await?);
            if !(named || supported) {
                return Ok(Changed::unchanged(view));
            }
            let event = Event {
                kind: EventType::CandidateChanged,
                resource: record.to_string(),
                state: json!({}),
            };
            Ok(Changed::new(
                view,
                AuditRecord::new("candidate.update", &record),
                vec![event],
            ))
        },
    )
    .await
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::ReferenceInUse => Self::new(Code::ReferenceInUse, error.to_string()),
            StorageError::Database(error) => error.into(),
        }
    }
}

/// Refuses `records`, which the member `member` names, unless the
/// organisation `transaction` acts for holds each, naming each it does not
/// hold by its position. Those held are not erased until the transaction
/// ends, so that it may name them.
pub(crate) async fn refuse_unknown(
    transaction: &mut PgConnection,
    member: &str,
    records: &[CandidateRecordId],
) -> Result<(), ApiError> {
    let held = super::lock_held(transaction, records).await?;
    let unknown: Vec<InvalidField> = records
        .iter()
        .enumerate()
        .filter(|(_, record)| !held.contains(record))
        .map(|(position, record)| {
            InvalidField::new(
                json_pointer(&[member, &position.to_string()]),
                format!("no candidate record is {record}"),
            )
        })
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(RequestError::Invalid(unknown).into())
    }
}

/// Refuses `actor` the candidate records `records`, which the organisation
/// `transaction` acts for holds, unless their assignments cover each, as
/// [`assignments::require_record`] refuses one.
pub(crate) async fn require_records(
    transaction: &mut PgConnection,
    actor: Actor,
    records: &[CandidateRecordId],
) -> Result<(), ApiError> {
    if covers_records(transaction, actor, records).await? {
        Ok(())
    } else {
        Err(assignments::not_assigned())
    }
}

/// Whether the assignments of `actor` cover each of the candidate records
/// `records`, which the organisation `transaction` acts for holds: whether a
/// list of them leaves out none.
pub(crate) async fn covers_records(
    transaction: &mut PgConnection,
    actor: Actor,
    records: &[CandidateRecordId],
) -> Result<bool, ApiError> {
    let Some(staff_member) = assignments::bound_staff_member(transaction, actor).await? else {
        return Ok(true);
    };
    let query = CandidateQuery {
        within_assignments_of: Some(staff_member),
        ..CandidateQuery::of(records)
    };
    let covered: HashSet<CandidateRecordId> = super::list(transaction, &query)
        .await?
        .into_iter()
        .map(|record| record.id)
        .collect();
    Ok(records.iter().all(|record| covered.contains(record)))
}

/// The candidate record `record` of the organisation `transaction` acts
/// for, with its PNP document; 404 when it has no such record.
pub(super) async fn found(
    transaction: &mut PgConnection,
    record: CandidateRecordId,
) -> Result<CandidateRecordView, ApiError> {
    let held = super::load(transaction, record)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no candidate record is {record}")))?;
    let pnp_document = super::load_pnp_documents(transaction, &[record])
        .await?
        .remove(&record);
    let has_photo = !super::photos::list_held(transaction, &[record])
        .await?
        .is_empty();
    Ok(CandidateRecordView::new(held, pnp_document, has_photo))
}

/// The text of a PNP document `value` holds: a string of at most
/// [`MAX_PNP_DOCUMENT_BYTES`] bytes of UTF-8, which [`checked`] reads.
fn pnp_text(value: &Value) -> Result<String, String> {
    let text = member::string(value)?;
    if text.len() > MAX_PNP_DOCUMENT_BYTES {
        return Err(format!(
            "must be at most {MAX_PNP_DOCUMENT_BYTES} bytes of UTF-8"
        ));
    }
    Ok(text)
}

/// The PNP document `text` that access needs were written into, or the
/// refusal of the member `access_needs` where it is longer than one may be.
fn written(text: String) -> Result<PnpDocumentText, ApiError> {
    if text.len() > MAX_PNP_DOCUMENT_BYTES {
        return Err(RequestError::Invalid(vec![InvalidField::new(
            json_pointer(&["access_needs"]),
            format!("make a PNP document longer than {MAX_PNP_DOCUMENT_BYTES} bytes of UTF-8"),
        )])
        .into());
    }
    checked(text)
}

/// `text` once it reads as a PNP document, or the refusal of the member
/// `pnp_document`, naming each violation by its line and column.
fn checked(text: String) -> Result<PnpDocumentText, ApiError> {
    PnpDocumentText::read(text).map_err(|error| {
        let error = match error {
            PnpDocumentError::Profile(error) => error,
            PnpDocumentError::AdditionalTime(error) => {
                return RequestError::Invalid(vec![InvalidField::new(
                    json_pointer(&["pnp_document"]),
                    error.to_string(),
                )])
                .into();
            }
        };
        let mut detail =
            "the PNP document is not valid in the QTI 3 profile of AccessForAll PNP 3.0; \
                          errors lists each violation"
                .to_owned();
        note_omitted(&mut detail, error.omitted());
        ApiError::new(Code::InvalidRequest, detail).with_errors(
            error
                .diagnostics()
                .iter()
                .map(|diagnostic| ProblemEntry::diagnostic("/pnp_document", diagnostic)),
        )
    })
}
