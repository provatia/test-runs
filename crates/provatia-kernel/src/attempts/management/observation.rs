//! Observing attempts: a client reads an attempt as it stands, or lists the
//! attempts of a delivery, as a proctoring tool monitors an examination.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{InvalidField, Page, PageQuery, member};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::api::pagination;
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::attempts::breaks::{Breaks, CurrentBreak};
use crate::attempts::plan::stored_key;
use crate::attempts::session::begin_reading;
use crate::attempts::timers::{RemainingTime, Timers};
use crate::attempts::trail::SuspensionReason;
use crate::attempts::{AttemptState, not_found};
use crate::content::cache::ContentCache;
use crate::database::{Transaction, tenant_transaction};
use crate::deliveries;
use crate::id::{AttemptId, DeliveryId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// A query selecting attempts as [`AttemptRow`] reads them, with the key
/// of the item at each one's position and the column `pnp_document` as
/// given, completed by the conditions and order given. The time as of which
/// each is read leaves out the outages it has yet to stand still through.
macro_rules! select_attempts {
    ($pnp_document:literal, $rest:literal) => {
        concat!(
            "SELECT attempt.attempt_id, attempt.delivery_id, attempt.candidate, attempt.preview, ",
            $pnp_document,
            ", attempt.state, planned.item_key, attempt.timers, attempt.items_presented,
                    bit_count(attempt.responded)::integer AS items_responded, attempt.created_at,
                    CASE WHEN attempt.state = 'suspended' THEN
                        (SELECT reason FROM attempt_trail trail
                         WHERE trail.tenant_id = attempt.tenant_id AND trail.attempt_id = attempt.attempt_id
                           AND trail.kind = 'suspended'
                         ORDER BY trail.sequence DESC LIMIT 1)
                    END AS suspension_reason,
                    attempt.breaks_granted, attempt.break_milliseconds, attempt.break_save,
                    attempt.break_started_at,
                    (SELECT break_seconds FROM deliveries delivery
                     WHERE delivery.tenant_id = attempt.tenant_id
                       AND delivery.delivery_id = attempt.delivery_id) AS break_seconds,
                    CASE WHEN attempt.awaiting_stage THEN
                        (SELECT first_failed_at FROM cat_engine_calls call
                         WHERE call.tenant_id = attempt.tenant_id AND call.attempt_id = attempt.attempt_id
                           AND call.awaited)
                    END AS cat_engine_failed_at,
                    CASE WHEN attempt.state = 'in_progress'
                              OR (attempt.state = 'suspended' AND attempt.break_started_at IS NULL) THEN
                        (SELECT provatia_silence(heard_at, (SELECT moment FROM provatia_time()))
                         FROM heard_attempts heard
                         WHERE heard.tenant_id = attempt.tenant_id AND heard.attempt_id = attempt.attempt_id)
                    END AS last_heard_at,
                    (SELECT moment FROM provatia_time())
                    - (SELECT coalesce(sum(ended_at - greatest(began_at, attempt.time_runs_from)), '0')
                       FROM outages WHERE ended_at > attempt.time_runs_from) AS now ",
            from_attempts_at_position!($rest)
        )
    };
}

/// An attempt, as it stands.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Attempt {
    #[serde(flatten)]
    summary: AttemptSummary,
    /// The PNP document of the attempt's start, unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pnp_document: Option<String>,
}

/// An attempt as it stands, as a list shows it: without its PNP document,
/// of up to 64 KiB, which a monitor of an examination needs no more than
/// the clients of the API do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AttemptSummary {
    id: AttemptId,
    /// The delivery it belongs to.
    delivery: DeliveryId,
    /// The candidate's identifier, as the client gave it.
    candidate: String,
    /// Whether the client started it as a preview, which marks its result
    /// and its events; for the candidate it is like any other.
    preview: bool,
    state: AttemptState,
    /// The key of the item the candidate is at, as the item view gives it,
    /// while the attempt is open and awaits neither a stage nor the opening
    /// of a test part.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    position: Option<String>,
    /// The time left in each active timed unit, in the order the candidate is
    /// told them, with the title of an item and a section whose `visible` is
    /// false, of which the candidate is not told, since time is granted to any
    /// unit.
    remaining_times: Vec<RemainingTime>,
    /// How many of its items have been presented to the candidate.
    #[schema(minimum = 0)]
    items_presented: i32,
    /// How many of its items hold a response the candidate gave: by a save, an
    /// upload, a play, or an end-attempt interaction. A default counts once
    /// the candidate has saved it, and a response cleared counts no longer.
    #[schema(minimum = 0)]
    items_responded: i32,
    /// Why it is suspended, while it is and where its suspension gave a
    /// reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    suspension_reason: Option<SuspensionReason>,
    /// The break its candidate is on, while it is suspended for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    r#break: Option<CurrentBreak>,
    /// Whether a client suspended it while its candidate was on a break, which
    /// a resumption with `keeps_break` gives back.
    break_held: bool,
    /// When the CAT engine it awaits a stage from first failed, while it
    /// fails.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(nullable = false)]
    cat_engine_failed_at: Option<OffsetDateTime>,
    /// Since when nothing has been heard of its candidate, while it is in
    /// progress, or suspended but for a break, and that is more than 90
    /// seconds: a page that is connected sends a request at least once a
    /// minute. It ends within 20 seconds of
    /// the candidate's next request.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(nullable = false)]
    last_heard_at: Option<OffsetDateTime>,
    /// When it was started.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

impl Attempt {
    /// The candidate's identifier, as the client gave it.
    pub(super) fn candidate(&self) -> &str {
        &self.summary.candidate
    }
}

#[utoipa::path(
    get,
    path = "/attempts/{attempt}",
    operation_id = "get_attempt",
    tag = "attempts",
    summary = "Retrieve an attempt",
    description = "The attempt as it stands: its state, the candidate's position, the time left in each active timed \
                   unit, how many of its items have been presented and responded to, and the PNP document it was \
                   started with.",
    params(("attempt" = AttemptId, Path, description = "The attempt")),
    responses(
        (status = 200, description = "The attempt", body = Attempt),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:read"])),
)]
pub(crate) async fn get(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    attempt: Result<Path<String>, PathRejection>,
) -> Result<Json<Attempt>, ApiError> {
    credential.require(Scope::AttemptsRead)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let (mut transaction, _) =
        begin_reading(&credential.database, &cache, (credential.tenant, id)).await?;
    let attempt = load(&mut transaction, id)
        .await?
        .ok_or_else(|| not_found(id))?;
    transaction.commit().await?;
    Ok(Json(attempt))
}

/// The attempts a list is limited to, as the query gives them.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AttemptFilter {
    /// Only the attempts of this candidate.
    #[param(nullable = false, min_length = 1, max_length = 255)]
    candidate: Option<String>,
    /// Only attempts in this state.
    #[param(value_type = Option<AttemptState>, nullable = false)]
    state: Option<String>,
}

impl AttemptFilter {
    /// The filter, or each invalid parameter.
    fn check(self) -> Result<CheckedFilter, Vec<InvalidField>> {
        let candidate = self.candidate.map(|candidate| {
            member::short_string(&JsonValue::from(candidate))
                .map_err(|detail| InvalidField::new("candidate", detail))
        });
        let state = self.state.map(|state| {
            member::enumerated::<AttemptState>(&JsonValue::from(state))
                .map_err(|detail| InvalidField::new("state", detail))
        });
        match (candidate.transpose(), state.transpose()) {
            (Ok(candidate), Ok(state)) => Ok(CheckedFilter { candidate, state }),
            (candidate, state) => Err([candidate.err(), state.err()]
                .into_iter()
                .flatten()
                .collect()),
        }
    }
}

#[utoipa::path(
    get,
    path = "/deliveries/{delivery}/attempts",
    operation_id = "list_attempts",
    tag = "attempts",
    summary = "List the attempts of a delivery",
    description = "The delivery's attempts, oldest first, a page at a time, limited to those the filters given match, \
                   each as it stands, without the PNP document it was started with. One whose time is up is listed \
                   as it was until the kernel has completed it, about a second later, or longer where many are up \
                   at once; retrieving the attempt completes it first.",
    params(("delivery" = DeliveryId, Path, description = "The delivery"), PageQuery, AttemptFilter),
    responses(
        (status = 200, description = "A page of the delivery's attempts", body = Page<AttemptSummary>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["attempts:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    delivery: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<AttemptFilter>, QueryRejection>,
) -> Result<Json<Page<AttemptSummary>>, ApiError> {
    credential.require(Scope::AttemptsRead)?;
    let delivery: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let (page, filter) = page?.0.validate_with(filter?.0.check())?;
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    deliveries::load_delivered(&mut transaction, delivery).await?;
    let rows: Vec<AttemptRow> = pagination::planned_for_filters(sqlx::query_as(select_attempts!(
        "NULL::text AS pnp_document",
        "WHERE attempt.delivery_id = $1
           AND ($2::uuid IS NULL OR attempt.attempt_id > $2)
           AND ($4::text IS NULL OR attempt.candidate = $4)
           AND ($5::text IS NULL OR attempt.state = $5)
         ORDER BY attempt.attempt_id LIMIT $3"
    )))
    .bind(delivery)
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .bind(filter.candidate)
    .bind(filter.state)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let attempts = rows
        .into_iter()
        .map(|row| row.attempt().map(|attempt| attempt.summary))
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(
        page.page(attempts, |attempt| attempt.id.uuid().as_u128()),
    ))
}

/// The attempt `id` as it stands, or `None` when the tenant has no such
/// attempt.
pub(super) async fn load(
    transaction: &mut Transaction,
    id: AttemptId,
) -> Result<Option<Attempt>, ApiError> {
    let row: Option<AttemptRow> = sqlx::query_as(select_attempts!(
        "attempt.pnp_document",
        "WHERE attempt.attempt_id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut **transaction)
    .await?;
    row.map(AttemptRow::attempt).transpose()
}

/// The filters of a list, checked.
#[derive(Debug)]
struct CheckedFilter {
    candidate: Option<String>,
    state: Option<AttemptState>,
}

/// An attempt as stored, with the key of the item at its position and the
/// kernel's time when it was read.
#[derive(sqlx::FromRow)]
struct AttemptRow {
    now: OffsetDateTime,
    attempt_id: AttemptId,
    delivery_id: DeliveryId,
    candidate: String,
    preview: bool,
    pnp_document: Option<String>,
    state: AttemptState,
    item_key: Option<String>,
    timers: JsonValue,
    items_presented: i32,
    items_responded: i32,
    created_at: OffsetDateTime,
    suspension_reason: Option<SuspensionReason>,
    cat_engine_failed_at: Option<OffsetDateTime>,
    last_heard_at: Option<OffsetDateTime>,
    #[sqlx(flatten)]
    breaks: Breaks,
}

impl AttemptRow {
    /// The attempt the row holds, with the time each timer had left when it
    /// was read.
    fn attempt(self) -> Result<Attempt, ApiError> {
        let position = self
            .item_key
            .as_deref()
            .map(|key| stored_key(key).map(|key| key.to_string()))
            .transpose()?;
        Ok(Attempt {
            summary: AttemptSummary {
                id: self.attempt_id,
                delivery: self.delivery_id,
                candidate: self.candidate,
                preview: self.preview,
                state: self.state,
                position,
                remaining_times: Timers::from_stored(self.timers)?.remaining_at(self.now),
                items_presented: self.items_presented,
                items_responded: self.items_responded,
                suspension_reason: self.suspension_reason,
                r#break: self.breaks.observed(self.now),
                break_held: self.breaks.is_held(),
                cat_engine_failed_at: self.cat_engine_failed_at,
                last_heard_at: self.last_heard_at,
                created_at: self.created_at,
            },
            pnp_document: self.pnp_document,
        })
    }
}
