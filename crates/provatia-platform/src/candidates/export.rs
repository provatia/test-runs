//! What the organisation holds about a candidate, as one archive for the
//! person who asks for a copy (`specs/platform/candidates` "Copy of what is
//! held about a candidate").

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::body::to_bytes;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use futures_util::{StreamExt, stream};
use provatia_kernel_client::FileId;
use serde::Serialize;
use serde_json::json;

use super::endpoints::{CandidateRecordView, found};
use super::groups::{self, Group};
use super::photos;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, authorized, change};
use crate::api::kernel;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, KernelProblems};
use crate::archive::archive;
use crate::cohort_scoring::scales::{self, CohortScale};
use crate::examinations::entries::endpoints::EntryView;
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryQuery, EntryState, Hold};
use crate::examinations::{self, CandidatesRead, Examination, ExaminationQuery, ExaminationState};
use crate::id::{AttemptId, CandidateRecordId, EntryId, ExaminationId};
use crate::invigilation::entry_record::{self, EntryRecord};
use crate::records::{self, AuditQuery, AuditRecord, RecordedAudit};
use crate::results::of_attempt::{self as results, ResultOfOneAttempt};
use crate::results::ranks::Placed;
use crate::results::rescoring_changes;
use crate::score_reports::endpoints::{self as score_reports, ListedReport};
use crate::state::ApiState;

/// The scopes that together read all that a copy holds, a photo included.
const SCOPES: [Scope; 8] = [
    Scope::CandidatesRead,
    Scope::AuditRead,
    Scope::ExaminationsRead,
    Scope::InvigilationRead,
    Scope::ResultsRead,
    Scope::ContentRead,
    Scope::MarksRead,
    Scope::AdmissionWrite,
];

/// The document of a copy, each part as the API gives it alone.
#[derive(Serialize)]
struct HeldOfCandidate {
    candidate_record: CandidateRecordView,
    groups: Vec<Group>,
    /// Who changed the record, and when.
    audit_records: Vec<RecordedAudit>,
    /// Each examination they were entered in.
    examinations: Vec<Entered>,
}

/// What an examination holds about a candidate entered in it.
#[derive(Serialize)]
struct Entered {
    examination: ExaminationId,
    title: String,
    entry: EntryView,
    record: EntryRecord,
    /// Whether the rank, the reports, and the attempts are left out, since
    /// the candidate is still to be given their results.
    awaiting_release: bool,
    /// Who holds its results back, or did until their release, if anyone, and
    /// why.
    #[serde(skip_serializing_if = "Option::is_none")]
    hold: Option<Hold>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rank: Option<Placed>,
    /// The rank before the last rescoring, where that changed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    rank_before_rescoring: Option<i32>,
    /// The scales on which the cohort scores counted since the first release.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cohort_scales: Vec<CohortScale>,
    score_reports: Vec<ListedReport>,
    /// The result of each completed attempt that the kernel holds.
    attempts: Vec<ResultOfOneAttempt>,
}

/// Whether a release is still to give the candidate of `entry`, who made
/// `attempts`, their results of `examination`. None will once it is closed,
/// where its candidates read nothing, the entry is withdrawn, or its candidate
/// made no attempt but those whose results they cancelled.
fn awaits_release(entry: &Entry, attempts: &[AdmittedAttempt], examination: &Examination) -> bool {
    let is_closed = examination.state == ExaminationState::Closed;
    let is_never_released = entry.state == EntryState::Withdrawn
        || examination.settings.candidates_read == CandidatesRead::Nothing
        || attempts.iter().all(AdmittedAttempt::cancelled);
    entry.released_at.is_none() && !(is_closed && is_never_released)
}

#[utoipa::path(
    get,
    path = "/candidate-records/{record}/export",
    operation_id = "export_candidate_record",
    tag = "candidates",
    summary = "Export what is held about a candidate",
    description = "A ZIP archive for the candidate who asks for a copy of their data. Its `candidate.json` holds the \
                   candidate record, the groups it is in, its audit records, and of each entry, with the title of its \
                   examination, the entry, its record, its rank, the one before the last rescoring where that changed \
                   it, the scales of its cohort scores since the first release, its score reports, and the result of \
                   each completed attempt, without the right answers. Beside it stand `photo.jpg`, when the record \
                   holds a photo, and each file uploaded in one of those attempts, named by its attempt and its \
                   identifier, with the extension of the name the candidate gave it when that is of at most 10 ASCII \
                   letters and digits. The results of an entry are left out, and `awaiting_release` is `true`, until \
                   they are released, or until the close where none will be: of a withdrawn entry, of one with no \
                   attempt whose result was not cancelled, and in an examination whose candidates read nothing. The \
                   export is recorded in the audit trail.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record")),
    responses(
        (status = 200, description = "The archive", body = Vec<u8>, content_type = "application/zip"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["candidates:read", "audit:read", "examinations:read", "invigilation:read", "results:read", "content:read", "marks:read", "admission:write"]),
        ("platform_credential" = ["candidates:read", "audit:read", "examinations:read", "invigilation:read", "results:read", "content:read", "marks:read", "admission:write"]),
    ),
)]
pub(crate) async fn export(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
) -> Result<impl IntoResponse, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    for scope in SCOPES {
        authorize(state.pool(), organization, actor, scope).await?;
    }
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::CandidatesRead).await?;
    let candidate_record = found(&mut transaction, record).await?;
    let photo = photos::load(&mut transaction, &state.secret_keys, organization, record).await?;
    let mut groups = Vec::new();
    for member in groups::list_memberships(&mut transaction, &[record]).await? {
        groups.extend(groups::load(&mut transaction, member.group).await?);
    }
    let resource = record.to_string();
    let of_record = AuditQuery {
        resource: Some(&resource),
        ..AuditQuery::default()
    };
    let audit_records = records::list(&mut transaction, &of_record, None).await?;
    let entries = entries::list(&mut transaction, &EntryQuery::of_record(&record)).await?;
    let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    let mut admitted = entries::list_attempts_of_each(&mut transaction, &ids).await?;
    let mut reports = score_reports::list(&mut transaction, &ids).await?;
    let ranks_before = rescoring_changes::ranks_before(&mut transaction, &ids).await?;
    let named: Vec<ExaminationId> = entries.iter().map(|entry| entry.examination).collect();
    let query = ExaminationQuery {
        examinations: Some(&named),
        ..ExaminationQuery::default()
    };
    let mut examinations: HashMap<ExaminationId, Examination> =
        examinations::list(&mut transaction, &query)
            .await?
            .into_iter()
            .map(|examination| (examination.id, examination))
            .collect();
    let mut cohort_scales = HashMap::new();
    for examination in examinations.values() {
        let scores = &examination.settings.cohort_scores;
        let of_it = scales::list(&mut transaction, examination.id, scores).await?;
        cohort_scales.insert(examination.id, of_it);
    }
    let client = Arc::new(kernel::client_in(&state, &mut transaction, organization).await?);
    transaction.commit().await?;

    let mut entered = Vec::new();
    for entry in entries {
        let Some(examination) = examinations.remove(&entry.examination) else {
            continue;
        };
        let given = Given {
            attempts: admitted.remove(&entry.id).unwrap_or_default(),
            rank_before_rescoring: ranks_before.get(&entry.id).copied(),
            cohort_scales: cohort_scales.remove(&examination.id).unwrap_or_default(),
            reports: reports.remove(&entry.id).unwrap_or_default(),
        };
        entered.push(read_entry(&state, authenticated, entry, examination, given).await?);
    }
    let uploaded: Vec<(String, FileId)> = entered
        .iter()
        .flat_map(|entered| &entered.attempts)
        .flat_map(ResultOfOneAttempt::uploads)
        .collect();
    let copy = HeldOfCandidate {
        candidate_record,
        groups,
        audit_records,
        examinations: entered,
    };
    let document = serde_json::to_vec_pretty(&copy).map_err(|error| {
        ApiError::internal(
            "a copy of what is held about a candidate could not be written",
            [("error", json!(error.to_string()))],
        )
    })?;
    let document = ("candidate.json".to_owned(), document);
    let photo = photo.map(|photo| ("photo.jpg".to_owned(), photo));
    let held = [document].into_iter().chain(photo).map(Ok);
    let uploads = stream::iter(uploaded).then(move |(name, file)| {
        let client = Arc::clone(&client);
        async move { Ok((name, content(&client, &file).await?)) }
    });
    let written = archive(stream::iter(held).chain(uploads)).await?;
    let access = Access::Scope(Scope::CandidatesRead);
    change(&state.database, organization, actor, access, async |_| {
        let answer = ([(CONTENT_TYPE, "application/zip")], written);
        let exported = AuditRecord::new("candidate.export", &record);
        Ok(Changed::recorded(answer, exported))
    })
    .await
}

/// What an entry's candidate has been given, or is still to be.
struct Given {
    attempts: Vec<AdmittedAttempt>,
    rank_before_rescoring: Option<i32>,
    cohort_scales: Vec<CohortScale>,
    reports: Vec<ListedReport>,
}

/// What `examination` holds about the candidate of `entry`, as `authenticated`
/// reads each part of it.
async fn read_entry(
    state: &ApiState,
    authenticated: Authenticated,
    entry: Entry,
    examination: Examination,
    given: Given,
) -> Result<Entered, ApiError> {
    let held = PathIds(entry.examination, entry.id);
    let Json(record) = entry_record::get(State(state.clone()), authenticated, held).await?;
    let awaiting_release = awaits_release(&entry, &given.attempts, &examination);
    let mut read = Entered {
        examination: examination.id,
        title: examination.settings.title.into(),
        hold: entry.hold.0.clone(),
        entry: EntryView::new(entry, None),
        record,
        awaiting_release,
        rank: None,
        rank_before_rescoring: None,
        cohort_scales: Vec::new(),
        score_reports: Vec::new(),
        attempts: Vec::new(),
    };
    if awaiting_release {
        return Ok(read);
    }
    read.score_reports = given.reports;
    read.rank_before_rescoring = given.rank_before_rescoring;
    read.cohort_scales = given.cohort_scales;
    for attempt in given.attempts.iter().filter(|attempt| attempt.completed) {
        let id: AttemptId = attempt.id.as_str().parse().map_err(|_| {
            ApiError::internal(
                "the kernel named an attempt as its API does not",
                [("attempt", json!(attempt.id.as_str()))],
            )
        })?;
        let reading = results::get(State(state.clone()), authenticated, PathId(id));
        let result = match Box::pin(reading).await {
            Err(gone) if gone.is_not_found() => continue,
            read => read?.into_view(),
        };
        read.attempts.push(result.without_right_answers());
    }
    read.rank = read
        .attempts
        .iter()
        .find_map(ResultOfOneAttempt::rank)
        .cloned();
    Ok(read)
}

/// What the file `file` of the kernel holds.
async fn content(
    client: &provatia_kernel_client::Client,
    file: &FileId,
) -> Result<Vec<u8>, ApiError> {
    let held = client
        .get_file(file)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let read = to_bytes(axum::body::Body::new(held.body), usize::MAX).await;
    read.map(Into::into).map_err(|error| {
        ApiError::internal(
            "a file of the kernel ended before its last byte",
            [("error", json!(error.to_string()))],
        )
    })
}
