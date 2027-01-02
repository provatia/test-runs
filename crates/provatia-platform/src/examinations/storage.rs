//! Reading and changing examinations. The module owns the table
//! `examinations`.

use std::collections::BTreeMap;

use provatia_api::PageRequest;
use provatia_authoring::CohortScore;
use provatia_kernel_client::DeliveryId;
use provatia_service::outages::Outage;
use sqlx::types::Json;
use sqlx::{PgConnection, QueryBuilder};
use time::OffsetDateTime;

use super::awaited::Awaiting;
use super::closing::ADMISSION_AT_WORK;
use super::entries::to_release;
use super::settings::{CandidatesRead, ExaminationSettings, ResultsReleased, SolutionsShown};
use super::{Examination, ExaminationState};
use crate::candidates::photos;
use crate::id::{EntryId, ExaminationId, OrganizationId, TestId};
use crate::queue::{self, Kind};
use crate::safe_exam_browser::configuration::Configuration;

/// Why no result of an examination counts now, of one named `$examination`, as
/// a [`HeldBack`](super::HeldBack), NULL where they do. A rescoring asked for
/// whose acceptance is not known goes on as well. Where results are released as
/// each attempt is completed, a cohort score needs no other attempt, and none
/// awaits a computation over all.
macro_rules! held_back {
    ($examination:literal) => {
        concat!(
            "(CASE WHEN EXISTS (
                 SELECT FROM rescorings AS rescoring
                 WHERE rescoring.examination_id = ",
            $examination,
            ".examination_id
                   AND (rescoring.number > coalesce(",
            $examination,
            ".rescorings_ended, 0)) IS NOT FALSE)
             THEN 'rescoring'
             ELSE (SELECT CASE WHEN computation.due_at IS NOT NULL THEN 'computing'
                               WHEN computation.scale IS NULL THEN 'cohort_scores' END
                   FROM (SELECT ",
            $examination,
            ".examination_id) AS scored
                        LEFT JOIN cohort_computations AS computation USING (examination_id)
                   WHERE ",
            $examination,
            ".cohort_scores <> '[]' AND ",
            $examination,
            ".results_released = 'by_staff') END)"
        )
    };
}
pub(crate) use held_back;

/// The columns of an [`Examination`]. A list reads its rooms, its context
/// values, and the outages as empty: the context values of one examination may
/// hold 64 KiB of JSON, of which 100 took 643 MB to read, and it may name 1,000
/// rooms.
macro_rules! examination_columns {
    () => {
        examination_columns!(
            "examinations",
            "rooms",
            "context_values",
            "(SELECT coalesce(jsonb_agg(outage ORDER BY outage.ended_at), '[]')
              FROM kernel_outages AS outage
              WHERE state <> 'draft' AND outage.ended_at > opens_at
                AND outage.began_at < coalesce(closed_at, 'infinity'))"
        )
    };
    (listed) => {
        examination_columns!("examination", "'[]'::jsonb", "'{}'", "'[]'::jsonb")
    };
    ($examination:literal, $rooms:literal, $context_values:literal, $outages:literal) => {
        concat!(
            "examination_id, state, delivery_id, end_changes, rescorings_ended,
             scored_test_version, suspended_at, safe_exam_browser_config_key,
             downloaded_config_key, keys_config_key, created_at, closed_at, last_released_at,
             (SELECT provatia_time()) AS read_at, ",
            held_back!($examination),
            " AS held_back, ",
            bounded_setting_columns!(),
            ", ",
            $rooms,
            " AS rooms, ",
            $context_values,
            " AS context_values, ",
            $outages,
            " AS outages"
        )
    };
}

/// The columns of an [`ExaminationSettings`].
macro_rules! setting_columns {
    () => {
        concat!(bounded_setting_columns!(), ", rooms, context_values")
    };
}

/// The columns of an [`ExaminationSettings`] whose values are short enough for
/// a list of examinations to read.
macro_rules! bounded_setting_columns {
    () => {
        "title, test_id, test_version, opens_at, closes_at, ends_at, attempt_limit, markers,
         tolerance, resolution, candidates_read, admission, device_check, end_waits_for_answers,
         break_minutes, start_code_minutes, part_schedule,
         time_warning_minutes, offered_supports, results_released, solutions_shown,
         candidates_may_cancel, cohort_scores, rank, score_board, score_reports,
         marker_comments_shown, safe_exam_browser, browser_exam_keys"
    };
}

/// The examinations a list asks for.
#[derive(Debug, Default)]
pub(crate) struct ExaminationQuery<'a> {
    /// Only these examinations, if given.
    pub(crate) examinations: Option<&'a [ExaminationId]>,
    /// Only the examinations in this state, if given.
    pub(crate) state: Option<ExaminationState>,
    /// Only the examinations that offer this test, in any version, if given.
    pub(crate) test: Option<TestId>,
    /// Only those that await something, or nothing, if given.
    pub(crate) awaiting: Option<Awaiting>,
    /// The page, or every examination when `None`.
    pub(crate) page: Option<PageRequest>,
    pub(crate) order: ExaminationOrder,
}

provatia_api::named_values! {
    /// The order of a list of examinations.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum ExaminationOrder("an order of examinations", "The order of a list of examinations.") {
        /// The one created first is first.
        #[default]
        Oldest = "oldest",
        /// The one created last is first.
        Newest = "newest",
    }
}

/// Creates a draft examination with `settings` in the organisation
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    settings: &ExaminationSettings,
) -> Result<Examination, sqlx::Error> {
    sqlx::query_as(concat!(
        "INSERT INTO examinations (organization_id, examination_id, ",
        setting_columns!(),
        ") SELECT $1, $2, ",
        setting_columns!(),
        " FROM jsonb_populate_record(NULL::examinations, $3) RETURNING ",
        examination_columns!()
    ))
    .bind(organization)
    .bind(ExaminationId::generate())
    .bind(Json(settings))
    .fetch_one(transaction)
    .await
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
    sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE examination_id = $1"
    ))
    .bind(examination)
    .fetch_optional(transaction)
    .await
}

/// Each of `examinations`, as [`load`] reads it.
pub(crate) async fn load_each(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<Vec<Examination>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE examination_id = ANY($1)"
    ))
    .bind(examinations)
    .fetch_all(transaction)
    .await
}

/// The examination `examination`, as [`load`] reads it, locked until
/// `transaction` ends, so that two requests change it one after the other; a
/// row that refers to it, such as a response to mark, is written meanwhile. It
/// is read by a statement of its own once it is locked: one that waits for its
/// deletion finds it still, since it reads `examination_deletions` as that was
/// before the wait ([`entries::lock`](super::entries::lock)).
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    sqlx::query("SELECT FROM examinations WHERE examination_id = $1 FOR NO KEY UPDATE")
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
    load(transaction, examination).await
}

/// The examination `examination`, read as [`lock`] reads it, locked until
/// `transaction` ends against a change of it, and not against another
/// transaction that locks it so.
pub(crate) async fn lock_shared(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    sqlx::query("SELECT FROM examinations WHERE examination_id = $1 FOR SHARE")
        .bind(examination)
        .execute(&mut *transaction)
        .await?;
    load(transaction, examination).await
}

/// An examination as its delivery names it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Delivered {
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    /// The test it delivers, as the kernel names it.
    #[sqlx(rename = "test_id", try_from = "String")]
    pub(crate) test: provatia_kernel_client::TestId,
    /// The number of the test's version.
    #[sqlx(try_from = "i32")]
    pub(crate) test_version: u32,
    /// The number of the version whose scoring gives its results.
    #[sqlx(try_from = "i32")]
    pub(crate) scored_test_version: u32,
    /// What its candidates read once their result is released.
    pub(crate) candidates_read: CandidatesRead,
    pub(crate) results_released: ResultsReleased,
    /// When its candidates read the solutions, where they read them.
    pub(crate) solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel a result.
    pub(crate) candidates_may_cancel: bool,
    /// Whether an entry of it is released.
    pub(crate) released: bool,
    #[sqlx(json)]
    pub(crate) cohort_scores: Vec<CohortScore>,
}

/// The examination whose delivery is each of `deliveries`, and each of
/// `examinations` that has a delivery, of the organisation `transaction`
/// acts for, by delivery; a delivery of none is left out.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_by_delivery(
    transaction: &mut PgConnection,
    deliveries: &[DeliveryId],
    examinations: &[ExaminationId],
) -> Result<BTreeMap<DeliveryId, Delivered>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(rename = "delivery_id", try_from = "String")]
        delivery: DeliveryId,
        #[sqlx(flatten)]
        delivered: Delivered,
    }
    let deliveries: Vec<&str> = deliveries.iter().map(DeliveryId::as_str).collect();
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT delivery_id, examination_id, test_id, test_version,
                coalesce(scored_test_version, test_version) AS scored_test_version, candidates_read,
                results_released, solutions_shown, candidates_may_cancel,
                EXISTS (SELECT FROM entries
                        WHERE entries.examination_id = examinations.examination_id
                          AND released_at IS NOT NULL) AS released,
                cohort_scores
         FROM examinations
         WHERE delivery_id = ANY($1) OR (examination_id = ANY($2) AND delivery_id IS NOT NULL)",
    )
    .bind(&deliveries)
    .bind(examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.delivery, row.delivered))
        .collect())
}

/// The examination whose delivery is `delivery`, of the organisation
/// `transaction` acts for, if it has one, locked until the transaction
/// ends.
pub(crate) async fn lock_by_delivery(
    transaction: &mut PgConnection,
    delivery: &DeliveryId,
) -> Result<Option<Examination>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations WHERE delivery_id = $1 FOR NO KEY UPDATE"
    ))
    .bind(delivery.as_str())
    .fetch_optional(transaction)
    .await
}

/// What the candidates read of each of `examinations`, and of each whose
/// delivery is one of `deliveries`, of the organisation `transaction` acts
/// for, each locked and read as [`lock`] does, in order of identifier.
pub(crate) async fn lock_each(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
    deliveries: &[&DeliveryId],
) -> Result<BTreeMap<ExaminationId, CandidatesRead>, sqlx::Error> {
    let deliveries: Vec<&str> = deliveries.iter().map(|named| named.as_str()).collect();
    let locked: Vec<ExaminationId> = sqlx::query_scalar(
        "SELECT examination_id FROM examinations
         WHERE examination_id = ANY($1) OR delivery_id = ANY($2)
         ORDER BY examination_id FOR NO KEY UPDATE",
    )
    .bind(examinations)
    .bind(&deliveries)
    .fetch_all(&mut *transaction)
    .await?;
    let rows: Vec<(ExaminationId, CandidatesRead)> = sqlx::query_as(
        "SELECT examination_id, candidates_read FROM examinations WHERE examination_id = ANY($1)",
    )
    .bind(&locked)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The first end of the admission of the published examinations of the
/// organisation `transaction` acts for, and of their rooms, that is after
/// `time`, or that of a room whose admission has still to end for an entry,
/// given the room since: it waits or is admitted, with no open attempt. `None`
/// when there is none.
pub(super) async fn load_closes_after(
    transaction: &mut PgConnection,
    time: OffsetDateTime,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT min(ended_at)
         FROM (SELECT ended_at
               FROM examinations,
                    provatia_admission_end(closes_at, ends_at, suspended_at) AS ended_at
               WHERE state = 'published' AND ended_at > $1
               UNION ALL
               SELECT ended_at
               FROM examinations AS examination, jsonb_array_elements(rooms) AS named,
                    provatia_admission_end((named->>'closes_at')::timestamptz, ends_at,
                                           suspended_at) AS ended_at
               WHERE examination.state = 'published' AND named ? 'closes_at'
                 AND (ended_at > $1
                      OR EXISTS (
                          SELECT FROM entries AS entry
                          WHERE entry.examination_id = examination.examination_id
                            AND entry.room = named->>'name'
                            AND entry.state IN ('waiting', 'admitted')
                            AND (SELECT count(*) = 0 FROM entry_attempts AS attempt
                                 WHERE attempt.entry_id = entry.entry_id
                                   AND attempt.completed_at IS NULL)))) AS admission",
    )
    .bind(time)
    .fetch_one(transaction)
    .await
}

/// The published examinations of the organisation `transaction` acts for
/// whose admission ended at or before `time`.
pub(crate) async fn list_closing_by(
    transaction: &mut PgConnection,
    time: OffsetDateTime,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT examination_id FROM examinations
         WHERE state = 'published'
           AND provatia_admission_end(closes_at, ends_at, suspended_at) <= $1",
    )
    .bind(time)
    .fetch_all(transaction)
    .await
}

/// The published examinations of the organisation `transaction` acts for
/// whose admission, or that of one of whose rooms, ended at or before `time`.
pub(super) async fn list_ending_by(
    transaction: &mut PgConnection,
    time: OffsetDateTime,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT examination_id FROM examinations
         WHERE state = 'published'
           AND (provatia_admission_end(closes_at, ends_at, suspended_at) <= $1
                OR EXISTS (SELECT FROM jsonb_array_elements(rooms) AS named
                           WHERE provatia_admission_end((named->>'closes_at')::timestamptz,
                                                        ends_at, suspended_at) <= $1))",
    )
    .bind(time)
    .fetch_all(transaction)
    .await
}

/// Locks the published examinations of the organisation `transaction` acts for
/// that had opened by the end of `outage` and close or end after it began, and
/// returns them.
pub(super) async fn lock_met_by(
    transaction: &mut PgConnection,
    outage: Outage,
) -> Result<Vec<Examination>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        examination_columns!(),
        " FROM examinations
         WHERE state = 'published' AND opens_at < $2 AND greatest(closes_at, ends_at) >= $1
         ORDER BY examination_id FOR NO KEY UPDATE"
    ))
    .bind(outage.began_at)
    .bind(outage.ended_at)
    .fetch_all(transaction)
    .await
}

/// Whether one of `examinations`, of the organisation `transaction` acts
/// for, is published and its `closes_at` past.
pub(crate) async fn load_any_past_admission(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM examinations
                        WHERE examination_id = ANY($1) AND state = 'published'
                          AND closes_at <= now())",
    )
    .bind(examinations)
    .fetch_one(transaction)
    .await
}

/// Locks every examination of the organisation `transaction` acts for, so
/// that none is published or changed until the transaction ends, and
/// returns those that are published.
pub(crate) async fn list_published(
    transaction: &mut PgConnection,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let locked: Vec<(ExaminationId, ExaminationState)> = sqlx::query_as(
        "SELECT examination_id, state FROM examinations ORDER BY examination_id FOR UPDATE",
    )
    .fetch_all(transaction)
    .await?;
    Ok(locked
        .into_iter()
        .filter(|(_, state)| *state == ExaminationState::Published)
        .map(|(examination, _)| examination)
        .collect())
}

/// The delivery of each published examination of the organisation
/// `transaction` acts for.
pub(crate) async fn list_published_deliveries(
    transaction: &mut PgConnection,
) -> Result<Vec<DeliveryId>, sqlx::Error> {
    let deliveries: Vec<String> = sqlx::query_scalar(
        "SELECT delivery_id FROM examinations WHERE state = 'published' ORDER BY examination_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(deliveries.into_iter().map(DeliveryId::from).collect())
}

/// The delivery of each examination of the organisation `transaction` acts for
/// that a request asked the kernel to rescore, with how many of its rescorings
/// had ended when what they changed was last taken in.
pub(crate) async fn list_rescored_deliveries(
    transaction: &mut PgConnection,
) -> Result<Vec<(DeliveryId, i32)>, sqlx::Error> {
    let deliveries: Vec<(String, i32)> = sqlx::query_as(
        "SELECT delivery_id, coalesce(rescorings_ended, 0) FROM examinations
         WHERE delivery_id IS NOT NULL
           AND EXISTS (SELECT FROM rescorings
                       WHERE rescorings.examination_id = examinations.examination_id)
         ORDER BY examination_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(deliveries
        .into_iter()
        .map(|(delivery, ended)| (DeliveryId::from(delivery), ended))
        .collect())
}

/// The examinations of the organisation `transaction` acts for that
/// `query` asks for, in the order it names, that of their identifiers or the
/// reverse, each without its rooms, its context values, and its outages; with a
/// page, one more than the page holds when another follows. The statement holds
/// the conditions given alone, so that its plan is one for them.
pub(crate) async fn list(
    transaction: &mut PgConnection,
    query: &ExaminationQuery<'_>,
) -> Result<Vec<Examination>, sqlx::Error> {
    let mut statement = QueryBuilder::new(concat!(
        "SELECT ",
        examination_columns!(listed),
        " FROM examinations AS examination WHERE true"
    ));
    if let Some(examinations) = query.examinations {
        statement
            .push(" AND examination_id = ANY(")
            .push_bind(examinations)
            .push(")");
    }
    if let Some(state) = query.state {
        statement.push(" AND state = ").push_bind(state);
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
            query.state,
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
    statement.build_query_as().fetch_all(transaction).await
}

/// The condition on an examination, named `examination`, that an entry of it
/// awaits its release by the assessment platform: its results are released as
/// each attempt is completed, or, where its candidates may cancel them, those
/// not chosen by its close.
macro_rules! awaits_release_at_completion {
    () => {
        concat!(
            "examination.results_released = 'at_completion'
             AND (examination.state = 'closed' OR NOT examination.candidates_may_cancel)
             AND EXISTS (SELECT FROM entries
                         WHERE entries.examination_id = examination.examination_id AND ",
            to_release!(),
            ")"
        )
    };
}

/// The examinations of the organisation `transaction` acts for with an entry
/// that awaits its release by the assessment platform.
pub(crate) async fn list_awaiting_release(
    transaction: &mut PgConnection,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT examination_id FROM examinations AS examination WHERE ",
        awaits_release_at_completion!()
    ))
    .fetch_all(transaction)
    .await
}

/// Whether an entry of the organisation `transaction` acts for awaits its
/// release by the assessment platform.
pub(crate) async fn load_any_awaiting_release(
    transaction: &mut PgConnection,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT EXISTS (SELECT FROM examinations AS examination WHERE ",
        awaits_release_at_completion!(),
        ")"
    ))
    .fetch_one(transaction)
    .await
}

/// Whether one of `examinations`, of the organisation `transaction` acts
/// for, is closed and has kept the results which its candidates could cancel
/// until then, to release them.
pub(crate) async fn load_any_keeping_results(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM examinations
                        WHERE examination_id = ANY($1) AND state = 'closed'
                          AND results_released = 'at_completion' AND candidates_may_cancel)",
    )
    .bind(examinations)
    .fetch_one(transaction)
    .await
}

/// Gives the examination `examination` the settings `given`, and returns it;
/// `None` when it holds them already. Other Browser Exam Keys than it lists
/// are those of the configuration downloaded last.
pub(crate) async fn update(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    given: &ExaminationSettings,
) -> Result<Option<Examination>, sqlx::Error> {
    // The examination with the settings given in the place of its own is
    // the examination itself when they change nothing.
    let changed: Option<Examination> = sqlx::query_as(concat!(
        "UPDATE examinations SET (",
        setting_columns!(),
        ", keys_config_key) = (SELECT ",
        setting_columns!(),
        ", CASE WHEN browser_exam_keys = examinations.browser_exam_keys
                THEN examinations.keys_config_key
                ELSE examinations.downloaded_config_key END
         FROM jsonb_populate_record(NULL::examinations, $2))
         WHERE examination_id = $1
           AND examinations IS DISTINCT FROM jsonb_populate_record(examinations, $2)
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination)
    .bind(Json(given))
    .fetch_optional(&mut *transaction)
    .await?;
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
/// `examination`, and, once what a rescoring changed is taken in, how many
/// have `ended`, where that is known, and the version `scored_by` of its test
/// whose scoring gives its results now, if a rescoring put one in place.
pub(crate) async fn update_rescored(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    ended: Option<i32>,
    scored_by: Option<i32>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE examinations
         SET rescorings_ended = coalesce($2, rescorings_ended, 0),
             scored_test_version = coalesce($3, scored_test_version)
         WHERE examination_id = $1",
    )
    .bind(examination)
    .bind(ended)
    .bind(scored_by)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Records since when every attempt of the examination `examination` is
/// suspended, `None` once they are resumed.
pub(super) async fn update_suspended(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    suspended_at: Option<OffsetDateTime>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE examinations SET suspended_at = $2 WHERE examination_id = $1")
        .bind(examination)
        .bind(suspended_at)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Records that a request begins that does each of `kinds` to every attempt of
/// `examination`, which is locked, or to those of `rooms`, and returns when.
pub(crate) async fn update_intervened(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    kinds: &[&str],
    rooms: Option<&[String]>,
) -> Result<OffsetDateTime, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE examinations SET intervened_at = intervened_at ||
             (SELECT coalesce(jsonb_object_agg(concat_ws(':', kind, room), began_at), '{}')
              FROM unnest($2::text[]) AS kind, unnest(coalesce($3, ARRAY[NULL])) AS room)
         FROM (SELECT clock_timestamp() AS began_at) AS request
         WHERE examination_id = $1 RETURNING began_at",
    )
    .bind(examination)
    .bind(kinds)
    .bind(rooms)
    .fetch_one(transaction)
    .await
}

/// Whether a request over many that `entry` is one of began after `began_at`:
/// one of `of_every` attempt of its examination, or one of the kind `of_room`
/// over the room it is in, or over `listed`, in which it was before.
pub(crate) async fn is_intervened_since(
    transaction: &mut PgConnection,
    (entry, listed): (EntryId, Option<&str>),
    (of_every, of_room): (&str, &str),
    began_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT coalesce(bool_or((intervened_at ->> key)::timestamptz > $5), false)
         FROM entries JOIN examinations USING (organization_id, examination_id),
              unnest(ARRAY[$3, $4 || ':' || $2, $4 || ':' || room]) AS key
         WHERE entry_id = $1",
    )
    .bind(entry)
    .bind(listed)
    .bind(of_every)
    .bind(of_room)
    .bind(began_at)
    .fetch_one(transaction)
    .await
}

/// Counts a change of the end, the schedule, or the Browser Exam Keys of the
/// delivery of the examination `examination` as recorded.
pub(crate) async fn update_end_changes(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE examinations SET end_changes = end_changes + 1 WHERE examination_id = $1")
        .bind(examination)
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
    let published: Examination = sqlx::query_as(concat!(
        "UPDATE examinations
         SET state = 'published', delivery_id = $2, safe_exam_browser_configuration = $3,
             safe_exam_browser_config_key = $4
         WHERE examination_id = $1 AND state = 'draft'
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination)
    .bind(delivery.as_str())
    .bind(configuration.map(Configuration::file))
    .bind(configuration.map(Configuration::config_key))
    .fetch_one(&mut *transaction)
    .await?;
    queue_end_of_admission(transaction, &published).await?;
    Ok(published)
}

/// Records that staff downloaded the configuration of Safe Exam Browser of
/// the draft `examination` whose Config Key is `config_key`.
pub(crate) async fn update_downloaded_config_key(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    config_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE examinations SET downloaded_config_key = $2
         WHERE examination_id = $1 AND state = 'draft'
           AND downloaded_config_key IS DISTINCT FROM $2",
    )
    .bind(examination)
    .bind(config_key)
    .execute(transaction)
    .await?;
    Ok(())
}

/// The configuration file of Safe Exam Browser of the published examination
/// `examination`, of the organisation `transaction` acts for, if it has
/// one.
pub(crate) async fn load_safe_exam_browser_configuration(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Vec<u8>>, sqlx::Error> {
    let file: Option<Option<Vec<u8>>> = sqlx::query_scalar(
        "SELECT safe_exam_browser_configuration FROM examinations WHERE examination_id = $1",
    )
    .bind(examination)
    .fetch_optional(transaction)
    .await?;
    Ok(file.flatten())
}

/// Closes the published examination `examination`, from when on its
/// retention and that of its candidates' photos count, and returns it;
/// `None` when it is not published.
pub(super) async fn update_closed(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    sqlx::query_as(concat!(
        "UPDATE examinations SET state = 'closed', closed_at = now()
         WHERE examination_id = $1 AND state = 'published'
         RETURNING ",
        examination_columns!()
    ))
    .bind(examination)
    .fetch_optional(transaction)
    .await
}

/// Deletes the examination `examination` with every row that refers to it.
pub(super) async fn delete(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM examinations WHERE examination_id = $1")
        .bind(examination)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Queues the first end of the admission of `published`, an examination of the
/// organisation `transaction` acts for: that of a room, or its `closes_at`.
async fn queue_end_of_admission(
    transaction: &mut PgConnection,
    published: &Examination,
) -> Result<(), sqlx::Error> {
    let settings = &published.settings;
    let ends_at = (settings.rooms.iter())
        .filter_map(|room| room.closes_at)
        .fold(settings.window.closes_at(), OffsetDateTime::min);
    queue::insert(transaction, Kind::Closes, ends_at + ADMISSION_AT_WORK).await
}
