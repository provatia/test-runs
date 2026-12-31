//! How often each question of an examination was answered right
//! (`specs/platform/results-release` "Counting right answers"), and the
//! questions whose keys staff check, which the count of a release names, so
//! that a key that names the wrong option is found before a candidate reads a
//! score by it, or, where each reads theirs as they end, a day later.
//!
//! The close and the end of a rescoring make the count due ([`make_due`]), as
//! does, a day ahead, an attempt that ends while results are released at
//! completion or candidates may cancel theirs ([`make_due_within_a_day`]). The
//! queue's worker makes it from the results the kernel holds ([`count_due`]),
//! as work of the kind [`Kind::RightAnswers`], and keeps after each request
//! what it has counted, so that a run that ends early, as each does after
//! [`RUN`], is gone on with by the next. Staff who find a key in doubt right
//! say so ([`confirm`]). What is kept names no candidate. The module owns the
//! table `right_answers`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::questions::look::OptionLabels;
use provatia_authoring::questions::one_answer::OneAnswer;
use provatia_authoring::questions::{Answers, Question};
use provatia_kernel_client::{
    self as kernel_client, AttemptId, ChosenItem, Client, ContentDescription, DeliveryId,
    RequestError, ResultQuery, TestId,
};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json as Stored;
use time::OffsetDateTime;
use tokio::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

use super::corrected_content::NotTakenOver;
use crate::access::Scope;
use crate::examinations::{self, Examination, ExaminationState, entries};
use crate::id::{EntryId, ExaminationId, ItemId};
use crate::kernel::numbering::Numbering;
use crate::kernel::{ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE, Tenant, TenantError, if_held};
use crate::queue::{self, Kind};

/// The outcome of an item that holds its score.
const SCORE: &str = "SCORE";

/// How far apart two scores that are the same may lie, as sums of decimal
/// fractions do.
const ROUNDING: f64 = 1e-9;

/// The candidates whose answer to a question is scored at least for its share
/// to say anything of its key.
const MIN_SCORED: u32 = 30;

/// Those who answered a question right, and those who did not, at least for a
/// comparison of the two to say anything of its key.
const MIN_COMPARED: u32 = 5;

/// How many questions are named at least before a release: those whose key is
/// in doubt, and others to make up as many.
const NAMED: usize = 3;

/// The questions with one right option at least for it to say anything of the
/// whole key that a wrong one leads in more than three quarters of them.
const MIN_OF_KEY: usize = 10;

/// How long after an attempt ends the answers of an open examination are
/// counted, which is how often they are at most.
const COUNTED_AFTER: Duration = Duration::from_hours(24);

/// How long a run of the queue goes on asking the kernel for results, so that
/// the other work of the organisation, of which one row is processed at a
/// time, waits no longer for a count of any size. Chosen, not measured.
const RUN: Duration = Duration::from_secs(10);

/// Shares of the points of a test, of which the average is asked.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Shares {
    count: u32,
    sum: f64,
}

impl Shares {
    fn add(&mut self, other: Self) {
        self.count += other.count;
        self.sum += other.sum;
    }

    fn average(self) -> f64 {
        self.sum / f64::from(self.count)
    }
}

/// What was counted of a question, over the results that one version of its
/// item scored, and what that version declares.
#[derive(Debug, Serialize, Deserialize)]
struct Tally {
    /// Its key in the test.
    key: String,
    /// The item, and the number of the version.
    item: kernel_client::ItemId,
    version: u32,
    /// Its title.
    title: String,
    /// The greatest score it declares.
    maximum: Option<f64>,
    /// Whether a person or another program gives its score, or a part of it.
    is_given: bool,
    /// How many opened it whose answer is scored, and how many of them
    /// answered it right, which is with its greatest score.
    opened: u32,
    right: u32,
    /// How many chose each option, by its identifier.
    chosen: BTreeMap<String, u32>,
    /// The share that those who answered it right have of the points of all
    /// other questions they opened, and that of the others who opened it.
    rest_of_right: Shares,
    rest_of_others: Shares,
}

impl Tally {
    /// That of the version that scored `item`, read with `client`, with
    /// nothing counted.
    async fn of(client: &Client, item: &ChosenItem) -> Result<Self, RequestError> {
        let (id, version) = (&item.item, item.scored_version);
        let described = client.describe_content_version(id, version).await?;
        Ok(Self {
            key: item.key.clone(),
            item: id.clone(),
            version,
            maximum: described.outcome(SCORE).and_then(|score| score.maximum),
            is_given: (described.outcomes.iter()).any(|outcome| outcome.external_scored.is_some()),
            title: described.title,
            opened: 0,
            right: 0,
            chosen: BTreeMap::new(),
            rest_of_right: Shares::default(),
            rest_of_others: Shares::default(),
        })
    }
}

/// The tallies, by the key of the question and the version of its item.
type Tallies = BTreeMap<(String, u32), Tally>;

/// The place of `item`, of a result, among the tallies.
fn place_of(item: &ChosenItem) -> (String, u32) {
    (item.key.clone(), item.scored_version)
}

/// Adds the answers that `items`, those of one result, record to `tallies`,
/// which hold each, without one whose score rests on a score still awaited, or
/// on processing that stopped. A question that declares no greatest score is
/// left out of the shares of the points.
fn add(items: Vec<ChosenItem>, tallies: &mut Tallies) {
    let is_score = |outcome: &kernel_client::QtiIdentifier| outcome.as_str() == SCORE;
    let scored: Vec<(ChosenItem, f64)> = items
        .into_iter()
        .filter(|item| !item.unsettled_outcomes.iter().any(is_score))
        .map(|item| {
            let score = item.outcomes.iter().find(|(outcome, _)| is_score(outcome));
            let score = score.and_then(|(_, value)| value.number()).unwrap_or(0.0);
            (item, score)
        })
        .collect();
    let (mut points, mut most) = (0.0, 0.0);
    for (item, score) in &scored {
        if let Some(maximum) = tallies[&place_of(item)].maximum {
            points += score;
            most += maximum;
        }
    }
    for (item, score) in scored {
        let Some(tally) = tallies.get_mut(&place_of(&item)) else {
            continue;
        };
        let (own, maximum) = tally.maximum.map_or((0.0, 0.0), |most| (score, most));
        let rest = most - maximum;
        let rest = if rest > ROUNDING {
            Shares {
                count: 1,
                sum: (points - own) / rest,
            }
        } else {
            Shares::default()
        };
        tally.opened += 1;
        if tally.maximum.is_some_and(|most| score > most - ROUNDING) {
            tally.right += 1;
            tally.rest_of_right.add(rest);
        } else {
            tally.rest_of_others.add(rest);
        }
        for option in item.responses.into_values().filter_map(|choice| choice.0) {
            *tally.chosen.entry(option).or_default() += 1;
        }
    }
}

/// An option, by what every candidate knew it by, and how many chose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct CountedOption {
    /// The label that stood before it, such as `B`; absent where none did,
    /// or where the options were shuffled for each candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// Its text, cut after a word at 100 characters at most, where `label`
    /// is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    text: Option<String>,
    /// How many chose it.
    #[schema(minimum = 0)]
    chosen: u32,
}

/// A question, as only who reads content is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct CountedQuestion {
    /// Its item.
    #[schema(value_type = ItemId)]
    item: kernel_client::ItemId,
    /// The number of the last version of it that scored an answer.
    #[schema(minimum = 1)]
    version: u32,
    /// The title of the item.
    title: String,
    /// The right option of a question with one; absent for any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    key: Option<CountedOption>,
    /// Beside `key`, the wrong option chosen most, unless nobody chose one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    most_chosen_wrong: Option<CountedOption>,
}

/// How often a question was answered right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct RightAnswers {
    /// Its number in the test; absent where candidates may have seen it
    /// under another.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1)]
    number: Option<u32>,
    /// The candidates who opened it and whose answer to it is scored.
    #[schema(minimum = 30)]
    opened: u32,
    /// Those of them who answered it right, which is with the greatest score
    /// it gives.
    #[schema(minimum = 0)]
    right: u32,
    /// Whether its key may be wrong, by the answers. Of a question with one
    /// right option: a wrong one was chosen more often, and those who were
    /// right have on average a smaller share of the points of all other
    /// questions than the others, or are fewer than 5. Of any other: nobody was
    /// right, or, unless a CAT engine chose it, those who were right have such
    /// a smaller share, with at least 5 of each.
    key_doubted: bool,
    /// Whether its key is in doubt and a later version of its item is stored,
    /// with another document, which a rescoring takes over; false where the
    /// kernel does not say so within 1 second.
    corrected: bool,
    /// The question, for a request with `content:read` as well, or, once the
    /// examination is closed, with `results:release`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    question: Option<CountedQuestion>,
}

impl RightAnswers {
    /// What is told of it to who does not read what was asked, which is nothing
    /// where it has no number, since its title alone names it.
    pub(super) fn without_question(self) -> Option<Self> {
        self.number?;
        Some(Self {
            question: None,
            ..self
        })
    }

    /// Notes whether its key is in doubt and among `later`, what was corrected
    /// since the examination.
    pub(super) fn note_corrected(&mut self, later: &[NotTakenOver]) {
        let item = self.question.as_ref().map(|question| &question.item);
        self.corrected = self.key_doubted
            && item.is_some_and(|item| later.iter().any(|content| content.corrects(item)));
    }

    /// Whether its key is in doubt.
    pub(super) fn is_key_doubted(&self) -> bool {
        self.key_doubted
    }

    /// Whether it names the right option.
    pub(super) fn names_key(&self) -> bool {
        self.question
            .as_ref()
            .is_some_and(|question| question.key.is_some())
    }
}

provatia_api::named_values! {
    /// Why the answers say nothing of the key of a question.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub(crate) enum UncheckedReason(
        "a reason the answers say nothing of a key",
        "Why the answers say nothing of the key of a question."
    ) {
        /// Fewer than 30 candidates have a scored answer to it.
        FewCandidates = "few_candidates",
        /// A person or another program gives its score, or a part of it.
        ScoredElsewhere = "scored_elsewhere",
        /// It declares no greatest score above 0, by which an answer is right.
        NoGreatestScore = "no_greatest_score",
        /// Each of its options gives points, so that none is wrong.
        EveryOptionScores = "every_option_scores",
        /// Its item stands for several questions, whose answers are counted as
        /// one.
        SeveralQuestions = "several_questions",
    }
}

/// How many questions were not checked for one reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct UncheckedKeys {
    /// Why.
    reason: UncheckedReason,
    /// How many questions.
    #[schema(minimum = 1)]
    questions: u32,
}

/// What the answers of an examination say of the keys of its questions.
#[derive(Debug, Default)]
pub(super) struct Checked {
    /// The questions whose keys staff check, in that order.
    pub(super) to_check: Vec<RightAnswers>,
    /// How many questions were not checked, by reason.
    pub(super) unchecked: Vec<UncheckedKeys>,
    /// Whether the answers were counted at all.
    pub(super) is_counted: bool,
    /// Whether a wrong option was chosen more often than the right one in more
    /// than three quarters of the questions that have one, at least
    /// [`MIN_OF_KEY`], as where the key is another paper's.
    pub(super) wrong_options_lead: bool,
}

/// The key of a question, by the version of the item that states it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub(crate) struct KeyOfVersion {
    /// The item.
    #[schema(value_type = ItemId)]
    pub(super) item: kernel_client::ItemId,
    /// The number of the version.
    #[schema(minimum = 1)]
    pub(super) version: u32,
}

/// What is kept of a count: the questions whose keys are in doubt and
/// [`NAMED`] others, and the keys that staff said are right.
#[derive(Debug, Default, sqlx::FromRow)]
struct Kept {
    #[sqlx(json)]
    to_check: Vec<RightAnswers>,
    #[sqlx(json)]
    unchecked: Vec<UncheckedKeys>,
    #[sqlx(json)]
    confirmed: Vec<KeyOfVersion>,
    wrong_options_lead: bool,
}

impl Kept {
    /// The questions left to check, without those whose keys staff said are
    /// right.
    fn left(&self) -> impl Iterator<Item = &RightAnswers> {
        self.to_check.iter().filter(|counted| {
            !(counted.question.iter()).any(|question| {
                (self.confirmed.iter())
                    .any(|key| (&key.item, key.version) == (&question.item, question.version))
            })
        })
    }

    /// How many of them have their keys in doubt.
    fn doubted(&self) -> i32 {
        let doubted = self.left().filter(|counted| counted.key_doubted).count();
        i32::try_from(doubted).unwrap_or(i32::MAX)
    }
}

/// Makes the count of `examination`, of the organisation `transaction` acts
/// for, due now, where it is closed, releases its results at completion, or
/// lets candidates cancel theirs, and forgets what was counted before.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let due_at: Option<OffsetDateTime> = sqlx::query_scalar(
        "INSERT INTO right_answers (organization_id, examination_id, due_at)
         SELECT organization_id, examination_id, now() FROM examinations
         WHERE examination_id = $1
           AND (state = 'closed'
                OR state = 'published'
                   AND (results_released = 'at_completion' OR candidates_may_cancel))
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = excluded.due_at, next_due_at = NULL, counted_to = NULL,
                       counted = '[]', to_check = '[]', unchecked = '[]', doubted = 0,
                       wrong_options_lead = false
         RETURNING due_at",
    )
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?;
    if let Some(due_at) = due_at {
        queue::insert(transaction, Kind::RightAnswers, due_at).await?;
    }
    Ok(())
}

/// Makes the counts of those of `examinations`, of the organisation
/// `transaction` acts for, that are open and release their results at
/// completion or let candidates cancel theirs due [`COUNTED_AFTER`] from now,
/// where none is due. One that is
/// due by now may have passed the attempt that ended, and so is followed by
/// another then. What was counted before stands until then.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due_within_a_day(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    let due_at: Vec<OffsetDateTime> = sqlx::query_scalar(
        "INSERT INTO right_answers AS kept (organization_id, examination_id, due_at)
         SELECT organization_id, examination_id, now() + make_interval(secs => $2)
         FROM examinations AS examination
         WHERE examination_id = ANY($1) AND state = 'published'
           AND (results_released = 'at_completion' OR candidates_may_cancel)
           AND NOT EXISTS (SELECT FROM right_answers AS answers
                           WHERE answers.examination_id = examination.examination_id
                             AND (answers.due_at > clock_timestamp()
                                  OR answers.next_due_at IS NOT NULL))
         ORDER BY examination_id
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = coalesce(kept.due_at, excluded.due_at),
                       next_due_at = CASE WHEN kept.due_at <= clock_timestamp()
                           THEN coalesce(kept.next_due_at, excluded.due_at) END
         RETURNING due_at",
    )
    .bind(examinations)
    .bind(COUNTED_AFTER.as_secs_f64())
    .fetch_all(&mut *transaction)
    .await?;
    if let Some(due_at) = due_at.into_iter().min() {
        queue::insert(transaction, Kind::RightAnswers, due_at).await?;
    }
    Ok(())
}

/// Keeps that staff said `key`, of a question of `examination` whose key is in
/// doubt, is right, and returns whether nobody had said so. `None` when that
/// key is not in doubt.
pub(super) async fn confirm(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    key: &KeyOfVersion,
) -> Result<Option<bool>, sqlx::Error> {
    let mut kept = lock_kept(transaction, examination).await?;
    if kept.confirmed.contains(key) {
        return Ok(Some(false));
    }
    let before = kept.doubted();
    kept.confirmed.push(key.clone());
    let doubted = kept.doubted();
    if doubted == before {
        return Ok(None);
    }
    sqlx::query("UPDATE right_answers SET confirmed = $2, doubted = $3 WHERE examination_id = $1")
        .bind(examination)
        .bind(Stored(&kept.confirmed))
        .bind(doubted)
        .execute(transaction)
        .await?;
    Ok(Some(true))
}

/// What is kept of the count of `examination`, locked; nothing where none is.
async fn lock_kept(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Kept, sqlx::Error> {
    let kept = sqlx::query_as(
        "SELECT to_check, unchecked, confirmed, wrong_options_lead FROM right_answers
         WHERE examination_id = $1 FOR UPDATE",
    )
    .bind(examination)
    .fetch_optional(transaction)
    .await?;
    Ok(kept.unwrap_or_default())
}

/// When the first count of the organisation `transaction` acts for is due, or
/// `None` when none is.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM right_answers")
        .fetch_one(transaction)
        .await
}

/// Whether the right answers of `examination`, of the organisation
/// `transaction` acts for, are being counted, and may name questions: none is
/// named of fewer candidates than [`MIN_SCORED`]. `None` before its close, and
/// where the scopes `held` do not read its results.
pub(crate) async fn load_counting(
    transaction: &mut PgConnection,
    held: &[Scope],
    examination: &Examination,
) -> Result<Option<bool>, sqlx::Error> {
    if examination.state != ExaminationState::Closed || !held.contains(&Scope::ResultsRead) {
        return Ok(None);
    }
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM right_answers
                        WHERE examination_id = $1 AND due_at IS NOT NULL)
            AND (SELECT count(*) >= $2 FROM entries
                 WHERE examination_id = $1 AND attempt_id IS NOT NULL AND state <> 'withdrawn')",
    )
    .bind(examination.id)
    .bind(i64::from(MIN_SCORED))
    .fetch_one(transaction)
    .await
    .map(Some)
}

/// What the answers of `examination`, of the organisation `transaction` acts
/// for, say of its keys, nothing until they are counted: the questions left to
/// check before its results are released, where `awaits_release`, and
/// otherwise those alone whose keys are in doubt.
pub(super) async fn load_checked(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    awaits_release: bool,
) -> Result<Checked, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Read {
        #[sqlx(flatten)]
        kept: Kept,
        is_counted: bool,
    }
    // While the examination is open, what the last count found stands until the
    // next, which is due already, has ended.
    let read: Option<Read> = sqlx::query_as(
        "SELECT to_check, unchecked, confirmed, wrong_options_lead,
                due_at IS NULL OR to_check <> '[]' OR unchecked <> '[]' AS is_counted
         FROM right_answers WHERE examination_id = $1",
    )
    .bind(examination)
    .fetch_optional(transaction)
    .await?;
    let Some(Read { kept, is_counted }) = read else {
        return Ok(Checked::default());
    };
    let named = if awaits_release { NAMED } else { 0 };
    Ok(Checked {
        to_check: (kept.left().enumerate())
            .take_while(|(place, counted)| counted.key_doubted || *place < named)
            .map(|(_, counted)| counted.clone())
            .collect(),
        unchecked: kept.unchecked,
        is_counted,
        wrong_options_lead: kept.wrong_options_lead,
    })
}

/// Goes on with each count of `tenant` that is due, for [`RUN`] at most.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn count_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<ExaminationId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(
                "SELECT examination_id FROM right_answers WHERE due_at <= now() ORDER BY due_at",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    let until = Instant::now() + RUN;
    let due: Vec<(ExaminationId, Instant)> = due
        .into_iter()
        .map(|examination| (examination, until))
        .collect();
    let named = |(examination, _): &(ExaminationId, Instant)| examination.to_string();
    tenant.each(Kind::RightAnswers, due, named, count).await
}

/// A count under way.
struct Counting {
    /// When it was due, by which its row is found while no other count has
    /// taken its place.
    due_at: OffsetDateTime,
    /// The last entry counted, or one before the first.
    counted_to: EntryId,
    /// What was counted.
    tallies: Tallies,
    /// The examination's delivery.
    delivery: DeliveryId,
    /// The test it offers, and the number of its version.
    test: (TestId, u32),
}

/// Goes on with the count of `examination`, of `tenant`, until `until`, or
/// ends it.
async fn count(
    tenant: &Tenant,
    &(examination, until): &(ExaminationId, Instant),
) -> Result<(), TenantError> {
    let started = tenant.read(async |transaction| load(transaction, examination).await);
    let Some(mut counting) = started.await? else {
        return Ok(());
    };
    let client = tenant.client().await?;
    let checked = loop {
        if Instant::now() >= until {
            return Ok(());
        }
        let counted_to = counting.counted_to;
        let next = tenant
            .read(async |transaction| list_attempts(transaction, examination, counted_to).await);
        let (entries, attempts): (Vec<EntryId>, Vec<AttemptId>) = next.await?.into_iter().unzip();
        let Some(last) = entries.last() else {
            break check(client, &counting).await?;
        };
        let added = add_results(client, &counting.delivery, &attempts, &mut counting.tallies);
        if if_held(added.await)?.is_none() {
            // The delivery was deleted since, and its results with it.
            break Checked::default();
        }
        counting.counted_to = *last;
        if !update_counted(tenant, examination, &counting).await? {
            return Ok(());
        }
    };
    let mut transaction = tenant.begin().await?;
    let kept = Kept {
        to_check: checked.to_check,
        unchecked: checked.unchecked,
        wrong_options_lead: checked.wrong_options_lead,
        ..lock_kept(&mut transaction, examination).await?
    };
    sqlx::query(
        "UPDATE right_answers
         SET due_at = next_due_at, next_due_at = NULL, counted_to = NULL, counted = '[]',
             to_check = $3, unchecked = $4, doubted = $5, wrong_options_lead = $6
         WHERE examination_id = $1 AND due_at = $2",
    )
    .bind(examination)
    .bind(counting.due_at)
    .bind(Stored(&kept.to_check))
    .bind(Stored(&kept.unchecked))
    .bind(kept.doubted())
    .bind(kept.wrong_options_lead)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// The count of `examination`, of the organisation `transaction` acts for,
/// that is due, or `None` when none is, or it is closed and an attempt still
/// open, of which the kernel is to say that it is completed.
async fn load(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Counting>, sqlx::Error> {
    let kept: Option<(OffsetDateTime, Option<EntryId>, Stored<Vec<Tally>>)> = sqlx::query_as(
        "SELECT due_at, counted_to, counted FROM right_answers
         WHERE examination_id = $1 AND due_at IS NOT NULL",
    )
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?;
    let found = examinations::load(transaction, examination).await?;
    let (Some((due_at, counted_to, Stored(counted))), Some(found)) = (kept, found) else {
        return Ok(None);
    };
    if found.state == ExaminationState::Closed
        && entries::load_open_attempt(transaction, examination).await?
    {
        return Ok(None);
    }
    let test = found.settings.tested();
    Ok(found.delivery.map(|delivery| Counting {
        due_at,
        counted_to: counted_to.unwrap_or_else(|| Uuid::nil().into()),
        tallies: counted
            .into_iter()
            .map(|tally| ((tally.key.clone(), tally.version), tally))
            .collect(),
        delivery,
        test,
    }))
}

/// The next entries of `examination` after `counted_to`, as many as a request
/// names, each with the first of its attempts that is completed: a later one
/// may have been sat with the solutions known, which state a wrong key too. One
/// whose result is cancelled counts, since a wrong key is a reason to cancel.
async fn list_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    counted_to: EntryId,
) -> Result<Vec<(EntryId, AttemptId)>, sqlx::Error> {
    let rows: Vec<(EntryId, String)> = sqlx::query_as(
        "SELECT entry.entry_id, first.attempt_id
         FROM entries AS entry CROSS JOIN LATERAL (
             SELECT attempt.attempt_id FROM entry_attempts AS attempt
             WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NOT NULL
             ORDER BY attempt.started_at LIMIT 1) AS first
         WHERE entry.examination_id = $1 AND entry.entry_id > $2 AND entry.state <> 'withdrawn'
         ORDER BY entry.entry_id LIMIT $3",
    )
    .bind(examination)
    .bind(counted_to)
    .bind(i64::try_from(ATTEMPTS_A_REQUEST).unwrap_or(i64::MAX))
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(entry, attempt)| (entry, attempt.into()))
        .collect())
}

/// Adds the results of `attempts`, of `delivery`, read with `client`, to
/// `tallies`, without the questions annulled, whose points everyone has. One
/// the kernel holds no more is left out.
async fn add_results(
    client: &Client,
    delivery: &DeliveryId,
    attempts: &[AttemptId],
    tallies: &mut Tallies,
) -> Result<(), RequestError> {
    let mut cursor = None;
    loop {
        let query = ResultQuery {
            attempts,
            cursor: cursor.as_ref(),
        };
        let mut page = client.list_result_choices(delivery, &query).await?;
        for result in &mut page.data {
            let annulled = &result.annulled_items;
            let is_annulled = |item: &ChosenItem| annulled.iter().any(|of| of.item == item.item);
            result.items.retain(|item| !is_annulled(item));
        }
        let mut met = BTreeSet::new();
        let new: Vec<_> = (page.data.iter().flat_map(|result| &result.items))
            .filter(|item| !tallies.contains_key(&place_of(item)) && met.insert(place_of(item)))
            .map(|item| Tally::of(client, item))
            .collect();
        let new: Vec<Tally> = stream::iter(new)
            .buffer_unordered(REQUESTS_AT_ONCE)
            .try_collect()
            .await?;
        tallies.extend(
            new.into_iter()
                .map(|tally| ((tally.key.clone(), tally.version), tally)),
        );
        for result in page.data {
            add(result.items, tallies);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(());
        }
    }
}

/// Keeps how far `counting` is, and returns whether it still counts: the count
/// was not made due again meanwhile, nor the examination deleted.
async fn update_counted(
    tenant: &Tenant,
    examination: ExaminationId,
    counting: &Counting,
) -> Result<bool, sqlx::Error> {
    let mut transaction = tenant.begin().await?;
    let updated = sqlx::query(
        "UPDATE right_answers SET counted_to = $3, counted = $4
         WHERE examination_id = $1 AND due_at = $2",
    )
    .bind(examination)
    .bind(counting.due_at)
    .bind(counting.counted_to)
    .bind(Stored(counting.tallies.values().collect::<Vec<_>>()))
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(updated.rows_affected() == 1)
}

/// A question whose key the answers say something of, over every version of its
/// item that scored one.
struct Counted<'a> {
    /// Its number in the test, if it has one.
    number: Option<u32>,
    /// The last of those versions.
    tally: &'a Tally,
    opened: u32,
    right: u32,
    chosen: BTreeMap<&'a str, u32>,
    rest_of_right: Shares,
    rest_of_others: Shares,
    /// Its options, of a question with one right option.
    options: Option<Options>,
    /// Whether a CAT engine chose it for each candidate.
    is_adaptive: bool,
}

/// The options of a question with one right option, and the labels before them
/// where every candidate saw the same.
struct Options {
    one: OneAnswer,
    labels: Option<OptionLabels>,
}

impl<'a> Counted<'a> {
    /// The question that `tallies` are of, one for each version, with the
    /// number that `numbering` gives it, whether it `is_adaptive` or not.
    fn of(tallies: &[&'a Tally], numbering: &Numbering, is_adaptive: bool) -> Option<Self> {
        let tally = *tallies.last()?;
        let mut counted = Self {
            number: numbering.get(&tally.key),
            tally,
            opened: opened(tallies),
            right: tallies.iter().map(|tally| tally.right).sum(),
            chosen: BTreeMap::new(),
            rest_of_right: Shares::default(),
            rest_of_others: Shares::default(),
            options: None,
            is_adaptive,
        };
        for tally in tallies {
            counted.rest_of_right.add(tally.rest_of_right);
            counted.rest_of_others.add(tally.rest_of_others);
            for (option, count) in &tally.chosen {
                *counted.chosen.entry(option).or_default() += count;
            }
        }
        Some(counted)
    }

    /// The question with its options, as its document, read with `client`,
    /// holds them.
    async fn with_options(mut self, client: &Client) -> Result<Self, RequestError> {
        let Tally { item, version, .. } = self.tally;
        let document = client.read_content_version(item, *version).await?;
        self.options = Question::read_only(&document).and_then(|(question, is_shuffled)| {
            let labels = question.asked.look.labels.filter(|_| !is_shuffled);
            match question.answers {
                Answers::OneAnswer(one) => Some(Options { one, labels }),
                _ => None,
            }
        });
        Ok(self)
    }

    /// How many chose the option at `place` of `one`.
    fn chosen(&self, one: &OneAnswer, place: usize) -> u32 {
        let id = one.options[place].option.id.as_str();
        self.chosen.get(id).copied().unwrap_or_default()
    }

    /// The places of the right option and of the wrong one chosen most, the
    /// first of several, unless nobody chose one.
    fn places(&self, one: &OneAnswer) -> (Option<usize>, Option<usize>) {
        let is_right = |place: &usize| one.options[*place].option.id == one.right;
        let places = 0..one.options.len();
        let wrong = (places.clone().rev())
            .filter(|place| !is_right(place) && self.chosen(one, *place) > 0)
            .max_by_key(|place| self.chosen(one, *place));
        (places.clone().find(is_right), wrong)
    }

    /// How far the wrong option chosen most lies above the right one, as a
    /// share of those who opened the question: 0 where it does not, or the
    /// question has no one right option.
    fn lead(&self) -> f64 {
        let Some(Options { one, .. }) = &self.options else {
            return 0.0;
        };
        let [right, wrong] = <[_; 2]>::from(self.places(one))
            .map(|place| place.map_or(0, |place| self.chosen(one, place)));
        f64::from(wrong.saturating_sub(right)) / f64::from(self.opened)
    }

    /// Whether its key may be wrong, by the answers
    /// (`specs/platform/results-release` "Key in doubt").
    fn is_key_doubted(&self) -> bool {
        let (right, others) = (self.rest_of_right, self.rest_of_others);
        let did_worse =
            right.count.min(others.count) >= MIN_COMPARED && right.average() < others.average();
        if self.options.is_some() {
            self.lead() > 0.0 && (did_worse || self.right < MIN_COMPARED)
        } else {
            // Whoever is right is given harder questions next by a CAT engine.
            self.right == 0 || (did_worse && !self.is_adaptive)
        }
    }

    /// What is told of it, its key in doubt or not.
    fn told(&self, key_doubted: bool) -> RightAnswers {
        let (key, most_chosen_wrong) = self.named_options();
        RightAnswers {
            number: self.number,
            opened: self.opened,
            right: self.right,
            key_doubted,
            corrected: false,
            question: Some(CountedQuestion {
                item: self.tally.item.clone(),
                version: self.tally.version,
                title: self.tally.title.clone(),
                key,
                most_chosen_wrong,
            }),
        }
    }

    /// The right option and the wrong one chosen most; neither where one of
    /// them has no name.
    fn named_options(&self) -> (Option<CountedOption>, Option<CountedOption>) {
        let Some(Options { one, labels }) = &self.options else {
            return (None, None);
        };
        let named = |place: usize| {
            let label = labels.and_then(|labels| labels.label(place));
            let text = match label {
                Some(_) => None,
                None => Some(one.options[place].option.text.title()?),
            };
            Some(CountedOption {
                label,
                text,
                chosen: self.chosen(one, place),
            })
        };
        let (right, wrong) = self.places(one);
        match (right.and_then(named), wrong.map(named)) {
            (Some(right), None) => (Some(right), None),
            (Some(right), Some(Some(wrong))) => (Some(right), Some(wrong)),
            _ => (None, None),
        }
    }
}

/// How many opened the question that `tallies` are of whose answer is scored.
fn opened(tallies: &[&Tally]) -> u32 {
    tallies.iter().map(|tally| tally.opened).sum()
}

/// Why the answers say nothing of the key of the question that `tallies` are
/// of, whose item stands for `questions`, if its document does not have to say
/// it.
fn unchecked(tallies: &[&Tally], questions: u32) -> Option<UncheckedReason> {
    if questions > 1 {
        Some(UncheckedReason::SeveralQuestions)
    } else if tallies.iter().any(|tally| tally.is_given) {
        Some(UncheckedReason::ScoredElsewhere)
    } else if !(tallies.iter()).all(|tally| tally.maximum.is_some_and(|most| most > 0.0)) {
        Some(UncheckedReason::NoGreatestScore)
    } else {
        (opened(tallies) < MIN_SCORED).then_some(UncheckedReason::FewCandidates)
    }
}

/// The keys of the items that a CAT engine chooses of the test `offered`: an
/// adaptive section holds its items itself.
fn list_adaptive(offered: &ContentDescription) -> BTreeSet<String> {
    let adaptive: BTreeSet<&str> = (offered.adaptive_sections.iter())
        .map(|section| section.identifier.as_str())
        .collect();
    (offered.structure.iter())
        .flat_map(|structure| &structure.parts)
        .flat_map(|part| &part.sections)
        .filter(|section| adaptive.contains(section.identifier.as_str()))
        .flat_map(|section| &section.item_references)
        .map(ToString::to_string)
        .collect()
}

/// What the answers `counting` counted say of the keys
/// (`specs/platform/results-release` "Keys to check" and "Keys that are not
/// checked"): the questions whose keys are in doubt, and [`NAMED`] others, to
/// be named in the place of those that staff find right; and whether a wrong
/// option leads in more than three quarters.
async fn check(client: &Client, counting: &Counting) -> Result<Checked, RequestError> {
    let (test, version) = (&counting.test.0, counting.test.1);
    let (offered, document) = tokio::try_join!(
        client.describe_content_version(test, version),
        client.read_content_version(test, version),
    )?;
    let adaptive = list_adaptive(&offered);
    let questions = offered.questions.unwrap_or_default();
    let numbering = Numbering::of(&document, &questions);
    let tallies: Vec<&Tally> = counting.tallies.values().collect();
    let mut left_out: BTreeMap<UncheckedReason, u32> = BTreeMap::new();
    let mut read = Vec::new();
    for tallies in tallies.chunk_by(|one, other| one.key == other.key) {
        let key = tallies[0].key.as_str();
        let stands_for = questions.get(key);
        let stands_for = stands_for.copied().unwrap_or(1);
        if stands_for == 0 {
            continue;
        }
        if let Some(reason) = unchecked(tallies, stands_for) {
            *left_out.entry(reason).or_default() += stands_for;
        } else if let Some(counted) = Counted::of(tallies, &numbering, adaptive.contains(key)) {
            read.push(counted.with_options(client));
        }
    }
    let mut checked: Vec<Counted<'_>> = stream::iter(read)
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    checked.retain(|counted| {
        let has_wrong =
            (counted.options.as_ref()).is_none_or(|Options { one, .. }| !one.every_option_scores());
        if !has_wrong {
            *left_out
                .entry(UncheckedReason::EveryOptionScores)
                .or_default() += 1;
        }
        has_wrong
    });
    let leads: Vec<bool> = (checked.iter())
        .filter(|counted| counted.options.is_some())
        .map(|counted| counted.lead() > 0.0)
        .collect();
    let leading = leads.iter().filter(|leads| **leads).count();
    let mut checked: Vec<(bool, Counted<'_>)> = checked
        .into_iter()
        .map(|counted| (counted.is_key_doubted(), counted))
        .collect();
    let share = |counted: &Counted<'_>| f64::from(counted.right) / f64::from(counted.opened);
    checked.sort_by(|(is_one_doubted, one), (is_other_doubted, other)| {
        (is_other_doubted.cmp(is_one_doubted))
            .then(other.lead().total_cmp(&one.lead()))
            .then(share(one).total_cmp(&share(other)))
            .then(one.number.cmp(&other.number))
            .then(one.tally.key.cmp(&other.tally.key))
    });
    let doubted = checked.partition_point(|(is_doubted, _)| *is_doubted);
    Ok(Checked {
        to_check: (checked.iter().take(doubted + NAMED))
            .map(|(is_doubted, counted)| counted.told(*is_doubted))
            .collect(),
        unchecked: (left_out.into_iter())
            .map(|(reason, questions)| UncheckedKeys { reason, questions })
            .collect(),
        is_counted: true,
        // In more than half of them one leads in a hard test with right keys too.
        wrong_options_lead: leads.len() >= MIN_OF_KEY && leading * 4 > leads.len() * 3,
    })
}
