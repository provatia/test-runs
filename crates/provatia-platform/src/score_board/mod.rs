//! The score board of an examination (`specs/platform/score-board`): a
//! public page of its released results, a row for each entry by its number
//! with the outcomes its candidates read, and nothing that names a
//! candidate. Anyone may ask for any page as often as they like, so an
//! instance reads the rows of a board, and the results of each of its pages,
//! once in 5 seconds. The module owns no table: an examination's row says
//! whether its board is on.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use provatia_api::{InvalidField, RequestError, from_path, parameter};
use provatia_kernel_client::{Client, ContentDescription, OutcomeDescription};
use quick_cache::Weighter;
use quick_cache::sync::Cache;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgConnection;
use tokio::sync::OnceCell;
use tokio::time::Instant;
use utoipa::ToSchema;

use crate::api::kernel;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::database::{directory_transaction, organization_transaction};
use crate::examinations::entries::{AdmittedAttempt, admitted_columns};
use crate::examinations::offered_test::described_scoring;
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::{ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;
use crate::results::candidate::{MAX_OUTCOMES_READ, least, outcomes_for_candidates};
use crate::results::ranks::DecidingAttempt;
use crate::results::{self, Standing};
use crate::state::ApiState;

/// The rows of a page of a board.
const ROWS_A_PAGE: usize = 100;

/// How long a board is served as it was read, whatever the number of people
/// who read it (`specs/platform/score-board` "Readings of a board").
const KEPT_FOR: Duration = Duration::from_secs(5);

/// The bytes of pages of boards an instance keeps: some 1,000 of 100 rows of
/// 4 outcomes. Chosen, not measured.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The boards read in the period of [`KEPT_FOR`] that goes on, and the pages
/// read of them. Periods are counted on the runtime's clock from when the
/// instance started; the first request of one drops the boards of the last.
#[derive(Debug)]
pub(crate) struct Boards {
    since: Instant,
    read: Mutex<(u64, HashMap<ExaminationId, Shared<Board>>)>,
    /// By examination, page, and period, each as the JSON it is answered with.
    pages: Cache<(ExaminationId, usize, u64), Read<Bytes>, Weight>,
}

/// What was read, or how the reading failed: who asks in the same period is
/// answered the same, and does not ask the database or the kernel again.
type Read<T> = Result<T, (Code, String)>;

/// What the first who asks for it reads, and the others wait for.
type Shared<T> = Arc<OnceCell<Read<T>>>;

/// The weight of a page kept: its bytes, and roughly what stands around them.
#[derive(Debug, Clone)]
struct Weight;

impl Weighter<(ExaminationId, usize, u64), Read<Bytes>> for Weight {
    fn weight(&self, _: &(ExaminationId, usize, u64), page: &Read<Bytes>) -> u64 {
        128 + page.as_ref().map_or(0, |page| page.len() as u64)
    }
}

impl Default for Boards {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            read: Mutex::default(),
            pages: Cache::with_weighter(1024, MAX_BYTES, Weight),
        }
    }
}

impl Boards {
    /// The period that goes on, and the board of `examination` in it.
    fn now(&self, examination: ExaminationId) -> (u64, Shared<Board>) {
        let period = self.since.elapsed().as_secs() / KEPT_FOR.as_secs();
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if read.0 != period {
            *read = (period, HashMap::new());
        }
        (period, Arc::clone(read.1.entry(examination).or_default()))
    }
}

/// What everyone who asks in the period is answered of `result`.
fn kept<T>(result: Result<T, ApiError>) -> Read<T> {
    result.map_err(|error| (error.code(), error.detail().to_owned()))
}

/// The answer to one of them.
fn answer<T>(read: Result<T, &(Code, String)>) -> Result<T, ApiError> {
    read.map_err(|(code, detail)| ApiError::new(*code, detail))
}

/// A board as it was read in a period.
#[derive(Debug)]
struct Board {
    organization: OrganizationId,
    examination: Examination,
    client: Client,
    description: Arc<ContentDescription>,
    /// Its rows, in the order shown.
    rows: Vec<Row>,
}

/// An outcome a board shows, a column of it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = BoardOutcome)]
struct BoardOutcome {
    /// The outcome's identifier, such as `SCORE`.
    identifier: String,
    /// The label the test gives it, its `interpretation`; absent for the
    /// `SCORE` of a test that declares no outcome for candidates, and for a
    /// boolean `PASS` that the test gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The least value the test declares it normally takes, if it does and
    /// that is not 0; absent while the versions of the test that scored the
    /// results of the page declare different ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    minimum: Option<f64>,
    /// The greatest value the test declares it normally takes, if it does;
    /// absent while the versions of the test that scored the results of the
    /// page declare different ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
    /// The least value that passes, where the test declares one; absent while
    /// the versions of the test that scored the results of the page declare
    /// different ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pass_score: Option<f64>,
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
    /// numbers, those whose result awaits a score after every other.
    rows: Vec<BoardRow>,
    /// The released entries whose result awaits a score, on every page.
    #[schema(minimum = 0)]
    awaiting_score: i64,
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

/// An entry that a board shows, and the attempt whose result it shows.
#[derive(Debug, sqlx::FromRow)]
struct Row {
    /// The entry's number.
    number: i32,
    #[sqlx(flatten)]
    attempt: AdmittedAttempt,
}

impl Row {
    /// Whether the result it shows, of `examination`, awaits a score.
    fn awaits_score(&self, examination: &Examination) -> bool {
        Standing::kept(examination, &self.attempt) != Standing::Final
    }
}

/// The rows of the board of `examination`, in the order shown: of each
/// released entry that is not withdrawn, the last, or the first where that
/// decides, of its completed attempts whose result is neither cancelled nor
/// open to its candidate's choice (`specs/platform/score-board` "What the
/// board shows" and "Row by the first attempt"). An entry with none has no
/// row, nor has one whose attempt was terminated ("No row of a terminated
/// attempt"), cancelled or not. Those whose result awaits a score come last.
async fn list_rows(
    transaction: &mut PgConnection,
    examination: &Examination,
) -> Result<Vec<Row>, sqlx::Error> {
    let deciding = DecidingAttempt::of(examination.settings.solutions_shown);
    let mut rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT *
         FROM (SELECT DISTINCT ON (entry.entry_id) entry.number, ",
        admitted_columns!("attempt"),
        "      FROM entries AS entry
               JOIN entry_attempts AS attempt USING (organization_id, entry_id)
               WHERE entry.examination_id = $1 AND entry.released_at IS NOT NULL
                 AND entry.state <> 'withdrawn' AND attempt.completed_at IS NOT NULL
                 AND (",
        terminated!("attempt"),
        "     OR (attempt.chosen IS DISTINCT FROM 'cancelled'
                          AND (attempt.chosen IS NOT NULL OR NOT $2)))
               ORDER BY entry.entry_id, CASE WHEN $3 THEN attempt.started_at END,
                        attempt.started_at DESC) AS shown
         WHERE NOT terminated ORDER BY number"
    ))
    .bind(examination.id)
    .bind(examination.choosing())
    .bind(deciding == DecidingAttempt::First)
    .fetch_all(transaction)
    .await?;
    rows.sort_by_key(|row| row.awaits_score(examination));
    Ok(rows)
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

/// The refusal of a board that is off, or of an examination that is none or
/// is not published yet.
fn no_board() -> ApiError {
    ApiError::not_found("no published examination with this identifier has its score board on")
}

/// The board of `examination` as it is now, without the results of any page.
async fn read_board(state: &ApiState, examination: ExaminationId) -> Result<Board, ApiError> {
    let organization = organization_of(state, examination)
        .await?
        .ok_or_else(no_board)?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let examination = examinations::load(&mut transaction, examination)
        .await?
        .filter(|found| found.settings.score_board && found.state != ExaminationState::Draft)
        .ok_or_else(no_board)?;
    let rows = list_rows(&mut transaction, &examination).await?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let description = described_scoring(state, &client, organization, &examination)
        .await
        .map_err(|error| kernel::failure(&error))?;
    Ok(Board {
        organization,
        examination,
        client,
        description,
        rows,
    })
}

/// `count` as the API writes a number of rows or pages.
fn number(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

impl Board {
    /// How many pages the board has.
    fn pages(&self) -> usize {
        self.rows.len().div_ceil(ROWS_A_PAGE).max(1)
    }

    /// The page `page` of the board, as JSON, with the results the kernel
    /// holds now of its rows: none, past the last.
    async fn read_page(&self, state: &ApiState, page: usize) -> Result<Bytes, ApiError> {
        let rows = self.rows.chunks(ROWS_A_PAGE).nth(page - 1).unwrap_or(&[]);
        let shown: Vec<&AdmittedAttempt> = rows.iter().map(|row| &row.attempt).collect();
        let reader = (state, &self.client);
        let (mut held, versions) =
            results::read_described(reader, self.organization, &self.examination, &shown).await?;
        let mut read = outcomes_for_candidates(&self.description);
        read.truncate(MAX_OUTCOMES_READ);
        // That of every value under the heading, or none where two versions
        // of the test, as once a rescoring has skipped an attempt, declare two.
        let declared = |identifier: &str, bound: fn(&OutcomeDescription) -> Option<f64>| {
            let of = |described: &ContentDescription| bound(described.outcome(identifier)?);
            let mut bounds = held.values().map(|result| of(versions.of(result)));
            let first = bounds.next().unwrap_or_else(|| of(&self.description));
            first.filter(|_| bounds.all(|bound| bound == first))
        };
        let outcomes = read
            .iter()
            .map(|(identifier, label)| BoardOutcome {
                identifier: identifier.as_str().to_owned(),
                label: label.clone(),
                minimum: declared(identifier.as_str(), least),
                maximum: declared(identifier.as_str(), |outcome| outcome.maximum),
                pass_score: declared(identifier.as_str(), |outcome| outcome.mastery),
            })
            .collect();
        let view = BoardView {
            title: self.examination.settings.title.clone().into(),
            closed: self.examination.state == ExaminationState::Closed,
            rows: rows
                .iter()
                .filter_map(|row| {
                    let result = held.remove(&row.attempt.id)?;
                    let value = |identifier| Some(result.settled(identifier)?.0.clone());
                    Some(BoardRow {
                        number: row.number,
                        values: read.iter().map(|(outcome, _)| value(outcome)).collect(),
                    })
                })
                .collect(),
            outcomes,
            awaiting_score: number(
                (self.rows.iter())
                    .filter(|row| row.awaits_score(&self.examination))
                    .count(),
            ),
            page: number(page),
            pages: number(self.pages()),
        };
        Ok(serde_json::to_vec(&view).expect("a page serialises").into())
    }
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
                   result awaits a score after every other, and how many of these there are. It names no \
                   candidate, attempt, or time. An instance reads it at most once every 5 seconds, whoever asks.",
    params(("examination" = ExaminationId, Path, description = "The examination"), BoardQuery),
    responses(
        (status = 200, description = "The page of the board", body = BoardView),
        (status = 404, description = "No published or closed examination with the identifier has its score board on: `not_found`"),
        KernelProblems,
    ),
)]
pub(crate) async fn read(
    State(state): State<ApiState>,
    examination: Result<Path<String>, PathRejection>,
    query: Result<Query<BoardQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let examination: ExaminationId = from_path(&examination?.0).map_err(|_| no_board())?;
    let page = query?.0.page.map_or(Ok(1), |page| {
        parameter::non_negative_integer("page", &page)
            .ok()
            .and_then(|page| usize::try_from(page).ok())
            .filter(|page| *page >= 1)
            .ok_or_else(|| {
                RequestError::Invalid(vec![InvalidField::new(
                    "page",
                    "must be a whole number of 1 or more",
                )])
            })
    })?;
    let (period, board) = state.boards.now(examination);
    // Boxed, as the attempts of the kernel it reads are large.
    let board = board
        .get_or_init(async || kept(Box::pin(read_board(&state, examination)).await))
        .await;
    let board = answer(board.as_ref())?;
    let read = if page > board.pages() {
        // Not kept, since there are as many as anyone asks for.
        kept(board.read_page(&state, page).await)
    } else {
        let read =
            async { Ok::<_, Infallible>(kept(Box::pin(board.read_page(&state, page)).await)) };
        let key = (examination, page, period);
        let Ok(read) = state.boards.pages.get_or_insert_async(&key, read).await;
        read
    };
    Ok((
        [(CONTENT_TYPE, "application/json")],
        answer(read.as_ref())?.clone(),
    ))
}
