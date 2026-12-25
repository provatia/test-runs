//! The rows an attempt's session is restored from: its record, and the plan
//! rows and item sessions of the items a change needs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_qti_runtime::{
    HeldKeys, ItemKey, ItemsNeeded, Move, Plan, RestoreError, Restored, SavedItem,
    SavedTestSession, TestContent, TestSession, WholePlan,
};
use provatia_service::log;
use serde_json::Value;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::super::breaks::Breaks;
use super::super::following::{NamedTestPart, PositionChange};
use super::super::interaction_states::InteractionStates;
use super::super::plan::{self, DeliveredItem, Rows};
use super::super::rescoring::{LeftOut, Refused};
use super::super::responded::{ChosenLabels, ItemSet, QuestionsAnswered};
use super::super::{AttemptState, not_found, rescoring};
use super::{AttemptSession, ItemRow, stored_index};
use crate::api::problem::ApiError;
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::test_content::{self, Replacements};
use crate::database::{Opening, Transaction, tenant_snapshot, tenant_transaction};
use crate::deliveries::ReviewPolicy;
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId, TestId};
use crate::timestamps::timestamp;

/// Which items a change restores with the attempt, their plan rows and
/// item sessions: those it reads or changes, so that its cost does not
/// grow with the length of the test.
#[derive(Debug, Clone, Copy)]
pub(in crate::attempts) enum Restore<'a> {
    /// The item the candidate is at.
    Current,
    /// The item the candidate is at and the one a move from it reaches,
    /// and every item the runtime finds the move needs.
    Moved(&'a Move),
    /// The item the candidate is at and the one submitted, of this key, and
    /// every item where the runtime finds the submission needs them.
    Submitted(&'a ItemKey),
    /// The item the candidate is at and those of the item reference granted
    /// time, where the timed unit of this identifier is one.
    Granted(&'a Identifier),
    /// The item the candidate is at, and every item when resuming moves
    /// past an adaptive section that ended while the attempt was suspended.
    Resumed,
    /// Every item, for a change that reads them all.
    All,
}

impl Restore<'_> {
    /// The plan indexes of the items to restore, in the plan of `keys` when
    /// the candidate is at the plan index `current`, or `None` for every
    /// item.
    fn indexes(self, keys: &[ItemKey], current: Option<usize>) -> Option<Vec<usize>> {
        let of = |key: &ItemKey| keys.iter().position(|planned| planned == key);
        let indexes = match self {
            Restore::All => return None,
            Restore::Current | Restore::Resumed => vec![current],
            Restore::Moved(Move::To(key)) | Restore::Submitted(key) => vec![current, of(key)],
            Restore::Moved(Move::Next) => {
                vec![current, current.and_then(|index| index.checked_add(1))]
            }
            Restore::Moved(Move::Previous) => {
                vec![current, current.and_then(|index| index.checked_sub(1))]
            }
            Restore::Granted(unit) => keys
                .iter()
                .enumerate()
                .filter_map(|(index, key)| (key.reference == *unit).then_some(index))
                .map(Some)
                .chain([current])
                .collect(),
        };
        let indexes: BTreeSet<usize> = indexes.into_iter().flatten().collect();
        Some(indexes.into_iter().collect())
    }
}

/// The query reading an attempt's record, as a [`StoredRecord`]: the row of
/// the attempt, what its delivery fixes and states, its next deadline, and
/// the time. PostgreSQL reads the row, and with it the time, again where a
/// transaction it waited for changed the attempt, so the time of a change is
/// never before that of the one it follows.
macro_rules! select_record {
    () => {
        "SELECT attempt.delivery_id, delivery.test_id, delivery.test_version, delivery.ends_at,
                delivery.end_waits_for_answers, delivery.answers_final_when_chosen,
                delivery.time_warning_minutes, delivery.break_seconds,
                coalesce(attempt.review_policy, delivery.review_policy) AS review_policy,
                attempt.candidate, attempt.preview, attempt.pnp_document, attempt.state,
                attempt.version, attempt.position, attempt.position_change, attempt.test_session,
                deadline.due_at, attempt.items_presented, attempt.responded,
                attempt.closed_unanswered, attempt.response_bytes, attempt.pinned_rescoring,
                attempt.scored_rescoring,
                coalesce(attempt.chosen_labels, '{}') AS chosen_labels,
                coalesce(attempt.questions_answered, '{}') AS questions_answered,
                coalesce(attempt.refused_rescorings, '{}') AS refused_rescorings,
                coalesce(attempt.sections_cut_short, '{}') AS sections_cut_short,
                attempt.test_parts_closed_before_start,
                attempt.breaks_granted, attempt.break_milliseconds, attempt.break_save,
                attempt.break_started_at, clock_timestamp() AS now
         FROM retrievable_attempts attempt
             JOIN deliveries delivery USING (tenant_id, delivery_id)
             LEFT JOIN attempt_deadlines deadline USING (tenant_id, attempt_id)
         WHERE attempt.attempt_id = $1"
    };
}

/// How an attempt's record is read: locked until the transaction ends, for
/// a change, or without a lock, for a reading.
#[derive(Clone, Copy)]
pub(super) enum RecordLock {
    Exclusive,
    None,
}

/// An attempt's record, with the content the attempt is restored with.
pub(super) struct StoredAttempt {
    /// The kernel's time when the record was read.
    pub(super) now: OffsetDateTime,
    pub(super) tenant: TenantId,
    pub(super) id: AttemptId,
    pub(super) delivery: DeliveryId,
    /// The test version the delivery delivers.
    pub(super) test: (TestId, i32),
    pub(super) candidate: String,
    pub(super) preview: bool,
    pub(super) pnp_document: Option<String>,
    pub(super) state: AttemptState,
    pub(super) version: i32,
    /// The plan index of the candidate's position.
    pub(super) position: Option<usize>,
    pub(super) position_change: PositionChange,
    /// The test-level part of the session.
    pub(super) test_session: Value,
    pub(super) deadline: Option<OffsetDateTime>,
    pub(super) items_presented: i32,
    pub(super) responded: ItemSet,
    pub(super) closed_unanswered: ItemSet,
    pub(super) chosen_labels: ChosenLabels,
    pub(super) questions_answered: QuestionsAnswered,
    pub(super) response_bytes: i64,
    pub(super) pinned_rescoring: i32,
    pub(super) scored_rescoring: i32,
    pub(super) refused_rescorings: Refused,
    pub(super) sections_cut_short: Vec<String>,
    /// The scheduled test parts that closed before the attempt started.
    pub(super) test_parts_closed_before_start: Vec<NamedTestPart>,
    pub(super) replacements: Replacements,
    pub(super) left_out: Vec<(ItemId, LeftOut)>,
    /// The end of the attempt's delivery, if it has one.
    pub(super) ends_at: Option<OffsetDateTime>,
    /// Whether a candidate's end waits for every answer.
    pub(super) end_waits_for_answers: bool,
    /// Whether the first option chosen in a question of one choice is the
    /// final answer.
    pub(super) answers_final_when_chosen: bool,
    /// The minutes before the end of a time limit at which its candidate is
    /// warned.
    pub(super) time_warning_minutes: i32,
    /// The breaks of its candidate.
    pub(super) breaks: Breaks,
    /// The attempt's own review policy, or its delivery's where it has none.
    pub(super) review_policy: ReviewPolicy,
    /// The content the delivery's test version pins, with the replacements.
    pub(super) content: Arc<CachedTest>,
    pub(super) cache: Arc<ContentCache>,
}

impl StoredAttempt {
    /// Opens a transaction of `tenant` for a request to the attempt `id`,
    /// and reads the attempt's record in it, locked as `lock` says, once the
    /// time limits that have elapsed, the limit of a break it has reached,
    /// and its delivery's end, if it has passed, are applied. What they
    /// change commits in a transaction of its own: a request that the
    /// attempt's new state refuses rolls back only what it did, and the
    /// attempt stays as the kernel left it. With nothing due, the
    /// transaction that found so is the request's.
    pub(super) async fn begin(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        (tenant, id): (TenantId, AttemptId),
        lock: RecordLock,
    ) -> Result<(Transaction, Self), ApiError> {
        let (mut transaction, database) = opening.into().begin(tenant).await?;
        let stored = Self::read(&mut transaction, cache, (tenant, id), lock).await?;
        if !stored.is_due() {
            return Ok((transaction, stored));
        }
        AttemptSession::lock(&mut transaction, cache, tenant, id, Restore::All).await?;
        transaction.commit().await?;
        let mut transaction = tenant_transaction(database, tenant).await?;
        let stored = Self::read(&mut transaction, cache, (tenant, id), lock).await?;
        Ok((transaction, stored))
    }

    /// Opens a snapshot of `tenant` ([`Opening::begin_snapshot`]) for a
    /// reading of the completed attempt `id`, once what is due is applied,
    /// which may complete it, and reads its record in it, not locked; `None`
    /// unless it is completed. The item sessions read in it later are those
    /// of the record, also where a rescoring or an external score commits in
    /// between.
    pub(super) async fn begin_completed(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        (tenant, id): (TenantId, AttemptId),
    ) -> Result<Option<(Transaction, Self)>, ApiError> {
        let attempt = (tenant, id);
        let (mut transaction, database) = opening.into().begin_snapshot(tenant).await?;
        let mut stored = Self::read(&mut transaction, cache, attempt, RecordLock::None).await?;
        if stored.is_due() {
            // The connection returns to the pool before another is taken.
            drop(transaction);
            drop(Self::begin(database, cache, attempt, RecordLock::None).await?);
            transaction = tenant_snapshot(database, tenant).await?;
            stored = Self::read(&mut transaction, cache, attempt, RecordLock::None).await?;
        }
        Ok((stored.state == AttemptState::Completed).then_some((transaction, stored)))
    }

    /// Reads the record of the attempt `id` of `tenant`, locked as `lock`
    /// says, with its content from `cache`.
    pub(super) async fn read(
        transaction: &mut Transaction,
        cache: &Arc<ContentCache>,
        (tenant, id): (TenantId, AttemptId),
        lock: RecordLock,
    ) -> Result<Self, ApiError> {
        let query = match lock {
            RecordLock::Exclusive => concat!(select_record!(), " FOR UPDATE OF attempt"),
            RecordLock::None => select_record!(),
        };
        let record: StoredRecord = sqlx::query_as(query)
            .bind(id.uuid())
            .fetch_optional(&mut **transaction)
            .await?
            .ok_or_else(|| not_found(id))?;
        let test = (record.test_id, record.test_version);
        let (replacements, left_out) = rescoring::replacements(
            transaction,
            record.delivery_id,
            (record.pinned_rescoring, record.scored_rescoring),
            &record.refused_rescorings,
        )
        .await?;
        let content =
            test_content::replaced(transaction, cache, tenant, test, &replacements).await?;
        Ok(Self {
            now: record.now,
            tenant,
            id,
            delivery: record.delivery_id,
            test,
            candidate: record.candidate,
            preview: record.preview,
            pnp_document: record.pnp_document,
            state: record.state,
            version: record.version,
            position: stored_position(record.position)?,
            position_change: record.position_change,
            test_session: record.test_session,
            deadline: record.due_at,
            items_presented: record.items_presented,
            responded: record.responded,
            closed_unanswered: record.closed_unanswered,
            chosen_labels: record.chosen_labels,
            questions_answered: record.questions_answered,
            response_bytes: record.response_bytes,
            pinned_rescoring: record.pinned_rescoring,
            scored_rescoring: record.scored_rescoring,
            refused_rescorings: record.refused_rescorings,
            sections_cut_short: record.sections_cut_short,
            test_parts_closed_before_start: record.test_parts_closed_before_start.0,
            replacements,
            left_out,
            ends_at: record.ends_at,
            end_waits_for_answers: record.end_waits_for_answers,
            answers_final_when_chosen: record.answers_final_when_chosen,
            time_warning_minutes: record.time_warning_minutes,
            breaks: record.breaks,
            review_policy: record.review_policy,
            content,
            cache: Arc::clone(cache),
        })
    }

    /// Whether a time limit of the open attempt has elapsed, a break has
    /// reached its limit, or its delivery has ended.
    fn is_due(&self) -> bool {
        self.state != AttemptState::Completed
            && self
                .deadline
                .into_iter()
                .chain(self.ends_at)
                .any(|due| due <= self.now)
    }
}

/// Opens a transaction of `tenant` for a request that reads the attempt
/// `id` as it stands, once what is due is applied, as
/// [`StoredAttempt::begin`] does, and tells how long until something is next
/// due where nothing was. Finding that out takes one statement, and neither
/// the attempt's record nor its content.
pub(in crate::attempts) async fn begin_reading(
    opening: impl Into<Opening<'_>>,
    cache: &Arc<ContentCache>,
    (tenant, id): (TenantId, AttemptId),
) -> Result<(Transaction, Option<Duration>), ApiError> {
    let (mut transaction, database) = opening.into().begin(tenant).await?;
    let read: Option<(Option<OffsetDateTime>, OffsetDateTime)> = sqlx::query_as(
        "SELECT least(deadline.due_at, delivery.ends_at), clock_timestamp()
         FROM retrievable_attempts attempt
         JOIN deliveries delivery USING (tenant_id, delivery_id)
         LEFT JOIN attempt_deadlines deadline USING (tenant_id, attempt_id)
         WHERE attempt.attempt_id = $1 AND attempt.state <> 'completed'",
    )
    .bind(id.uuid())
    .fetch_optional(&mut *transaction)
    .await?;
    let left = read.and_then(|(due, now)| Some(due? - now));
    if left.is_none_or(Duration::is_positive) {
        return Ok((transaction, left));
    }
    // The connection returns to the pool before another is taken.
    drop(transaction);
    let (transaction, _) =
        StoredAttempt::begin(database, cache, (tenant, id), RecordLock::None).await?;
    Ok((transaction, None))
}

/// A session restored from the stored rows of some of its items, or of
/// every item, by plan index.
pub(super) struct RestoredItems<P: Plan> {
    pub(super) session: TestSession<P>,
    /// The item each item restored delivers.
    pub(super) plan: BTreeMap<usize, DeliveredItem>,
    /// What each restored item's session row records beside the session,
    /// for the items that have one.
    pub(super) rows: BTreeMap<usize, ItemRow>,
}

impl RestoredItems<WholePlan> {
    /// The session of `content` whose test-level part is `test`, restored
    /// with the items `restore` names when the candidate is at the plan
    /// index `position`, and with every other, each row read once, where the
    /// runtime finds that the change needs them all or a maximum time has
    /// elapsed by `now`, which the second member says.
    pub(super) async fn for_change(
        transaction: &mut Transaction,
        id: AttemptId,
        (content, test): (&TestContent, &Value),
        (restore, position): (Restore<'_>, Option<usize>),
        now: OffsetDateTime,
    ) -> Result<(Self, bool), ApiError> {
        let elapsed = |session: &TestSession| {
            session
                .next_expiry(content)
                .is_some_and(|moment| moment <= timestamp(now))
        };
        let mut items = StoredItems::of(test);
        let keys = match restore {
            Restore::All => Vec::new(),
            _ => plan::keys(transaction, id).await?,
        };
        let Some(indexes) = restore.indexes(&keys, position) else {
            items.read(transaction, id, content, Rows::Every).await?;
            let session =
                items.session(|saved| TestSession::restore(content, saved, Restored::All))?;
            let elapsed = elapsed(&session);
            return Ok((items.with(session), elapsed));
        };
        let held =
            |saved: &SavedTestSession| TestSession::restore(content, saved, Restored::Held(&keys));
        let indexes = stored_indexes(indexes)?;
        items
            .read(transaction, id, content, Rows::At(&indexes))
            .await?;
        let mut session = items.session(held)?;
        let elapsed = elapsed(&session);
        let every = elapsed
            || match restore {
                Restore::Moved(to) => session.items_needed(content, to),
                Restore::Submitted(key) => session.items_needed_to_submit(content, key),
                Restore::Resumed => session.items_needed_to_resume(),
                Restore::Current | Restore::Granted(_) | Restore::All => {
                    ItemsNeeded::Positions(Vec::new())
                }
            } == ItemsNeeded::Every;
        if every && items.plan.len() < keys.len() {
            let read = stored_indexes(items.plan.keys().copied())?;
            items
                .read(transaction, id, content, Rows::Except(&read))
                .await?;
            session = items.session(held)?;
        }
        Ok((items.with(session), elapsed))
    }
}

impl RestoredItems<HeldKeys> {
    /// The session of `content` whose test-level part is `test`, restored
    /// without its plan with the item of `key` and, when the candidate is at
    /// the plan index `position`, the item there: their plan rows, read by
    /// index and by key, and item sessions.
    pub(super) async fn of_item(
        transaction: &mut Transaction,
        id: AttemptId,
        (content, test): (&TestContent, &Value),
        (key, position): (&ItemKey, Option<usize>),
    ) -> Result<Self, ApiError> {
        let indexes: Vec<i32> = position
            .map(stored_index)
            .transpose()?
            .into_iter()
            .collect();
        let mut items = StoredItems::of(test);
        items
            .read(transaction, id, content, Rows::AtAndKey(&indexes, key))
            .await?;
        let session = items.session(|saved| TestSession::restore_items(content, saved))?;
        Ok(items.with(session))
    }
}

/// The stored parts of the items a request restores, as the runtime
/// restores them, with what their rows hold beside them.
struct StoredItems {
    saved: SavedTestSession,
    plan: BTreeMap<usize, DeliveredItem>,
    rows: BTreeMap<usize, ItemRow>,
}

impl StoredItems {
    /// No item of the session whose test-level part is `test`.
    fn of(test: &Value) -> Self {
        Self {
            saved: SavedTestSession {
                test: test.clone(),
                items: BTreeMap::new(),
            },
            plan: BTreeMap::new(),
            rows: BTreeMap::new(),
        }
    }

    /// Adds the plan rows `rows` names of the attempt `id`, a session of
    /// `content`, and the item sessions at their indexes.
    pub(super) async fn read(
        &mut self,
        transaction: &mut Transaction,
        id: AttemptId,
        content: &TestContent,
        rows: Rows<'_>,
    ) -> Result<(), ApiError> {
        let planned = plan::list(transaction, id, rows).await?;
        // A statement for each kind of read, as for the plan's rows.
        let sessions: Vec<StoredSession> = match rows {
            Rows::Every => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states
                     FROM item_sessions WHERE attempt_id = $1",
                )
                .bind(id.uuid())
                .fetch_all(&mut **transaction)
                .await?
            }
            Rows::Except(indexes) => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states
                     FROM item_sessions WHERE attempt_id = $1 AND plan_index <> ALL ($2)",
                )
                .bind(id.uuid())
                .bind(indexes)
                .fetch_all(&mut **transaction)
                .await?
            }
            Rows::At(_) | Rows::AtAndKey(..) => {
                let read: BTreeSet<usize> = planned.iter().map(|planned| planned.index).collect();
                let indexes = stored_indexes(read)?;
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states
                     FROM item_sessions WHERE attempt_id = $1 AND plan_index = ANY ($2)",
                )
                .bind(id.uuid())
                .bind(indexes)
                .fetch_all(&mut **transaction)
                .await?
            }
        };
        for planned in planned {
            let item = SavedItem {
                reference: planned.delivered.key.reference.clone(),
                instance: planned.instance,
                session: None,
            };
            self.saved.items.insert(planned.index, item);
            self.plan.insert(planned.index, planned.delivered);
        }
        for (index, session, revision, interaction_states) in sessions {
            let item = usize::try_from(index)
                .ok()
                .and_then(|index| Some((index, self.saved.items.get_mut(&index)?)));
            let Some((index, item)) = item else {
                return Err(ApiError::unusable_stored(
                    "attempt",
                    "an item session lies outside the plan",
                ));
            };
            let content = content.item(&item.reference).ok_or_else(|| {
                ApiError::unusable_stored("attempt", "a planned item is not in its test")
            })?;
            let interaction_states =
                InteractionStates::from_stored(content.item(), interaction_states)?;
            item.session = Some(session);
            self.rows.insert(
                index,
                ItemRow {
                    revision,
                    interaction_states,
                },
            );
        }
        Ok(())
    }

    /// The session `restore` restores from the parts read.
    fn session<P: Plan>(
        &self,
        restore: impl Fn(&SavedTestSession) -> Result<TestSession<P>, RestoreError>,
    ) -> Result<TestSession<P>, ApiError> {
        restore(&self.saved)
            .map_err(|error| ApiError::unusable_stored("attempt", &log::chain(&error)))
    }

    /// The items read, with `session`, which was restored from them.
    fn with<P: Plan>(self, session: TestSession<P>) -> RestoredItems<P> {
        RestoredItems {
            session,
            plan: self.plan,
            rows: self.rows,
        }
    }
}

/// The position an attempt record holds, as the runtime counts it.
pub(super) fn stored_position(position: Option<i32>) -> Result<Option<usize>, ApiError> {
    position
        .map(usize::try_from)
        .transpose()
        .map_err(|_| ApiError::unusable_stored("attempt", "a position is negative"))
}

/// An attempt's record with the fields of its delivery and its next
/// deadline, as the query `select_record!` reads them.
#[derive(sqlx::FromRow)]
struct StoredRecord {
    now: OffsetDateTime,
    #[sqlx(try_from = "Uuid")]
    delivery_id: DeliveryId,
    #[sqlx(try_from = "Uuid")]
    test_id: TestId,
    test_version: i32,
    ends_at: Option<OffsetDateTime>,
    end_waits_for_answers: bool,
    answers_final_when_chosen: bool,
    time_warning_minutes: i32,
    #[sqlx(flatten)]
    breaks: Breaks,
    review_policy: ReviewPolicy,
    candidate: String,
    preview: bool,
    pnp_document: Option<String>,
    state: AttemptState,
    version: i32,
    position: Option<i32>,
    position_change: PositionChange,
    test_session: Value,
    due_at: Option<OffsetDateTime>,
    items_presented: i32,
    responded: ItemSet,
    closed_unanswered: ItemSet,
    #[sqlx(try_from = "Vec<Option<String>>")]
    chosen_labels: ChosenLabels,
    questions_answered: QuestionsAnswered,
    response_bytes: i64,
    pinned_rescoring: i32,
    scored_rescoring: i32,
    #[sqlx(json)]
    refused_rescorings: Refused,
    sections_cut_short: Vec<String>,
    test_parts_closed_before_start: sqlx::types::Json<Vec<NamedTestPart>>,
}

/// An item session's row: its plan index, its session, its revision, and
/// the states of its portable custom interactions in their stored form.
type StoredSession = (i32, Value, i32, Value);

/// The QTI identifiers of the adaptive sections `stored` names, as an
/// attempt's record stores them.
pub(super) fn stored_sections(stored: &[String]) -> Result<Vec<Identifier>, ApiError> {
    stored
        .iter()
        .map(|section| section.parse())
        .collect::<Result<Vec<Identifier>, _>>()
        .map_err(|_| {
            ApiError::unusable_stored("attempt", "a section cut short is not an identifier")
        })
}

/// The plan indexes `indexes` as the database stores them.
pub(super) fn stored_indexes(
    indexes: impl IntoIterator<Item = usize>,
) -> Result<Vec<i32>, ApiError> {
    indexes.into_iter().map(stored_index).collect()
}
