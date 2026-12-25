//! Reading and changing examinations. The module owns the table
//! `examinations`.

use std::collections::BTreeMap;

use provatia_api::PageRequest;
use provatia_kernel_client::DeliveryId;
use sqlx::{PgConnection, QueryBuilder};
use time::OffsetDateTime;
use uuid::Uuid;

use super::awaited::Awaiting;
use super::closing::ADMISSION_AT_WORK;
use super::context::ContextValues;
use super::settings::{CandidatesRead, NewExamination, ResultsReleased, SolutionsShown};
use super::supports::OfferedSupports;
use super::window::Window;
use super::{Examination, ExaminationState, linking, part_schedule, rank};
use crate::candidates::photos;
use crate::cohort_scoring::settings::{self, CohortScore};
use crate::id::{ExaminationId, OrganizationId, TestId};
use crate::marking::settings::{MarkingSettings, StatedSettings};
use crate::queue::{self, Kind};
use crate::safe_exam_browser::configuration::Configuration;

/// An examination as the database holds it.
#[derive(sqlx::FromRow)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
struct Row {
    examination_id: Uuid,
    title: String,
    test_id: String,
    test_version: i32,
    opens_at: OffsetDateTime,
    closes_at: OffsetDateTime,
    ends_at: Option<OffsetDateTime>,
    attempt_limit: i32,
    markers: i32,
    tolerance: Option<f64>,
    resolution: Option<String>,
    candidates_read: String,
    admission: String,
    device_check: String,
    end_waits_for_answers: bool,
    answers_final_when_chosen: bool,
    exposure_limit_percent: Option<i32>,
    break_minutes: Option<i32>,
    start_code_minutes: Option<i32>,
    part_schedule: serde_json::Value,
    linking_items: Vec<String>,
    time_warning_minutes: i32,
    offered_supports: Option<String>,
    results_released: String,
    solutions_shown: Option<String>,
    candidates_may_cancel: bool,
    state: String,
    delivery_id: Option<String>,
    end_changes: i32,
    rescored: bool,
    suspended: bool,
    context_values: String,
    cohort_scores: serde_json::Value,
    rank: Option<serde_json::Value>,
    score_board: bool,
    score_reports: bool,
    marker_comments_shown: bool,
    safe_exam_browser: bool,
    browser_exam_keys: Vec<String>,
    safe_exam_browser_config_key: Option<String>,
    created_at: OffsetDateTime,
}

/// The columns of [`Row`].
macro_rules! examination_columns {
    () => {
        "examination_id, title, test_id, test_version, opens_at, closes_at, ends_at,
         attempt_limit, markers, tolerance, resolution, candidates_read, admission,
         device_check, end_waits_for_answers, answers_final_when_chosen,
         exposure_limit_percent, break_minutes, start_code_minutes,
         part_schedule, linking_items, time_warning_minutes,
         offered_supports, results_released,
         solutions_shown, candidates_may_cancel, state, delivery_id, end_changes, rescored,
         suspended, context_values, cohort_scores, rank,
         score_board, score_reports, marker_comments_shown, safe_exam_browser, browser_exam_keys,
         safe_exam_browser_config_key, created_at"
    };
}

/// The columns of [`Row`] for a list, which reads no context values and no
/// linking items: the context values of one examination may hold 64 KiB of
/// JSON, of which 100 took 643 MB to read, and its linking items 1,000
/// identifiers.
macro_rules! listed_examination_columns {
    () => {
        "examination_id, title, test_id, test_version, opens_at, closes_at, ends_at,
         attempt_limit, markers, tolerance, resolution, candidates_read, admission,
         device_check, end_waits_for_answers, answers_final_when_chosen,
         exposure_limit_percent, break_minutes, start_code_minutes,
         part_schedule, '{}'::text[] AS linking_items, time_warning_minutes,
         offered_supports, results_released,
         solutions_shown, candidates_may_cancel, state, delivery_id, end_changes, rescored,
         suspended, '{}' AS context_values, cohort_scores,
         rank, score_board, score_reports, marker_comments_shown, safe_exam_browser,
         browser_exam_keys,
         safe_exam_browser_config_key, created_at"
    };
}

impl From<Row> for Examination {
    fn from(row: Row) -> Self {
        Self {
            id: ExaminationId::from(row.examination_id),
            title: row.title,
            test: row
                .test_id
                .parse()
                .expect("the database holds a test's identifier"),
            test_version: row.test_version,
            window: Window::new(row.opens_at, row.closes_at, row.ends_at)
                .expect("the database holds a window"),
            attempt_limit: row.attempt_limit,
            marking: MarkingSettings::new(StatedSettings {
                markers: row.markers,
                tolerance: row.tolerance,
                resolution: row.resolution.map(|resolution| {
                    resolution
                        .parse()
                        .expect("the database holds a resolution of two marks")
                }),
            })
            .expect("the database holds marking settings that go together"),
            admission: row
                .admission
                .parse()
                .expect("the database holds a way of admission"),
            device_check: row
                .device_check
                .parse()
                .expect("the database holds a device check"),
            end_waits_for_answers: row.end_waits_for_answers,
            answers_final_when_chosen: row.answers_final_when_chosen,
            exposure_limit_percent: row.exposure_limit_percent,
            break_minutes: row.break_minutes,
            start_code_minutes: row.start_code_minutes,
            part_schedule: part_schedule::from_database(row.part_schedule),
            linking_items: linking::from_database(row.linking_items),
            time_warning_minutes: row.time_warning_minutes,
            offered_supports: row.offered_supports.map(|text| {
                OfferedSupports::read(text).expect("the database holds offered supports")
            }),
            candidates_read: row
                .candidates_read
                .parse()
                .expect("the database holds a value of what candidates read"),
            results_released: row
                .results_released
                .parse()
                .expect("the database holds a value of when results are released"),
            solutions_shown: row.solutions_shown.map(|shown| {
                shown
                    .parse()
                    .expect("the database holds a value of when solutions are shown")
            }),
            candidates_may_cancel: row.candidates_may_cancel,
            state: row
                .state
                .parse()
                .expect("the database holds a state of an examination"),
            delivery: row.delivery_id.map(DeliveryId::from),
            end_changes: row.end_changes,
            rescored: row.rescored,
            suspended: row.suspended,
            context_values: ContextValues::from_json(&row.context_values)
                .expect("the database holds values of context variables"),
            cohort_scores: settings::from_database(row.cohort_scores),
            rank: rank::from_database(row.rank),
            score_board: row.score_board,
            score_reports: row.score_reports,
            marker_comments_shown: row.marker_comments_shown,
            safe_exam_browser: row.safe_exam_browser,
            browser_exam_keys: row.browser_exam_keys,
            config_key: row.safe_exam_browser_config_key,
            created_at: row.created_at,
        }
    }
}

/// The examinations a list asks for.
#[derive(Debug, Default)]
pub struct ExaminationQuery<'a> {
    /// Only these examinations, if given.
    pub examinations: Option<&'a [ExaminationId]>,
    /// Only the examinations in this state, if given.
    pub state: Option<ExaminationState>,
    /// Only the examinations that offer this test, in any version, if given.
    pub test: Option<TestId>,
    /// Only the examinations that use content these references name, if
    /// given.
    pub references: Option<&'a ContentReferences<'a>>,
    /// Only those that await something, or nothing, if given.
    pub(crate) awaiting: Option<Awaiting>,
    /// The page, or every examination when `None`.
    pub page: Option<PageRequest>,
    /// The order of the examinations, and of the pages.
    pub order: ExaminationOrder,
}

provatia_api::named_values! {
    /// The order of a list of examinations.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum ExaminationOrder("an order of examinations", "The order of a list of examinations.") {
        /// The one created first is first.
        #[default]
        Oldest = "oldest",
        /// The one created last is first.
        Newest = "newest",
    }
}

/// What may reference content of the item bank: an examination uses it
/// when it offers one of `tests`, at any version, or one of
/// `test_versions`, or when its delivery is one of `deliveries`.
#[derive(Debug, Default)]
pub struct ContentReferences<'a> {
    /// Tests.
    pub tests: &'a [TestId],
    /// Test versions, each a test and the number of its version.
    pub test_versions: &'a [(TestId, i32)],
    /// Deliveries of the kernel.
    pub deliveries: &'a [DeliveryId],
}

/// The columns of an examination that a request sets: those of
/// [`super::settings::Settings`].
macro_rules! setting_columns {
    () => {
        "title, test_id, test_version, opens_at, closes_at, ends_at, attempt_limit,
         candidates_read, context_values, markers, tolerance, resolution, cohort_scores,
         results_released, admission, rank, end_waits_for_answers, time_warning_minutes,
         offered_supports, solutions_shown, candidates_may_cancel, score_board,
         answers_final_when_chosen, score_reports, marker_comments_shown, exposure_limit_percent,
         part_schedule,
         linking_items, safe_exam_browser, browser_exam_keys, device_check, start_code_minutes,
         break_minutes"
    };
}

/// Creates the draft examination `examination` in the organisation
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: &NewExamination,
) -> Result<Examination, sqlx::Error> {
    let row: Row = sqlx::query_as(concat!(
        "INSERT INTO examinations (organization_id, examination_id, ",
        setting_columns!(),
        ") SELECT $1, $2, ",
        setting_columns!(),
        " FROM jsonb_populate_record(NULL::examinations, $3) RETURNING ",
        examination_columns!()
    ))
    .bind(organization.uuid())
    .bind(ExaminationId::generate().uuid())
    .bind(examination.columns())
    .fetch_one(transaction)
    .await?;
    Ok(row.into())
}

/// The examination `examination`, of the organisation `transaction` acts
/// for, if it has one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE examination_id = $1"
    ))
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Examination::from))
}

/// The examination `examination`, as [`load`] reads it, locked until
/// `transaction` ends, so that two requests change it one after the other; a
/// row that refers to it, such as a response to mark, is written meanwhile.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE examination_id = $1 FOR NO KEY UPDATE"
    ))
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Examination::from))
}

/// The examination `examination`, as [`load`] reads it, locked until
/// `transaction` ends against a change of it, and not against another
/// transaction that locks it so.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock_shared(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE examination_id = $1 FOR SHARE"
    ))
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Examination::from))
}

/// An examination as its delivery names it.
#[derive(Debug, Clone)]
pub struct Delivered {
    /// The examination.
    pub examination: ExaminationId,
    /// The test it delivers, as the kernel names it.
    pub test: provatia_kernel_client::TestId,
    /// The number of the test's version.
    pub test_version: u32,
    /// What its candidates read once their result is released.
    pub candidates_read: CandidatesRead,
    /// When its results are released.
    pub results_released: ResultsReleased,
    /// When its candidates read the solutions, where they read them.
    pub solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel a result.
    pub candidates_may_cancel: bool,
    /// Whether it is closed.
    pub closed: bool,
    /// Whether an entry of it is released.
    pub released: bool,
    /// Its cohort scores.
    pub cohort_scores: Vec<CohortScore>,
}

/// A delivery, its examination, test, and version, what its candidates
/// read and when, when they read the solutions, whether they may cancel a
/// result, its state, whether an entry of it is released, and its cohort
/// scores.
type DeliveryRow = (
    String,
    Uuid,
    String,
    i32,
    String,
    String,
    Option<String>,
    bool,
    String,
    bool,
    serde_json::Value,
);

/// The examination whose delivery is each of `deliveries`, and each of
/// `examinations` that has a delivery, of the organisation `transaction`
/// acts for, by delivery; a delivery of none is left out.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the database holds a version of a test below 1.
pub async fn list_by_delivery(
    transaction: &mut PgConnection,
    deliveries: &[DeliveryId],
    examinations: &[ExaminationId],
) -> Result<BTreeMap<DeliveryId, Delivered>, sqlx::Error> {
    let deliveries: Vec<&str> = deliveries.iter().map(DeliveryId::as_str).collect();
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let rows: Vec<DeliveryRow> = sqlx::query_as(
        "SELECT delivery_id, examination_id, test_id, test_version, candidates_read,
                results_released, solutions_shown, candidates_may_cancel, state,
                EXISTS (SELECT FROM entries
                        WHERE entries.examination_id = examinations.examination_id
                          AND released_at IS NOT NULL),
                cohort_scores
         FROM examinations
         WHERE delivery_id = ANY($1) OR (examination_id = ANY($2) AND delivery_id IS NOT NULL)",
    )
    .bind(&deliveries)
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let (
                delivery,
                examination,
                test,
                version,
                read,
                released_when,
                shown,
                cancel,
                state,
                released,
                cohort_scores,
            ) = row;
            let delivered = Delivered {
                examination: ExaminationId::from(examination),
                test: provatia_kernel_client::TestId::from(test),
                test_version: u32::try_from(version).expect("a test version is positive"),
                candidates_read: read
                    .parse()
                    .expect("the database holds a value of what candidates read"),
                results_released: released_when
                    .parse()
                    .expect("the database holds a value of when results are released"),
                solutions_shown: shown.map(|shown| {
                    shown
                        .parse()
                        .expect("the database holds a value of when solutions are shown")
                }),
                candidates_may_cancel: cancel,
                closed: state == ExaminationState::Closed.name(),
                released,
                cohort_scores: settings::from_database(cohort_scores),
            };
            (DeliveryId::from(delivery), delivered)
        })
        .collect())
}

/// The examination whose delivery is `delivery`, of the organisation
/// `transaction` acts for, if it has one, locked until the transaction
/// ends.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock_by_delivery(
    transaction: &mut PgConnection,
    delivery: &DeliveryId,
) -> Result<Option<Examination>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE delivery_id = $1 FOR NO KEY UPDATE"
    ))
    .bind(delivery.as_str())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Examination::from))
}

/// What the candidates read of each of `examinations`, and of each whose
/// delivery is one of `deliveries`, of the organisation `transaction` acts
/// for, each locked as [`lock`] does, in order of identifier.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the database holds a value this release does not name.
pub async fn lock_each(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
    deliveries: &[&DeliveryId],
) -> Result<BTreeMap<ExaminationId, CandidatesRead>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let deliveries: Vec<&str> = deliveries.iter().map(|named| named.as_str()).collect();
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT examination_id, candidates_read FROM examinations
         WHERE examination_id = ANY($1) OR delivery_id = ANY($2)
         ORDER BY examination_id FOR NO KEY UPDATE",
    )
    .bind(&examinations)
    .bind(&deliveries)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(examination, read)| {
            let read = read
                .parse()
                .expect("the database holds a value of what candidates read");
            (ExaminationId::from(examination), read)
        })
        .collect())
}

/// The first `closes_at` after `time` of the published examinations of the
/// organisation `transaction` acts for, or `None` when none has one.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn load_closes_after(
    transaction: &mut PgConnection,
    time: OffsetDateTime,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(closes_at) FROM examinations WHERE state = 'published' AND closes_at > $1",
    )
    .bind(time)
    .fetch_one(transaction)
    .await
}

/// The published examinations of the organisation `transaction` acts for
/// whose `closes_at` is at or before `time`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_closing_by(
    transaction: &mut PgConnection,
    time: OffsetDateTime,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let closing: Vec<Uuid> = sqlx::query_scalar(
        "SELECT examination_id FROM examinations WHERE state = 'published' AND closes_at <= $1",
    )
    .bind(time)
    .fetch_all(transaction)
    .await?;
    Ok(closing.into_iter().map(ExaminationId::from).collect())
}

/// Whether one of `examinations`, of the organisation `transaction` acts
/// for, is published and its `closes_at` at or before `time`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_any_closing_by(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
    time: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM examinations
                        WHERE examination_id = ANY($1) AND state = 'published'
                          AND closes_at <= $2)",
    )
    .bind(uuids(examinations))
    .bind(time)
    .fetch_one(transaction)
    .await
}

/// Locks every examination of the organisation `transaction` acts for, so
/// that none is published or changed until the transaction ends, and
/// returns those that are published.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_published(
    transaction: &mut PgConnection,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let locked: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT examination_id, state FROM examinations ORDER BY examination_id FOR UPDATE",
    )
    .fetch_all(transaction)
    .await?;
    Ok(locked
        .into_iter()
        .filter(|(_, state)| matches!(state.parse(), Ok(ExaminationState::Published)))
        .map(|(examination, _)| ExaminationId::from(examination))
        .collect())
}

/// The delivery of each published examination of the organisation
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_published_deliveries(
    transaction: &mut PgConnection,
) -> Result<Vec<DeliveryId>, sqlx::Error> {
    let deliveries: Vec<String> = sqlx::query_scalar(
        "SELECT delivery_id FROM examinations WHERE state = 'published' ORDER BY examination_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(deliveries.into_iter().map(DeliveryId::from).collect())
}

/// The examinations of the organisation `transaction` acts for that
/// `query` asks for, in the order it names, that of their identifiers or the
/// reverse, each without its context values and its linking items; with a
/// page, one more than the page holds when another follows. The statement
/// holds the conditions given alone, so that its plan is one for them.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    query: &ExaminationQuery<'_>,
) -> Result<Vec<Examination>, sqlx::Error> {
    let mut statement = QueryBuilder::new(concat!(
        "SELECT ",
        listed_examination_columns!(),
        " FROM examinations AS examination WHERE true"
    ));
    if let Some(references) = query.references {
        let tests: Vec<String> = references.tests.iter().map(ToString::to_string).collect();
        let (pinning_tests, pinning_versions): (Vec<String>, Vec<i32>) = references
            .test_versions
            .iter()
            .map(|(test, version)| (test.to_string(), *version))
            .unzip();
        let deliveries: Vec<&str> = references
            .deliveries
            .iter()
            .map(DeliveryId::as_str)
            .collect();
        statement
            .push(" AND (test_id = ANY(")
            .push_bind(tests)
            .push(") OR (test_id, test_version) IN (SELECT * FROM unnest(")
            .push_bind(pinning_tests)
            .push(", ")
            .push_bind(pinning_versions)
            .push(")) OR delivery_id = ANY(")
            .push_bind(deliveries)
            .push("))");
    }
    if let Some(examinations) = query.examinations {
        statement
            .push(" AND examination_id = ANY(")
            .push_bind(uuids(examinations))
            .push(")");
    }
    if let Some(state) = query.state {
        statement.push(" AND state = ").push_bind(state.name());
    }
    if let Some(test) = query.test {
        statement
            .push(" AND test_id = ")
            .push_bind(test.to_string());
    }
    let (follows, direction) = match query.order {
        ExaminationOrder::Oldest => (">", "ASC"),
        ExaminationOrder::Newest => ("<", "DESC"),
    };
    if let Some(awaiting) = query.awaiting {
        awaiting.push(
            &mut statement,
            query.state.map(ExaminationState::name),
            query.page.and_then(PageRequest::after),
            (follows, direction),
            query.page.map(PageRequest::rows_to_fetch),
        );
    }
    if let Some(after) = query.page.and_then(PageRequest::after) {
        statement
            .push(" AND examination_id ")
            .push(follows)
            .push(" ")
            .push_bind(after);
    }
    statement.push(" ORDER BY examination_id ").push(direction);
    if let Some(page) = query.page {
        statement.push(" LIMIT ").push_bind(page.rows_to_fetch());
    }
    let rows: Vec<Row> = statement.build_query_as().fetch_all(transaction).await?;
    Ok(rows.into_iter().map(Examination::from).collect())
}

/// The condition on an examination, named `examination`, that it is closed,
/// releases its results as each attempt is completed, and offers its
/// candidates to cancel them, and that an entry of it is not withdrawn nor
/// released and has a completed attempt whose result is not cancelled: one
/// kept at the close, which then releases it.
macro_rules! kept_at_close {
    () => {
        "examination.state = 'closed' AND examination.results_released = 'at_completion'
         AND examination.candidates_may_cancel
         AND EXISTS (SELECT FROM entries AS entry
                     WHERE entry.examination_id = examination.examination_id
                       AND entry.state <> 'withdrawn' AND entry.released_at IS NULL
                       AND EXISTS (SELECT FROM entry_attempts AS attempt
                                   WHERE attempt.entry_id = entry.entry_id
                                     AND attempt.completed_at IS NOT NULL
                                     AND attempt.chosen IS DISTINCT FROM 'cancelled'))"
    };
}

/// The closed examinations of the organisation `transaction` acts for with
/// an entry whose result was kept at the close and is not released.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_kept_at_close(
    transaction: &mut PgConnection,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let kept: Vec<Uuid> = sqlx::query_scalar(concat!(
        "SELECT examination_id FROM examinations AS examination WHERE ",
        kept_at_close!()
    ))
    .fetch_all(transaction)
    .await?;
    Ok(kept.into_iter().map(ExaminationId::from).collect())
}

/// Whether a closed examination of the organisation `transaction` acts for
/// has an entry whose result was kept at the close and is not released.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_any_kept_at_close(transaction: &mut PgConnection) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT EXISTS (SELECT FROM examinations AS examination WHERE ",
        kept_at_close!(),
        ")"
    ))
    .fetch_one(transaction)
    .await
}

/// Gives the examination `examination` what `given` holds, and returns it;
/// `None` when it holds that already.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    given: &NewExamination,
) -> Result<Option<Examination>, sqlx::Error> {
    // The examination with the settings given in the place of its own is
    // the examination itself when they change nothing.
    let row: Option<Row> = sqlx::query_as(concat!(
        "UPDATE examinations SET (",
        setting_columns!(),
        ") = (SELECT ",
        setting_columns!(),
        " FROM jsonb_populate_record(NULL::examinations, $2))
         WHERE examination_id = $1
           AND examinations IS DISTINCT FROM jsonb_populate_record(examinations, $2)
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination.uuid())
    .bind(given.columns())
    .fetch_optional(&mut *transaction)
    .await?;
    let changed = row.map(Examination::from);
    match &changed {
        Some(published) if published.state == ExaminationState::Published => {
            queue_end_of_admission(transaction, published).await?;
        }
        Some(draft) if draft.state == ExaminationState::Draft => {
            photos::update_due(transaction, examination, None).await?;
        }
        _ => {}
    }
    Ok(changed)
}

/// Records that the kernel has accepted to rescore the examination
/// `examination`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_rescored(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE examinations SET rescored = true WHERE examination_id = $1")
        .bind(examination.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records whether every attempt of the examination `examination` is
/// `suspended`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_suspended(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    suspended: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE examinations SET suspended = $2 WHERE examination_id = $1")
        .bind(examination.uuid())
        .bind(suspended)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Counts a change of the end, the schedule, or the Browser Exam Keys of the
/// delivery of the examination `examination` as recorded.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_end_changes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE examinations SET end_changes = end_changes + 1 WHERE examination_id = $1")
        .bind(examination.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records the publication of the draft `examination` with its delivery
/// `delivery` and, for an examination taken in Safe Exam Browser, its
/// configuration file and the file's Config Key, and returns it.
///
/// # Errors
///
/// Returns the database's error, and a row not found when the examination
/// is not a draft.
pub async fn update_delivery(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    delivery: &DeliveryId,
    configuration: Option<&Configuration>,
) -> Result<Examination, sqlx::Error> {
    let row: Row = sqlx::query_as(concat!(
        "UPDATE examinations
         SET state = 'published', delivery_id = $2, safe_exam_browser_configuration = $3,
             safe_exam_browser_config_key = $4
         WHERE examination_id = $1 AND state = 'draft'
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination.uuid())
    .bind(delivery.as_str())
    .bind(configuration.map(Configuration::file))
    .bind(configuration.map(Configuration::config_key))
    .fetch_one(&mut *transaction)
    .await?;
    let published = Examination::from(row);
    queue_end_of_admission(transaction, &published).await?;
    Ok(published)
}

/// The configuration file of Safe Exam Browser of the published examination
/// `examination`, of the organisation `transaction` acts for, if it has
/// one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_safe_exam_browser_configuration(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let file: Option<Option<Vec<u8>>> = sqlx::query_scalar(
        "SELECT safe_exam_browser_configuration FROM examinations WHERE examination_id = $1",
    )
    .bind(examination.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(file.flatten())
}

/// Moves the examination `examination` from the state `from` to `to`, and
/// returns it; `None` when it is not in `from`. A move to `closed` records
/// when, from which its retention and that of its candidates' photos count.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_state(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    from: ExaminationState,
    to: ExaminationState,
) -> Result<Option<Examination>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "UPDATE examinations
         SET state = $3, closed_at = CASE WHEN $3 = 'closed' THEN now() ELSE closed_at END
         WHERE examination_id = $1 AND state = $2
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination.uuid())
    .bind(from.name())
    .bind(to.name())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Examination::from))
}

/// Deletes the examination `examination` with every row that refers to it,
/// and whether it existed.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<bool, sqlx::Error> {
    photos::update_due(transaction, examination, None).await?;
    let deleted = sqlx::query("DELETE FROM examinations WHERE examination_id = $1")
        .bind(examination.uuid())
        .execute(&mut *transaction)
        .await?;
    Ok(deleted.rows_affected() == 1)
}

/// `examinations` as the database holds them.
fn uuids(examinations: &[ExaminationId]) -> Vec<Uuid> {
    examinations.iter().map(|named| named.uuid()).collect()
}

/// Queues the end of the admission of `published`, an examination of the
/// organisation `transaction` acts for, once its `closes_at` has passed.
async fn queue_end_of_admission(
    transaction: &mut PgConnection,
    published: &Examination,
) -> Result<(), sqlx::Error> {
    let ends_at = published.window.closes_at() + ADMISSION_AT_WORK;
    queue::insert(transaction, Kind::Closes, ends_at).await
}
