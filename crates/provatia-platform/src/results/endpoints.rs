//! The results of an examination, and of a candidate record, read with
//! `results:read`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{InvalidField, Page, PageQuery, parameter};
use provatia_kernel_client::{ContentDescription, DeliveryId, QtiIdentifier, QtiValue};
use provatia_service::transactions::Transaction;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::ranks::{self, Placed};
use super::{Results, ScoringVersions, Standing, read_described, with_result};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::filter_text;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::candidates::{self, CandidateQuery, CandidateRecord};
use crate::examinations::entries::{self, AdmittedAttempt, Entry, EntryQuery, EntryState};
use crate::examinations::{self, Examination, ExaminationQuery};
use crate::id::{AttemptId, CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::kernel::REQUESTS_AT_ONCE;
use crate::marking;
use crate::records::Actor;
use crate::score_reports::{self, endpoints::ListedReport};
use crate::state::ApiState;
use crate::text::deserialize_composed;

/// An outcome of a test or an item, with its declared maximum.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TestOutcome {
    /// The outcome's identifier, such as `SCORE`.
    pub(crate) identifier: String,
    /// Its value, in the JSON binding of QTI values; absent while it rests on
    /// a score still awaited, which the kernel counts as 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = provatia_api::QtiValue, required = false, nullable = false)]
    pub(crate) value: Option<Value>,
    /// The greatest value its declaration says it normally takes, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) maximum: Option<f64>,
}

/// An attempt of an entry, with its result as it stands.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ResultOfAttempt {
    /// The attempt, whose result, once it is completed, names each item.
    #[schema(value_type = AttemptId)]
    pub(crate) attempt: provatia_kernel_client::AttemptId,
    /// The attempt's number, from 1, in the order the candidate started
    /// them.
    #[schema(minimum = 1)]
    pub(crate) number: usize,
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) started_at: OffsetDateTime,
    /// When it completed, once it has: at the request that ended it, or, where
    /// its time or the end of its examination did, at that moment.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    pub(crate) completed_at: Option<OffsetDateTime>,
    /// Where its result stands.
    pub(crate) status: Standing,
    /// The test's outcomes, once it is completed.
    pub(crate) outcomes: Vec<TestOutcome>,
    /// The QTI identifier of each adaptive section that ended with the items
    /// presented so far, since its CAT engine failed for the whole retry
    /// period, in the order cut.
    pub(crate) sections_cut_short: Vec<String>,
    /// Whether a request terminated it, which is the measure for misconduct:
    /// it has no score report, and an entry whose rank it would decide has
    /// none. An attempt a close or a move completed is not.
    pub(crate) terminated: bool,
    /// Whether an item of its result kept its score in a rescoring that could
    /// not score it again, which the result names, or every item did, since
    /// the kernel cannot use what it stores of the attempt.
    pub(crate) not_rescored: bool,
}

/// The results of an entry.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ResultsOfEntry {
    /// The entry.
    pub(crate) entry: EntryId,
    /// The candidate's name.
    pub(crate) name: String,
    /// The candidate's reference.
    pub(crate) reference: String,
    /// The entry's number, drawn at random when its examination is
    /// published, by which a page that names no candidate shows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    pub(crate) entry_number: Option<i32>,
    /// When its results were released, if they were.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    pub(crate) released_at: Option<OffsetDateTime>,
    /// Whether the entry is withdrawn: its candidate reads no result, and it
    /// has neither a rank nor an issued score report.
    pub(crate) withdrawn: bool,
    /// Each attempt it made.
    pub(crate) attempts: Vec<ResultOfAttempt>,
    /// Its rank, in an examination that states one, once its last
    /// completed attempt has a final result, unless a request terminated it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) rank: Option<Placed>,
    /// Its score reports, issued and withdrawn, in the order they were
    /// issued.
    pub(crate) reports: Vec<ListedReport>,
}

impl ResultsOfEntry {
    /// The results of `entry`, which enters `record`, in the attempts
    /// `admitted` it was admitted to, each taken from `read`, which
    /// `versions` scored.
    fn new(
        entry: &Entry,
        record: &CandidateRecord,
        admitted: Vec<AdmittedAttempt>,
        read: &mut Results,
        versions: &ScoringVersions,
    ) -> Self {
        let attempts = super::numbered(admitted, read);
        Self {
            entry: entry.id,
            name: record.name.clone(),
            reference: record.reference.clone(),
            entry_number: entry.number,
            released_at: entry.released_at,
            withdrawn: entry.state == EntryState::Withdrawn,
            rank: None,
            reports: Vec::new(),
            attempts: attempts
                .into_iter()
                .map(|attempt| {
                    let result = attempt.result.as_ref();
                    ResultOfAttempt {
                        number: attempt.number,
                        started_at: attempt.attempt.started_at,
                        completed_at: result.map(|result| result.completed_at),
                        status: result.map_or(Standing::InProgress, |result| result.standing),
                        outcomes: result.map_or_default(|result| {
                            outcomes(&result.outcomes, &result.unsettled, versions.of(result))
                        }),
                        sections_cut_short: result
                            .map_or_default(|result| identifiers(&result.sections_cut_short)),
                        terminated: attempt.attempt.terminated,
                        not_rescored: attempt.attempt.not_rescored,
                        attempt: attempt.attempt.id,
                    }
                })
                .collect(),
        }
    }
}

/// The results of an entry, with its examination.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ResultsInExamination {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    examination_title: String,
    /// The entry's results.
    #[serde(flatten)]
    results: ResultsOfEntry,
}

/// The outcomes `values` of a test or an item, each with its maximum as
/// `described` declares it, and with its value unless it is one of those that
/// rest on a score still `awaited`.
pub(super) fn outcomes(
    values: &BTreeMap<QtiIdentifier, QtiValue>,
    awaited: &[QtiIdentifier],
    described: &ContentDescription,
) -> Vec<TestOutcome> {
    let maxima: HashMap<&str, Option<f64>> = described
        .outcomes
        .iter()
        .map(|outcome| (outcome.identifier.as_str(), outcome.maximum))
        .collect();
    values
        .iter()
        .map(|(identifier, value)| TestOutcome {
            identifier: identifier.as_str().to_owned(),
            value: (!awaited.contains(identifier)).then(|| value.0.clone()),
            maximum: maxima.get(identifier.as_str()).copied().flatten(),
        })
        .collect()
}

/// `sections` as the API writes them.
pub(super) fn identifiers(sections: &[QtiIdentifier]) -> Vec<String> {
    sections
        .iter()
        .map(|section| section.as_str().to_owned())
        .collect()
}

/// The examination `examination`, with its delivery, as `actor` with
/// `scope` reads it, and the snapshot it was read in ([`authorized`]), in
/// which the reading goes on.
pub(super) async fn published_or_closed(
    state: &ApiState,
    organization: OrganizationId,
    actor: Actor,
    (examination, scope): (ExaminationId, Scope),
) -> Result<(Transaction, Examination, DeliveryId), ApiError> {
    let (mut transaction, _) = authorized(state.pool(), organization, actor, scope).await?;
    let found = examinations::load(&mut transaction, examination)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no examination is {examination}")))?;
    let delivery = found.delivery.clone().ok_or_else(|| {
        ApiError::new(
            Code::ExaminationNotPublished,
            format!("the examination {examination} is not published"),
        )
    })?;
    Ok((transaction, found, delivery))
}

/// The results a list of an examination's is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ResultsFilter {
    /// Only those of the entries whose candidate's name or reference starts
    /// with this text, compared without regard to case.
    #[serde(default, deserialize_with = "deserialize_composed")]
    #[param(nullable = false)]
    starts_with: Option<String>,
    /// With `true`, only those of the entries with a result, not cancelled,
    /// that a rescoring could not score again, or an item of it. With
    /// `false`, only the others.
    #[param(value_type = Option<bool>, nullable = false)]
    not_rescored: Option<String>,
}

impl ResultsFilter {
    /// What `not_rescored` asks for, or each parameter that is invalid.
    fn check(&self) -> Result<Option<bool>, Vec<InvalidField>> {
        let starts_with = filter_text("starts_with", self.starts_with.as_deref());
        let not_rescored = self
            .not_rescored
            .as_deref()
            .map(|asked| parameter::boolean("not_rescored", asked))
            .transpose();
        match (starts_with, not_rescored) {
            (Ok(()), Ok(not_rescored)) => Ok(not_rescored),
            (starts_with, not_rescored) => Err([starts_with.err(), not_rescored.err()]
                .into_iter()
                .flatten()
                .collect()),
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/results",
    operation_id = "list_results",
    tag = "results",
    summary = "List the results of an examination",
    description = "Each entry that has made an attempt, a page at a time, with each attempt: its number, its times, \
                   its status, and the test's outcomes with their declared maxima, as the kernel holds them now; \
                   whether and when the entry's results were released; whether it is withdrawn; its score reports; \
                   and, in an examination that ranks, the entry's rank, the number ranked, and its place as to the \
                   cut once the completed attempt that decides them, its last or, where solutions are shown \
                   `at_completion`, its first, has a final result, unless a request terminated it. The ranks hold a \
                   change within 30 seconds.",
    params(("examination" = ExaminationId, Path, description = "The examination"), ResultsFilter, PageQuery),
    responses(
        (status = 200, description = "A page of results", body = Page<ResultsOfEntry>),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        (status = 422, description = "`starts_with` holds a control character, or `not_rescored`, the limit, or the cursor is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    filter: Result<Query<ResultsFilter>, QueryRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ResultsOfEntry>>, ApiError> {
    let Query(filter) = filter?;
    let (page, not_rescored) = page?.0.validate_with(filter.check())?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let _turn = super::turn(&state, organization).await?;
    let (mut transaction, found, _) = published_or_closed(
        &state,
        organization,
        actor,
        (examination, Scope::ResultsRead),
    )
    .await?;
    let rows = entries::list(
        &mut transaction,
        &EntryQuery {
            admitted_once: true,
            not_rescored,
            starting: filter.starts_with.as_deref(),
            page: Some(page),
            ..EntryQuery::of(examination)
        },
    )
    .await?;
    let page = page.page(rows, |entry| entry.id.uuid().as_u128());
    let entered = with_attempts(&mut transaction, page.data).await?;
    let admitted: Vec<&AdmittedAttempt> = entered
        .iter()
        .flat_map(|entered| &entered.admitted)
        .collect();
    let awaiting_marks = load_awaiting_marks(&mut transaction, &[&found], &admitted).await?;
    let shown: Vec<EntryId> = entered.iter().map(|entered| entered.entry.id).collect();
    let ranked = entered.iter().map(AdmittedEntry::attempts);
    let ranks = ranks::list(&mut transaction, ranked).await?;
    let mut reports = score_reports::endpoints::list(&mut transaction, &shown).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let reader = (&state, &client);
    let (mut results, versions) =
        read_described(reader, organization, &found, &with_result(admitted)).await?;
    super::restate(&mut results, &found, &awaiting_marks);
    let rank = found.settings.rank.as_ref();
    let mut ranks: HashMap<EntryId, Placed> = ranks
        .into_iter()
        .filter_map(|(entry, computed)| Some((entry, computed.beside(rank, &results)?)))
        .collect();
    let mut data = results_of_each(entered, results, &versions);
    for entry in &mut data {
        entry.rank = ranks.remove(&entry.entry);
        entry.reports = reports.remove(&entry.entry).unwrap_or_default();
    }
    Ok(Json(Page {
        data,
        next_cursor: page.next_cursor,
    }))
}

/// Those of `admitted` with a response to mark that is not settled, of the
/// organisation `transaction` acts for, which a result of one of
/// `examinations` awaits besides its cohort scores; none is read when no
/// examination states cohort scores.
pub(super) async fn load_awaiting_marks(
    transaction: &mut PgConnection,
    examinations: &[&Examination],
    admitted: &[&AdmittedAttempt],
) -> Result<BTreeSet<provatia_kernel_client::AttemptId>, sqlx::Error> {
    if examinations
        .iter()
        .all(|examination| examination.settings.cohort_scores.is_empty())
    {
        return Ok(BTreeSet::new());
    }
    let attempts: Vec<&provatia_kernel_client::AttemptId> =
        admitted.iter().map(|attempt| &attempt.id).collect();
    marking::list_unsettled_attempts(transaction, &attempts).await
}

/// An entry that has made an attempt, with what its results are read by.
pub(crate) struct AdmittedEntry {
    /// The entry.
    pub(crate) entry: Entry,
    /// The candidate record it enters.
    pub(crate) record: CandidateRecord,
    /// The attempts it was admitted to.
    pub(crate) admitted: Vec<AdmittedAttempt>,
}

impl AdmittedEntry {
    /// The entry with its attempts.
    pub(crate) fn attempts(&self) -> (EntryId, &[AdmittedAttempt]) {
        (self.entry.id, &self.admitted)
    }
}

/// Each of `entries`, in order, with its candidate record and its attempts,
/// of the organisation `transaction` acts for.
pub(crate) async fn with_attempts(
    transaction: &mut PgConnection,
    entries: Vec<Entry>,
) -> Result<Vec<AdmittedEntry>, sqlx::Error> {
    let ids: Vec<EntryId> = entries.iter().map(|entry| entry.id).collect();
    let mut admitted = entries::list_attempts_of_each(transaction, &ids).await?;
    let named: Vec<_> = entries.iter().map(|entry| entry.candidate_record).collect();
    let mut records: HashMap<CandidateRecordId, CandidateRecord> =
        candidates::list(transaction, &CandidateQuery::of(&named))
            .await?
            .into_iter()
            .map(|record| (record.id, record))
            .collect();
    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            Some(AdmittedEntry {
                record: records.remove(&entry.candidate_record)?,
                admitted: admitted.remove(&entry.id)?,
                entry,
            })
        })
        .collect())
}

/// The results of each of `entries`, in order, each taken from `read`, which
/// `versions` scored.
fn results_of_each(
    entries: Vec<AdmittedEntry>,
    mut read: Results,
    versions: &ScoringVersions,
) -> Vec<ResultsOfEntry> {
    entries
        .into_iter()
        .map(|entered| {
            let AdmittedEntry {
                entry,
                record,
                admitted,
            } = entered;
            ResultsOfEntry::new(&entry, &record, admitted, &mut read, versions)
        })
        .collect()
}

#[utoipa::path(
    get,
    path = "/candidate-records/{record}/results",
    operation_id = "list_candidate_record_results",
    tag = "results",
    summary = "List the results of a candidate record",
    description = "The candidate record's entry in each examination in which it made an attempt, a page at a time, \
                   with its examination and each attempt as the results of an examination list them.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record"), PageQuery),
    responses(
        (status = 200, description = "A page of results", body = Page<ResultsInExamination>),
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn list_of_candidate_record(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ResultsInExamination>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let _turn = super::turn(&state, organization).await?;
    let (mut transaction, _) = authorized(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::ResultsRead,
    )
    .await?;
    let record = candidates::load(&mut transaction, record)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no candidate record is {record}")))?;
    let rows = entries::list(
        &mut transaction,
        &EntryQuery {
            admitted_once: true,
            page: Some(page),
            ..EntryQuery::of_record(&record.id)
        },
    )
    .await?;
    let page = page.page(rows, |entry| entry.id.uuid().as_u128());
    let ids: Vec<EntryId> = page.data.iter().map(|entry| entry.id).collect();
    let mut admitted = entries::list_attempts_of_each(&mut transaction, &ids).await?;
    let ranked = admitted
        .iter()
        .map(|(entry, attempts)| (*entry, attempts.as_slice()));
    let mut ranks = ranks::list(&mut transaction, ranked).await?;
    let mut reports = score_reports::endpoints::list(&mut transaction, &ids).await?;
    let entered: Vec<_> = page.data.iter().map(|entry| entry.examination).collect();
    let examinations = examinations::list(
        &mut transaction,
        &ExaminationQuery {
            examinations: Some(&entered),
            ..ExaminationQuery::default()
        },
    )
    .await?;
    let awaiting_marks = load_awaiting_marks(
        &mut transaction,
        &examinations.iter().collect::<Vec<_>>(),
        &admitted.values().flatten().collect::<Vec<_>>(),
    )
    .await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let mut examinations: HashMap<ExaminationId, Examination> = examinations
        .into_iter()
        .map(|examination| (examination.id, examination))
        .collect();
    let entered = page.data.into_iter().filter_map(|entry| {
        let examination = examinations.remove(&entry.examination)?;
        let admitted = admitted.remove(&entry.id)?;
        Some((entry, examination, admitted))
    });
    let reader = (&state, &client);
    let read: Vec<_> = stream::iter(entered)
        .map(async |(entry, examination, admitted)| {
            let made = with_result(&admitted);
            let read = read_described(reader, organization, &examination, &made).await?;
            Ok::<_, ApiError>((entry, examination, admitted, read))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let data = read
        .into_iter()
        .map(|(entry, examination, admitted, (mut results, versions))| {
            super::restate(&mut results, &examination, &awaiting_marks);
            let rank = examination.settings.rank.as_ref();
            let ranked = ranks.remove(&entry.id);
            let ranked = ranked.and_then(|computed| computed.beside(rank, &results));
            let mut results =
                ResultsOfEntry::new(&entry, &record, admitted, &mut results, &versions);
            results.rank = ranked;
            results.reports = reports.remove(&entry.id).unwrap_or_default();
            ResultsInExamination {
                examination: examination.id,
                examination_title: examination.settings.title.into(),
                results,
            }
        })
        .collect();
    Ok(Json(Page {
        data,
        next_cursor: page.next_cursor,
    }))
}
