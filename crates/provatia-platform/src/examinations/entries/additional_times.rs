//! The additional times of a candidate record in the examinations it has not
//! started: those that an entry states, which stand in place of the time its
//! PNP document adds (`specs/platform/entries` "Additional times of a
//! candidate record"), and the ends that may cut either short (`specs/platform/
//! entries` "Ends before the additional time of a candidate record").

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use provatia_qti::pnp::PnpDocument;
use serde::Serialize;
use sqlx::QueryBuilder;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, RECORD_NOT_ASSIGNED};
use crate::candidates;
use crate::examinations::context::ContextValues;
use crate::examinations::entry_times::{EntryGroup, Progress};
use crate::examinations::offered_test::descriptions_of;
use crate::examinations::test_times::{TestTimes, TimeTerms};
use crate::examinations::{Examination, cut_short, storage};
use crate::id::{CandidateRecordId, EntryId, ExaminationId};
use crate::staff::assignments;
use crate::state::ApiState;

/// The additional time of a candidate in an examination.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AdditionalTimeOfEntry {
    /// The examination.
    examination: ExaminationId,
    /// The examination's title.
    examination_title: String,
    /// The candidate's entry in it.
    entry: EntryId,
    /// The seconds the entry adds to each timed unit of the examination's
    /// test, by its QTI identifier.
    additional_seconds: BTreeMap<String, u32>,
    /// The examination's `ends_at`, where it may complete the attempt before
    /// the additional time and the breaks of the candidate are over; absent to
    /// a request without `candidates:read`.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    cut_short_at: Option<OffsetDateTime>,
}

/// An entry as the database reads it.
#[derive(sqlx::FromRow)]
struct EntryRow {
    examination_id: ExaminationId,
    title: String,
    entry_id: EntryId,
    room: Option<String>,
    #[sqlx(try_from = "String")]
    context_values: ContextValues,
    #[sqlx(json)]
    additional_seconds: BTreeMap<String, u32>,
    ends_at: Option<OffsetDateTime>,
}

impl EntryRow {
    /// When `examination`, its own, may complete its attempt before the time
    /// that it or `document`, the PNP document of its candidate, adds is over,
    /// if it may; so where the test is not `described` too.
    fn cut_short_at(
        &self,
        examination: &Examination,
        document: Option<&PnpDocument>,
        described: Option<&TestTimes>,
    ) -> Option<OffsetDateTime> {
        let now = OffsetDateTime::now_utc();
        let settings = &examination.settings;
        let group = EntryGroup {
            room: self.room.clone(),
            entries: 1,
            terms: TimeTerms::new(
                settings.context_values.with(&self.context_values),
                self.additional_seconds.clone(),
                document,
            ),
            progress: Progress::NotStarted,
        };
        let may_cut = match described {
            Some(times) => cut_short::count(settings, times, &[group], now).is_any(),
            None => cut_short::latest_start(settings, &group, now).is_some(),
        };
        settings.window.ends_at().filter(|_| may_cut)
    }
}

#[utoipa::path(
    get,
    path = "/candidate-records/{record}/additional-times",
    operation_id = "list_candidate_record_additional_times",
    tag = "examinations",
    summary = "List the additional times of a candidate record",
    description = "The additional time that the candidate record has in each examination it has not started, a page at \
                   a time, which may hold fewer than its limit. It stands in place of what the PNP document of the \
                   candidate record adds. To a request with `candidates:read`, an examination whose end may cut \
                   additional time or breaks short is listed too, with that end. An entry that is withdrawn and one \
                   of a closed examination are left out. An invigilator or a coordinator who is not an administrator \
                   lists the entries their assignments cover alone.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record"), PageQuery),
    responses(
        (status = 200, description = "A page of additional times", body = Page<AdditionalTimeOfEntry>),
        (status = 403, description = RECORD_NOT_ASSIGNED),
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<AdditionalTimeOfEntry>>, ApiError> {
    let page = page?.0.validate()?;
    let (organization, actor) = (authenticated.organization(), authenticated.actor());
    let (mut transaction, held) =
        authorized(state.pool(), organization, actor, Scope::ExaminationsRead).await?;
    assignments::require_record(&mut transaction, actor, record).await?;
    let (_, document) = candidates::load_with_document(&mut transaction, record)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no candidate record is {record}")))?;
    let tells_ends = held.contains(&Scope::CandidatesRead);
    let terms = TimeTerms::new(ContextValues::default(), BTreeMap::new(), document.as_ref());
    let adds_time = terms != terms.usual();
    let mut statement = QueryBuilder::new(
        "SELECT entry.examination_id, examination.title, entry.entry_id, entry.room, entry.context_values,
                entry.additional_seconds, examination.ends_at
         FROM entries AS entry
             JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry.state <> 'withdrawn' AND entry.attempt_id IS NULL AND examination.state <> 'closed'
           AND (entry.additional_seconds <> '{}' OR examination.ends_at IS NOT NULL AND ",
    );
    statement.push_bind(tells_ends && adds_time);
    statement.push(") AND entry.candidate_record_id = ");
    statement.push_bind(record);
    if let Some(staff_member) = assignments::bound_staff_member(&mut transaction, actor).await? {
        statement.push(" AND ");
        assignments::push_covered(&mut statement, "entry", staff_member);
    }
    if let Some(after) = page.after() {
        statement.push(" AND entry.entry_id > ").push_bind(after);
    }
    let rows: Vec<EntryRow> = statement
        .push(" ORDER BY entry.entry_id LIMIT ")
        .push_bind(page.rows_to_fetch())
        .build_query_as()
        .fetch_all(&mut *transaction)
        .await?;
    let Page { data, next_cursor } = page.page(rows, |row| row.entry_id.uuid().as_u128());
    let ending: Vec<ExaminationId> = (data.iter())
        .filter(|row| tells_ends && row.ends_at.is_some())
        .map(|row| row.examination_id)
        .collect();
    let ending = storage::load_each(&mut transaction, &ending).await?;
    transaction.commit().await?;
    let described = descriptions_of(&state, organization, &ending).await;
    let ending: HashMap<ExaminationId, _> = (ending.into_iter())
        .map(|examination| {
            let described = described.get(&examination.settings.tested());
            let times = described.map(|described| TestTimes::of(described));
            (examination.id, (examination, times))
        })
        .collect();
    let listed = data.into_iter().map(|row| {
        let cut_short_at = (ending.get(&row.examination_id)).and_then(|(examination, times)| {
            row.cut_short_at(examination, document.as_ref(), times.as_ref())
        });
        AdditionalTimeOfEntry {
            examination: row.examination_id,
            examination_title: row.title,
            entry: row.entry_id,
            additional_seconds: row.additional_seconds,
            cut_short_at,
        }
    });
    Ok(Json(Page {
        data: listed
            .filter(|time| !time.additional_seconds.is_empty() || time.cut_short_at.is_some())
            .collect(),
        next_cursor,
    }))
}
