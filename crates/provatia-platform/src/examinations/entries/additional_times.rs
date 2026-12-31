//! The additional times that the entries of a candidate record state, which
//! stand in place of the time its PNP document adds
//! (`specs/platform/entries` "Additional times of a candidate record").

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use serde::Serialize;
use sqlx::{PgPool, QueryBuilder};
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, RECORD_NOT_ASSIGNED};
use crate::candidates;
use crate::id::{CandidateRecordId, EntryId, ExaminationId};
use crate::staff::assignments;

/// The additional time of a candidate in an examination.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub(crate) struct AdditionalTimeOfEntry {
    /// The examination.
    #[sqlx(rename = "examination_id")]
    examination: ExaminationId,
    /// The examination's title.
    #[sqlx(rename = "title")]
    examination_title: String,
    /// The candidate's entry in it.
    #[sqlx(rename = "entry_id")]
    entry: EntryId,
    /// The seconds the entry adds to each timed unit of the examination's
    /// test, by its QTI identifier.
    #[sqlx(json)]
    additional_seconds: BTreeMap<String, u32>,
}

#[utoipa::path(
    get,
    path = "/candidate-records/{record}/additional-times",
    operation_id = "list_candidate_record_additional_times",
    tag = "examinations",
    summary = "List the additional times of a candidate record",
    description = "The additional time that the candidate record has in each examination it has not started, a page at \
                   a time. It stands in place of what the PNP document of the candidate record adds. An entry that is \
                   withdrawn and one of a closed examination are left out. An invigilator or a coordinator who is \
                   not an administrator lists the entries their assignments cover alone.",
    params(("record" = CandidateRecordId, Path, description = "The candidate record"), PageQuery),
    responses(
        (status = 200, description = "A page of additional times", body = Page<AdditionalTimeOfEntry>),
        (status = 403, description = RECORD_NOT_ASSIGNED),
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn list(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(record): PathId<CandidateRecordId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<AdditionalTimeOfEntry>>, ApiError> {
    let page = page?.0.validate()?;
    let actor = authenticated.actor();
    let (mut transaction, _) = authorized(
        &pool,
        authenticated.organization(),
        actor,
        Scope::ExaminationsRead,
    )
    .await?;
    assignments::require_record(&mut transaction, actor, record).await?;
    candidates::load(&mut transaction, record)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no candidate record is {record}")))?;
    let mut statement = QueryBuilder::new(
        "SELECT entry.examination_id, examination.title, entry.entry_id, entry.additional_seconds
         FROM entries AS entry
             JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry.additional_seconds <> '{}' AND entry.state <> 'withdrawn'
           AND entry.attempt_id IS NULL AND examination.state <> 'closed'
           AND entry.candidate_record_id = ",
    );
    statement.push_bind(record);
    if let Some(staff_member) = assignments::bound_staff_member(&mut transaction, actor).await? {
        statement.push(" AND ");
        assignments::push_covered(&mut statement, "entry", staff_member);
    }
    if let Some(after) = page.after() {
        statement.push(" AND entry.entry_id > ").push_bind(after);
    }
    let rows: Vec<AdditionalTimeOfEntry> = statement
        .push(" ORDER BY entry.entry_id LIMIT ")
        .push_bind(page.rows_to_fetch())
        .build_query_as()
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Json(page.page(rows, |time| time.entry.uuid().as_u128())))
}
