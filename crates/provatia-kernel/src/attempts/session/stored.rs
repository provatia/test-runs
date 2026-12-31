//! The rows an attempt's session is restored from: its record, its plan, and
//! the item sessions of the items a change needs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use provatia_qti::Identifier;
use provatia_qti_runtime::{
    HeldKeys, ItemKey, ItemsNeeded, Move, Plan, RestoreError, Restored, SavedItem,
    SavedTestSession, TestContent, TestSession, WholePlan,
};
use provatia_service::log;
use serde_json::value::RawValue;
use serde_json::{Value, json};
use sqlx::types::Json;
use time::{Duration, OffsetDateTime};

use super::{AttemptSession, ItemRow};
use crate::api::problem::{ApiError, report_unusable_stored};
use crate::attempts::breaks::Breaks;
use crate::attempts::interaction_states::{InteractionStates, UnusableStates};
use crate::attempts::plan::{self, PlannedItem, stored_index, stored_instance, stored_key};
use crate::attempts::reevaluation::{self, LeftOut, Refused};
use crate::attempts::responded::{ChosenLabels, ItemSet, QuestionsAnswered};
use crate::attempts::status::{NamedTestPart, PositionChange};
use crate::attempts::{AttemptState, not_found};
use crate::content::cache::ContentCache;
use crate::content::cached_test::CachedTest;
use crate::content::test_content::{Replacements, Source};
use crate::content::tests_at_hand::{Halt, TestsAtHand};
use crate::database::{Opening, Transaction};
use crate::deliveries::ReviewPolicy;
use crate::id::{AttemptId, DeliveryId, ItemId, TenantId, TestId};
use crate::timestamps::timestamp;

/// Which items a change restores with the attempt, whose item sessions it
/// reads: those it reads or changes, so that its cost does not grow with the
/// length of the test.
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
    /// Every item, for an end of the attempt that its candidate has no part
    /// in: by staff, or with its delivery. A session the runtime cannot
    /// restore is restored as ended with the parts that can be read
    /// ([`TestSession::restore_ended`]), which such an end takes and every
    /// other change refuses.
    Ending,
}

impl Restore<'_> {
    /// The plan indexes of the items to restore, in the plan of `keys` when
    /// the candidate is at the plan index `current`, or `None` for every
    /// item.
    fn indexes(self, keys: &[ItemKey], current: Option<usize>) -> Option<Vec<usize>> {
        let of = |key: &ItemKey| keys.iter().position(|planned| planned == key);
        let indexes = match self {
            Restore::All | Restore::Ending => return None,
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
/// the kernel's time for it, that of an outage first
/// (`migrations/0016_outages.sql`). PostgreSQL reads the row, and with it the
/// time, again where a transaction it waited for changed the attempt, so the
/// time of a change is never before that of the one it follows.
macro_rules! select_record {
    () => {
        "SELECT attempt.delivery_id, delivery.test_id, delivery.test_version, delivery.ends_at,
                delivery.end_waits_for_answers, delivery.time_warning_minutes,
                delivery.break_seconds,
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
                attempt.break_started_at, provatia_time(attempt.time_runs_from) AS time
         FROM retrievable_attempts attempt
             JOIN deliveries delivery USING (tenant_id, delivery_id)
             LEFT JOIN attempt_deadlines deadline USING (tenant_id, attempt_id)
         WHERE attempt.attempt_id = $1"
    };
}

/// The kernel's time for an attempt, as the database's `provatia_time` gives
/// it: the time as of which the attempt is read, and, where that is when it
/// began to stand still in an outage, the end of that.
type KernelTime = (OffsetDateTime, Option<OffsetDateTime>);

/// How an attempt's record is read: locked until the transaction ends, for
/// a change, or without a lock, for a reading.
#[derive(Clone, Copy)]
pub(super) enum RecordLock {
    Exclusive,
    None,
}

/// An attempt's record, with the content the attempt is restored with.
pub(super) struct StoredAttempt {
    pub(super) tenant: TenantId,
    pub(super) id: AttemptId,
    pub(super) record: StoredRecord,
    /// The time as of which it is restored: the kernel's when the record was
    /// read, or, where an outage comes first, when its time began to stand
    /// still in it.
    pub(super) now: OffsetDateTime,
    /// The end of that outage.
    pub(super) outage_ended_at: Option<OffsetDateTime>,
    pub(super) replacements: Replacements,
    pub(super) left_out: Vec<(ItemId, LeftOut)>,
    /// The content the delivery's test version pins, with the replacements.
    pub(super) content: Arc<CachedTest>,
    pub(super) cache: Arc<ContentCache>,
}

impl StoredAttempt {
    /// Opens a transaction of `tenant` for a request to the attempt `id`,
    /// and reads the attempt's record in it, locked as `lock` says, once the
    /// time limits that have elapsed, the limit of a break it has reached,
    /// its delivery's end, if it has passed, and the outages it has yet to
    /// stand still through are applied. What they change commits in a
    /// transaction of its own: a request that the attempt's new state refuses
    /// rolls back only what it did, and the attempt stays as the kernel left
    /// it. With nothing due, the transaction that found so is the request's.
    /// Nothing elapses in an attempt whose session cannot be restored, so that
    /// a request that ends it, or reads its record alone, goes on.
    pub(super) async fn begin(
        opening: impl Into<Opening<'_>>,
        cache: &Arc<ContentCache>,
        (tenant, id): (TenantId, AttemptId),
        lock: RecordLock,
    ) -> Result<(Transaction, Self), ApiError> {
        let opening = opening.into();
        let database = opening.database();
        let mut tests = TestsAtHand::new(cache, tenant);
        let (mut transaction, stored) = Self::open(opening, &mut tests, id, lock, false).await?;
        if !stored.is_due() {
            return Ok((transaction, stored));
        }
        AttemptSession::lock(&mut transaction, cache, tenant, id, Restore::Ending).await?;
        transaction.commit().await?;
        Self::open(Opening::Database(database), &mut tests, id, lock, false).await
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
        let opening = opening.into();
        let database = opening.database();
        let mut tests = TestsAtHand::new(cache, tenant);
        let lock = RecordLock::None;
        let (mut transaction, mut stored) = Self::open(opening, &mut tests, id, lock, true).await?;
        if stored.is_due() {
            // The connection returns to the pool before another is taken.
            drop(transaction);
            drop(Self::begin(database, cache, (tenant, id), lock).await?);
            let opening = Opening::Database(database);
            (transaction, stored) = Self::open(opening, &mut tests, id, lock, true).await?;
        }
        Ok((stored.record.state == AttemptState::Completed).then_some((transaction, stored)))
    }

    /// Opens a transaction, or a `snapshot`, and reads the attempt `id` in it
    /// ([`StoredAttempt::read`]), in another where its test had to be read.
    async fn open(
        mut opening: Opening<'_>,
        tests: &mut TestsAtHand<'_>,
        id: AttemptId,
        lock: RecordLock,
        snapshot: bool,
    ) -> Result<(Transaction, Self), ApiError> {
        loop {
            let (mut transaction, database) = if snapshot {
                opening.begin_snapshot(tests.tenant).await?
            } else {
                opening.begin(tests.tenant).await?
            };
            match Self::read(&mut transaction, tests, id, lock).await {
                Ok(stored) => return Ok((transaction, stored)),
                Err(halt) => {
                    // The connection returns to the pool before the wait.
                    drop(transaction);
                    tests.read(halt, Source::Apart(database)).await?;
                }
            }
            opening = Opening::Database(database);
        }
    }

    /// Reads the record of the attempt `id`, locked as `lock` says, with its
    /// content, where it is among `tests`.
    pub(super) async fn read(
        transaction: &mut Transaction,
        tests: &TestsAtHand<'_>,
        id: AttemptId,
        lock: RecordLock,
    ) -> Result<Self, Halt> {
        let query = match lock {
            RecordLock::Exclusive => concat!(select_record!(), " FOR UPDATE OF attempt"),
            RecordLock::None => select_record!(),
        };
        let record: StoredRecord = sqlx::query_as(query)
            .bind(id)
            .fetch_optional(&mut **transaction)
            .await?
            .ok_or_else(|| not_found(id))?;
        let test = (record.test_id, record.test_version);
        let (replacements, left_out) = reevaluation::replacements(
            transaction,
            record.delivery_id,
            (record.pinned_rescoring, record.scored_rescoring),
            &record.refused_rescorings,
        )
        .await?;
        let content = tests.get(test, &replacements)?;
        let (now, outage_ended_at) = record.time;
        Ok(Self {
            tenant: tests.tenant,
            id,
            record,
            now,
            outage_ended_at,
            replacements,
            left_out,
            content,
            cache: Arc::clone(tests.cache),
        })
    }

    /// Whether a time limit of the open attempt has elapsed, a break has
    /// reached its limit, its delivery has ended, or it has yet to stand still
    /// through an outage.
    pub(super) fn is_due(&self) -> bool {
        let record = &self.record;
        let mut dues = record.due_at.into_iter().chain(record.ends_at);
        record.state != AttemptState::Completed
            && (self.outage_ended_at.is_some() || dues.any(|due| due <= self.now))
    }

    /// Locks the attempt's delivery until the transaction ends, against a
    /// change of its end and against applying it, and takes the end that
    /// stands then: one moved while the lock was waited for is not the one
    /// read with the record.
    pub(super) async fn lock_delivery(
        &mut self,
        transaction: &mut Transaction,
    ) -> Result<(), sqlx::Error> {
        self.record.ends_at =
            sqlx::query_scalar("SELECT ends_at FROM deliveries WHERE delivery_id = $1 FOR SHARE")
                .bind(self.record.delivery_id)
                .fetch_one(&mut **transaction)
                .await?;
        Ok(())
    }

    /// The plan index of the candidate's position.
    fn position(&self) -> Result<Option<usize>, ApiError> {
        self.record
            .position
            .map(usize::try_from)
            .transpose()
            .map_err(|_| ApiError::unusable_stored("attempt", "a position is negative"))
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
    let read: Option<(Option<OffsetDateTime>, KernelTime)> = sqlx::query_as(
        "SELECT least(deadline.due_at, delivery.ends_at), provatia_time(attempt.time_runs_from)
         FROM retrievable_attempts attempt
         JOIN deliveries delivery USING (tenant_id, delivery_id)
         LEFT JOIN attempt_deadlines deadline USING (tenant_id, attempt_id)
         WHERE attempt.attempt_id = $1 AND attempt.state <> 'completed'",
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?;
    let left = read.and_then(|(due, (now, outage_ended_at))| match outage_ended_at {
        Some(_) => Some(Duration::ZERO),
        None => Some(due? - now),
    });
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
    /// The items restored, as the plan holds them.
    pub(super) plan: BTreeMap<usize, PlannedItem>,
    /// What each restored item's session row records beside the session,
    /// for the items that have one.
    pub(super) rows: BTreeMap<usize, ItemRow>,
    pub(super) unreadable: Unreadable,
}

/// The stored parts of a session that the end of the attempt could not read,
/// this one or the one that completed it, in whose place it has others, which
/// the end writes over them.
#[derive(Debug, Default)]
pub(super) struct Unreadable {
    /// Whether the test-level part is one of them.
    pub(super) test: bool,
    /// The plan indexes of the item sessions.
    pub(super) items: BTreeSet<usize>,
    /// The plan indexes of the states that portable custom interactions
    /// reported, stored beside an item session that can be read.
    pub(super) states: BTreeSet<usize>,
}

impl RestoredItems<WholePlan> {
    /// The session of the attempt `stored`, restored with its plan and the
    /// items `restore` names, and with every other, each row read once, where
    /// the runtime finds that the change needs them all or a maximum time has
    /// elapsed by `now`, which the second member says, and never of a session
    /// restored as ended.
    pub(super) async fn for_change(
        transaction: &mut Transaction,
        stored: &StoredAttempt,
        restore: Restore<'_>,
        now: OffsetDateTime,
    ) -> Result<(Self, bool), ApiError> {
        let (id, content): (_, &TestContent) = (stored.id, &stored.content);
        let elapsed = |session: &TestSession| {
            session
                .next_expiry(content)
                .is_some_and(|moment| moment <= timestamp(now))
        };
        let ending = matches!(restore, Restore::Ending);
        let mut items = StoredItems::of(stored, ending);
        let plan = plan::read(transaction, id).await?;
        let keys: Vec<ItemKey> = plan.iter().map(|planned| planned.key.clone()).collect();
        let mut others: BTreeMap<usize, PlannedItem> = plan.into_iter().enumerate().collect();
        let Some(indexes) = restore.indexes(&keys, stored.position()?) else {
            items.hold(others)?;
            items.read(transaction, content, Rows::Every).await?;
            let session = if ending {
                items.session_to_end(content)?
            } else {
                items.restored(|saved| TestSession::restore(content, saved, Restored::All))?
            };
            let elapsed = elapsed(&session);
            return Ok((items.with(session), elapsed));
        };
        let held =
            |saved: &SavedTestSession| TestSession::restore(content, saved, Restored::Held(&keys));
        items.hold(
            indexes
                .iter()
                .filter_map(|index| others.remove_entry(index)),
        )?;
        let indexes = stored_indexes(indexes)?;
        items.read(transaction, content, Rows::At(&indexes)).await?;
        let mut session = items.restored(held)?;
        let elapsed = elapsed(&session);
        let every = elapsed
            || match restore {
                Restore::Moved(to) => session.items_needed(content, to),
                Restore::Submitted(key) => session.items_needed_to_submit(content, key),
                Restore::Resumed => session.items_needed_to_resume(),
                Restore::Current | Restore::Granted(_) | Restore::All | Restore::Ending => {
                    ItemsNeeded::Positions(Vec::new())
                }
            } == ItemsNeeded::Every;
        if every && !others.is_empty() {
            items.hold(others)?;
            items
                .read(transaction, content, Rows::Except(&indexes))
                .await?;
            session = items.restored(held)?;
        }
        Ok((items.with(session), elapsed))
    }
}

impl RestoredItems<HeldKeys> {
    /// The session of the attempt `stored`, restored without its plan with
    /// the item of `key` and the item the candidate is at. The row of an item
    /// session holds all of an item that was presented, so a change to the
    /// item the candidate is at reads that row alone; the plan is read for
    /// another, whose place it gives, and for one that was not presented.
    pub(super) async fn of_item(
        transaction: &mut Transaction,
        stored: &StoredAttempt,
        key: &ItemKey,
    ) -> Result<Self, ApiError> {
        let (id, content): (_, &TestContent) = (stored.id, &stored.content);
        let position = stored.position()?;
        let mut items = StoredItems::of(stored, false);
        if let Some(position) = position {
            items.read_presented(transaction, content, position).await?;
        }
        if !items.plan.values().any(|held| held.key == *key) {
            let lacking: BTreeMap<usize, PlannedItem> = plan::read(transaction, id)
                .await?
                .into_iter()
                .enumerate()
                .filter(|(index, planned)| {
                    (planned.key == *key || Some(*index) == position)
                        && !items.plan.contains_key(index)
                })
                .collect();
            let indexes = stored_indexes(lacking.keys().copied())?;
            items.hold(lacking)?;
            items.read(transaction, content, Rows::At(&indexes)).await?;
        }
        let session = items.restored(|saved| TestSession::restore_items(content, saved))?;
        Ok(items.with(session))
    }
}

/// The item sessions a request reads of an attempt, by plan index.
#[derive(Clone, Copy)]
enum Rows<'a> {
    /// Every one.
    Every,
    /// Every one but those at these indexes, which the request has read.
    Except(&'a [i32]),
    /// Those at these indexes.
    At(&'a [i32]),
}

/// The stored parts of the items a request restores, as the runtime
/// restores them, with what their rows hold beside them.
struct StoredItems {
    /// The attempt they are of.
    id: AttemptId,
    /// Whether they are restored for an end that takes the attempt with the
    /// parts that can be read ([`Restore::Ending`]).
    ending: bool,
    saved: SavedTestSession,
    plan: BTreeMap<usize, PlannedItem>,
    rows: BTreeMap<usize, ItemRow>,
    unreadable: Unreadable,
}

impl StoredItems {
    /// No item of the attempt `stored`.
    fn of(stored: &StoredAttempt, ending: bool) -> Self {
        Self {
            id: stored.id,
            ending,
            saved: SavedTestSession {
                test: stored.record.test_session.clone(),
                items: BTreeMap::new(),
            },
            plan: BTreeMap::new(),
            rows: BTreeMap::new(),
            unreadable: Unreadable::default(),
        }
    }

    /// Adds the items `planned`, each by its plan index, without a session.
    fn hold(
        &mut self,
        planned: impl IntoIterator<Item = (usize, PlannedItem)>,
    ) -> Result<(), ApiError> {
        for (index, planned) in planned {
            let instance = serde_json::from_str(&planned.instance)
                .map_err(|_| ApiError::unusable_stored("attempt", "an item instance is no JSON"))?;
            let item = SavedItem {
                reference: planned.key.reference.clone(),
                instance,
                session: None,
            };
            self.saved.items.insert(index, item);
            self.plan.insert(index, planned);
        }
        Ok(())
    }

    /// Gives the items held the sessions that `rows` names of the attempt,
    /// a session of `content`.
    async fn read(
        &mut self,
        transaction: &mut Transaction,
        content: &TestContent,
        rows: Rows<'_>,
    ) -> Result<(), ApiError> {
        let id = self.id;
        // A statement for each kind of read. PostgreSQL keeps the plan of one
        // that names its places one by one, and plans one that takes them in
        // an array anew at each call, since it knows of no array how long it
        // is: every request but a grant of time names one or two.
        let sessions: Vec<StoredSession> = match rows {
            Rows::Every => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states,
                            unreadable -> 'session' IS NOT NULL
                     FROM item_sessions WHERE attempt_id = $1",
                )
                .bind(id)
                .fetch_all(&mut **transaction)
                .await?
            }
            Rows::Except(indexes) => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states,
                            unreadable -> 'session' IS NOT NULL
                     FROM item_sessions WHERE attempt_id = $1 AND plan_index <> ALL ($2)",
                )
                .bind(id)
                .bind(indexes)
                .fetch_all(&mut **transaction)
                .await?
            }
            Rows::At(&[]) => Vec::new(),
            Rows::At(indexes) if let Some((one, other)) = pair(indexes) => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states,
                            unreadable -> 'session' IS NOT NULL
                     FROM item_sessions WHERE attempt_id = $1 AND plan_index IN ($2, $3)",
                )
                .bind(id)
                .bind(one)
                .bind(other)
                .fetch_all(&mut **transaction)
                .await?
            }
            Rows::At(indexes) => {
                sqlx::query_as(
                    "SELECT plan_index, session, revision, interaction_states,
                            unreadable -> 'session' IS NOT NULL
                     FROM item_sessions WHERE attempt_id = $1 AND plan_index = ANY ($2)",
                )
                .bind(id)
                .bind(indexes)
                .fetch_all(&mut **transaction)
                .await?
            }
        };
        for session in sessions {
            self.add(content, session)?;
        }
        Ok(())
    }

    /// Adds the item at the plan index `index` of the attempt, a session of
    /// `content`, from the row of its session, if it was presented.
    async fn read_presented(
        &mut self,
        transaction: &mut Transaction,
        content: &TestContent,
        index: usize,
    ) -> Result<(), ApiError> {
        let stored = stored_index(index)?;
        let row: Option<PresentedItem> = sqlx::query_as(
            "SELECT item_key, item_id, item_version, instance, session, revision, interaction_states,
                    unreadable -> 'session' IS NOT NULL AS was_unreadable
             FROM item_sessions WHERE attempt_id = $1 AND plan_index = $2",
        )
        .bind(self.id)
        .bind(stored)
        .fetch_optional(&mut **transaction)
        .await?;
        let Some(row) = row else {
            return Ok(());
        };
        let planned = PlannedItem {
            key: stored_key(&row.item_key)?,
            item: row.item_id,
            version: row.item_version,
            instance: stored_instance(row.instance),
        };
        self.hold([(index, planned)])?;
        let session = (
            stored,
            row.session,
            row.revision,
            row.interaction_states,
            row.was_unreadable,
        );
        self.add(content, session)
    }

    /// Gives an item held the session of the row `stored`, one of a session
    /// of `content`.
    fn add(&mut self, content: &TestContent, stored: StoredSession) -> Result<(), ApiError> {
        let (index, session, revision, interaction_states, was_unreadable) = stored;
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
        item.session = Some(session);
        if was_unreadable {
            self.unreadable.items.insert(index);
        }
        let interaction_states =
            match InteractionStates::from_stored(content.item(), interaction_states) {
                Err(UnusableStates(reason)) if self.ending => {
                    self.report_unreadable(Some(index), reason);
                    self.unreadable.states.insert(index);
                    InteractionStates::default()
                }
                states => states?,
            };
        self.rows.insert(
            index,
            ItemRow {
                revision,
                interaction_states,
            },
        );
        Ok(())
    }

    /// What `restore` restores from the parts read.
    fn restored<T>(
        &self,
        restore: impl Fn(&SavedTestSession) -> Result<T, RestoreError>,
    ) -> Result<T, ApiError> {
        restore(&self.saved)
            .map_err(|error| ApiError::unusable_stored("attempt", &log::chain(&error)))
    }

    /// The session restored from the parts of every item for an end of the
    /// attempt: ended already where they do not restore, with those that can
    /// be read ([`TestSession::restore_ended`]).
    fn session_to_end(&mut self, content: &TestContent) -> Result<TestSession, ApiError> {
        let error = match TestSession::restore(content, &self.saved, Restored::All) {
            Ok(session) => return Ok(session),
            Err(error) => error,
        };
        let (session, lost) = self.restored(|saved| TestSession::restore_ended(content, saved))?;
        if lost.is_empty() {
            // The candidate's walk is out of order, which an end does not
            // read.
            report_unusable_stored(
                "attempt",
                &log::chain(&error),
                [("attempt", json!(self.id))],
            );
        }
        for part in lost {
            self.report_unreadable(part.item, &log::chain(&part.error));
            match part.item {
                Some(index) => {
                    self.unreadable.items.insert(index);
                }
                None => self.unreadable.test = true,
            }
        }
        Ok(session)
    }

    /// Reports that, for `reason`, what is stored of the item at the plan
    /// index `item`, or the test-level part, cannot be read.
    fn report_unreadable(&self, item: Option<usize>, reason: &str) {
        let planned = item.and_then(|index| self.plan.get(&index));
        let named = planned.map(|planned| ("item", json!(planned.key.to_string())));
        let attempt = [("attempt", json!(self.id))];
        report_unusable_stored("attempt", reason, attempt.into_iter().chain(named));
    }

    /// The items read, with `session`, which was restored from them.
    fn with<P: Plan>(self, session: TestSession<P>) -> RestoredItems<P> {
        RestoredItems {
            session,
            plan: self.plan,
            rows: self.rows,
            unreadable: self.unreadable,
        }
    }
}

/// `indexes` as the two places that a statement names one by one, the same
/// twice where there is one, or `None` where there are more.
const fn pair(indexes: &[i32]) -> Option<(i32, i32)> {
    match *indexes {
        [one] => Some((one, one)),
        [one, other] => Some((one, other)),
        _ => None,
    }
}

/// An attempt's record with the fields of its delivery and its next
/// deadline, as the query `select_record!` reads them. What each holds
/// stands at [`AttemptRecord`](super::AttemptRecord).
#[derive(sqlx::FromRow)]
pub(super) struct StoredRecord {
    /// The kernel's time for the attempt when the record was read.
    time: KernelTime,
    pub(super) delivery_id: DeliveryId,
    pub(super) test_id: TestId,
    pub(super) test_version: i32,
    pub(super) ends_at: Option<OffsetDateTime>,
    pub(super) end_waits_for_answers: bool,
    pub(super) time_warning_minutes: i32,
    #[sqlx(flatten)]
    pub(super) breaks: Breaks,
    pub(super) review_policy: ReviewPolicy,
    pub(super) candidate: String,
    pub(super) preview: bool,
    pub(super) pnp_document: Option<String>,
    pub(super) state: AttemptState,
    pub(super) version: i32,
    pub(super) position: Option<i32>,
    pub(super) position_change: PositionChange,
    pub(super) test_session: Value,
    pub(super) due_at: Option<OffsetDateTime>,
    pub(super) items_presented: i32,
    pub(super) responded: ItemSet,
    pub(super) closed_unanswered: ItemSet,
    #[sqlx(try_from = "Vec<Option<String>>")]
    pub(super) chosen_labels: ChosenLabels,
    pub(super) questions_answered: QuestionsAnswered,
    pub(super) response_bytes: i64,
    pub(super) pinned_rescoring: i32,
    pub(super) scored_rescoring: i32,
    #[sqlx(json)]
    pub(super) refused_rescorings: Refused,
    pub(super) sections_cut_short: Vec<String>,
    pub(super) test_parts_closed_before_start: Json<Vec<NamedTestPart>>,
}

/// An item session's row: its plan index, its session, its revision, the
/// states of its portable custom interactions in their stored form, and
/// whether the end of the attempt could not read the session that stood there.
type StoredSession = (i32, Value, i32, Value, bool);

/// An item session's row with what it repeats of the plan.
#[derive(sqlx::FromRow)]
struct PresentedItem {
    item_key: String,
    item_id: ItemId,
    item_version: i32,
    instance: Json<Box<RawValue>>,
    session: Value,
    revision: i32,
    interaction_states: Value,
    was_unreadable: bool,
}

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
fn stored_indexes(indexes: impl IntoIterator<Item = usize>) -> Result<Vec<i32>, ApiError> {
    indexes.into_iter().map(stored_index).collect()
}
