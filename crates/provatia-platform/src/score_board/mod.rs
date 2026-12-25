//! The score board of an examination (`specs/platform/score-board`): a
//! public page of its released results, a row for each entry by its number
//! with the outcomes its candidates read, and nothing that names a
//! candidate. The module owns no table: an examination's row says whether
//! its board is on.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{InvalidField, RequestError, from_path, parameter};
use provatia_kernel_client::AttemptId;
use quick_cache::Weighter;
use quick_cache::sync::Cache;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use tokio::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::{directory_transaction, organization_transaction};
use crate::examinations::entries::AdmittedAttempt;
use crate::examinations::offered_test::described_scoring;
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::{ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;
use crate::results;
use crate::results::candidate::{MAX_OUTCOMES_READ, outcomes_for_candidates};
use crate::results::ranks::DecidingAttempt;
use crate::state::ApiState;

/// The rows of a page of a board.
const ROWS_A_PAGE: i64 = 100;

/// How long a page of a board is served as it was read, whatever the number
/// of people who read it (`specs/platform/score-board` "Values follow the
/// results").
const KEPT_FOR: Duration = Duration::from_secs(5);

/// The bytes of pages of boards an instance keeps: some 1,000 pages of 100
/// rows of 4 outcomes. Chosen, not measured.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// A board's page, and the period of [`KEPT_FOR`] it was read in.
type Key = (OrganizationId, Uuid, i64, u64);

/// The pages of boards an instance keeps, each for the period it was read
/// in, counted on the runtime's clock from when the instance started; a
/// request in a later period reads the page anew.
#[derive(Debug)]
pub(crate) struct Boards {
    pages: Cache<Key, Arc<BoardView>, Weight>,
    since: Instant,
}

impl Default for Boards {
    fn default() -> Self {
        Self {
            pages: Cache::with_weighter(1024, MAX_BYTES, Weight),
            since: Instant::now(),
        }
    }
}

/// The weight of a page kept: its rows and their values, roughly.
#[derive(Debug, Clone)]
struct Weight;

impl Weighter<Key, Arc<BoardView>> for Weight {
    fn weight(&self, _: &Key, board: &Arc<BoardView>) -> u64 {
        let values: usize = board.rows.iter().map(|row| row.values.len()).sum();
        u64::try_from(256 + 64 * values + 32 * board.rows.len()).unwrap_or(u64::MAX)
    }
}

/// An outcome a board shows, a column of it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = BoardOutcome)]
struct BoardOutcome {
    /// The outcome's identifier, such as `SCORE`.
    identifier: String,
    /// The label the test gives it, its `interpretation`; absent for the
    /// `SCORE` of a test that declares no outcome for candidates.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The greatest value the test declares it normally takes, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
}

/// A row of a board: an entry's number and the values of its outcomes.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = BoardRow)]
struct BoardRow {
    /// The entry's number.
    #[schema(minimum = 1, maximum = 999_999)]
    number: i32,
    /// The value of each outcome, in the order of `outcomes`, in the JSON
    /// binding of QTI values; `null` where the result holds none, or it
    /// rests on a score still awaited.
    #[schema(value_type = Vec<Option<provatia_api::QtiValue>>)]
    values: Vec<Option<Value>>,
}

/// A page of a board.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = ScoreBoard)]
pub(crate) struct BoardView {
    /// The examination's title.
    title: String,
    /// Whether the examination is closed.
    closed: bool,
    /// The first 20 outcomes its candidates read, its columns, in order.
    outcomes: Vec<BoardOutcome>,
    /// Its released entries of the page, 100 a page, in the order of their
    /// numbers, those whose result awaits a mark after every other.
    rows: Vec<BoardRow>,
    /// The released entries whose result awaits a mark, on every page.
    #[schema(minimum = 0)]
    awaiting_marking: i64,
    /// The page, from 1.
    #[schema(minimum = 1)]
    page: i64,
    /// The pages the board has, at least 1.
    #[schema(minimum = 1)]
    pages: i64,
}

/// The page of a board asked for.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct BoardQuery {
    /// The page, from 1; the first when omitted.
    #[param(value_type = Option<u32>, nullable = false, minimum = 1)]
    page: Option<String>,
}

/// The attempt a row of the board shows of each released entry that is not
/// withdrawn: the last, or the first where that is `deciding`, of its
/// completed attempts whose result is not cancelled and, where `choosing`
/// holds, whose candidate has chosen to keep it (`specs/platform/score-board`
/// "What the board shows" and "Row by the first attempt"). An entry with none
/// has no row, nor has one whose attempt was terminated ("No row of a
/// terminated attempt"), cancelled or not.
macro_rules! shown_attempt {
    () => {
        concat!(
            "CROSS JOIN LATERAL (
                 SELECT attempt.attempt_id, attempt.finalized_at IS NULL AS awaits_mark, ended.terminated
                 FROM entry_attempts AS attempt
                 CROSS JOIN LATERAL (SELECT ",
            terminated!("attempt"),
            " AS terminated) AS ended
                 WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NOT NULL
                   AND (ended.terminated
                        OR (attempt.chosen IS DISTINCT FROM 'cancelled'
                            AND (attempt.chosen IS NOT NULL OR NOT $2)))
                 ORDER BY CASE WHEN $3 THEN attempt.started_at END, attempt.started_at DESC
                 LIMIT 1) AS shown
             WHERE entry.examination_id = $1 AND entry.released_at IS NOT NULL
               AND entry.state <> 'withdrawn' AND NOT shown.terminated"
        )
    };
}

/// The rows of the page `page` of the board of `examination`, each the
/// number of an entry and the attempt it shows, the rows of every page, and
/// how many of those await a mark; `choosing` holds while its candidates may
/// still keep or cancel a result, and `deciding` is the attempt it shows.
async fn list_rows(
    transaction: &mut PgConnection,
    (examination, choosing, deciding): (ExaminationId, bool, DecidingAttempt),
    page: i64,
) -> Result<(Vec<(i32, AttemptId)>, i64, i64), sqlx::Error> {
    let (counted, awaiting): (i64, i64) = sqlx::query_as(concat!(
        "SELECT count(*), count(*) FILTER (WHERE shown.awaits_mark) FROM entries AS entry ",
        shown_attempt!()
    ))
    .bind(examination)
    .bind(choosing)
    .bind(deciding == DecidingAttempt::First)
    .fetch_one(&mut *transaction)
    .await?;
    let rows: Vec<(i32, String)> = sqlx::query_as(concat!(
        "SELECT entry.number, shown.attempt_id FROM entries AS entry ",
        shown_attempt!(),
        " ORDER BY shown.awaits_mark, entry.number LIMIT $4 OFFSET $5"
    ))
    .bind(examination)
    .bind(choosing)
    .bind(deciding == DecidingAttempt::First)
    .bind(ROWS_A_PAGE)
    .bind((page - 1) * ROWS_A_PAGE)
    .fetch_all(transaction)
    .await?;
    let rows = rows
        .into_iter()
        .map(|(number, attempt)| (number, AttemptId::from(attempt)))
        .collect();
    Ok((rows, counted, awaiting))
}

/// The organisation of `examination`, when its board is on.
async fn organization_of(
    state: &ApiState,
    examination: ExaminationId,
) -> Result<Option<OrganizationId>, sqlx::Error> {
    let mut directory = directory_transaction(state.pool()).await?;
    let found = sqlx::query_scalar(
        "SELECT organization_id FROM examinations WHERE examination_id = $1 AND score_board",
    )
    .bind(examination)
    .fetch_optional(&mut *directory)
    .await?;
    directory.commit().await?;
    Ok(found)
}

/// The refusal of a board that is off, or of an examination that is none.
fn no_board() -> ApiError {
    ApiError::not_found("no examination with this identifier has its score board on")
}

/// The page `page` of the board of `examination`, of `organization`, read
/// as it is now: its examination, its released entries, and their results.
async fn read_board(
    state: &ApiState,
    organization: OrganizationId,
    examination: ExaminationId,
    page: i64,
) -> Result<BoardView, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let found: Examination = examinations::load(&mut transaction, examination)
        .await?
        .filter(|found| found.settings.score_board)
        .ok_or_else(no_board)?;
    // Until the close a candidate may keep or cancel a result; at the
    // close each one not chosen is kept.
    let choosing = found.settings.candidates_may_cancel && found.state != ExaminationState::Closed;
    let deciding = DecidingAttempt::of(found.settings.solutions_shown);
    let (rows, counted, awaiting_marking) =
        list_rows(&mut transaction, (examination, choosing, deciding), page).await?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let admitted: Vec<AdmittedAttempt> = rows
        .iter()
        .map(|(_, attempt)| AdmittedAttempt {
            id: attempt.clone(),
            started_at: time::OffsetDateTime::UNIX_EPOCH,
            completed: true,
            chosen: None,
            terminated: false,
            not_rescored: false,
        })
        .collect();
    let (description, mut held) = tokio::try_join!(
        described_scoring(state, &client, organization, &found),
        results::read(&client, &found, admitted.iter()),
    )
    .map_err(|error| kernel::failure(&error))?;
    let mut read = outcomes_for_candidates(&description);
    read.truncate(MAX_OUTCOMES_READ);
    Ok(BoardView {
        title: found.settings.title.clone().into(),
        closed: found.state == ExaminationState::Closed,
        outcomes: read
            .iter()
            .map(|(identifier, label)| BoardOutcome {
                identifier: identifier.as_str().to_owned(),
                label: label.clone(),
                maximum: description
                    .outcome(identifier.as_str())
                    .and_then(|outcome| outcome.maximum),
            })
            .collect(),
        rows: rows
            .into_iter()
            .filter_map(|(number, attempt)| {
                let result = held.remove(&attempt)?;
                Some(BoardRow {
                    number,
                    values: read
                        .iter()
                        .map(|(identifier, _)| {
                            result.settled(identifier).map(|value| value.0.clone())
                        })
                        .collect(),
                })
            })
            .collect(),
        awaiting_marking,
        page,
        pages: ((counted + ROWS_A_PAGE - 1) / ROWS_A_PAGE).max(1),
    })
}

#[utoipa::path(
    get,
    path = "/score-boards/{examination}",
    operation_id = "read_score_board",
    tag = "candidate",
    summary = "Read a score board",
    description = "A page of the score board of an examination whose board is on, read without a sign-in or a \
                   token: its title, whether it is closed, the outcomes its candidates read with their labels and \
                   maxima, and for each released entry that is not withdrawn its number and the values of its last \
                   completed attempt whose result is neither cancelled nor open to its candidate's choice, unless a \
                   request terminated that attempt, 100 entries a page in the order of their numbers, those whose \
                   result awaits a mark after every other, and how many of these there are. It names no \
                   candidate, attempt, or time. It is read from the kernel at most once every 5 seconds.",
    params(("examination" = ExaminationId, Path, description = "The examination"), BoardQuery),
    responses(
        (status = 200, description = "The page of the board", body = BoardView),
        (status = 404, description = "No examination with the identifier has its score board on: `not_found`"),
        (status = 422, description = "The page is not a number of 1 or more: `invalid_request`"),
        KernelProblems,
    ),
)]
pub(crate) async fn read(
    State(state): State<ApiState>,
    examination: Result<Path<String>, PathRejection>,
    query: Result<Query<BoardQuery>, QueryRejection>,
) -> Result<Json<Arc<BoardView>>, ApiError> {
    let examination: ExaminationId = from_path(&examination?.0).map_err(|_| no_board())?;
    let page = match query?.0.page.as_deref() {
        None => 1,
        Some(page) => match parameter::non_negative_integer("page", page) {
            Ok(page) if page >= 1 => i64::from(page),
            _ => {
                return Err(RequestError::Invalid(vec![InvalidField::new(
                    "page",
                    "must be a whole number of 1 or more",
                )])
                .into());
            }
        },
    };
    let organization = organization_of(&state, examination)
        .await?
        .ok_or_else(no_board)?;
    let period = state.boards.since.elapsed().as_secs() / KEPT_FOR.as_secs();
    let key = (organization, examination.uuid(), page, period);
    let board = state
        .boards
        .pages
        // Boxed, as the attempts of the kernel it reads are large.
        .get_or_insert_async(&key, async {
            Box::pin(read_board(&state, organization, examination, page))
                .await
                .map(Arc::new)
        })
        .await?;
    Ok(Json(board))
}
