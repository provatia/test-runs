//! How often each question of a closed examination whose results staff
//! release was answered right (`specs/platform/results-release` "Counting
//! right answers"), and the three answered right least often, which the count
//! of a release names, so that a key that names the wrong option is found
//! before a candidate reads a score by it.
//!
//! The close and the end of a rescoring make the count due ([`make_due`]). The
//! queue's worker makes it from the results the kernel holds ([`count_due`]),
//! as work of the kind [`Kind::RightAnswers`], and keeps after each request
//! what it has counted, so that a run that ends early, as each does after
//! [`RUN`], is gone on with by the next. What is kept names no candidate. The
//! module owns the table `right_answers`.

use std::collections::{BTreeMap, HashMap};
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

use crate::access::Scope;
use crate::examinations::{self, Examination, ExaminationState, ResultsReleased, entries};
use crate::id::{EntryId, ExaminationId, ItemId};
use crate::kernel::numbering::Numbering;
use crate::kernel::{ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE, Tenant, TenantError};
use crate::queue::{self, Kind};

/// The outcome of an item that holds its score.
const SCORE: &str = "SCORE";

/// How far apart two scores that are the same may lie, as sums of decimal
/// fractions do.
const ROUNDING: f64 = 1e-9;

/// The candidates who opened a question at least for its share to say
/// anything of its key.
const MIN_OPENED: u32 = 30;

/// How many questions are named.
const NAMED: usize = 3;

/// How long a run of the queue goes on asking the kernel for results, so that
/// the other work of the organisation, of which one row is processed at a
/// time, waits no longer for a count of any size. Chosen, not measured.
const RUN: Duration = Duration::from_secs(10);

/// What was counted of a question, over the results that one version of its
/// item scored.
#[derive(Debug, Serialize, Deserialize)]
struct Tally {
    /// Its key in the test.
    key: String,
    /// The item, and the number of the version.
    item: kernel_client::ItemId,
    version: u32,
    /// How many opened it.
    opened: u32,
    /// The greatest score any of them has, and how many have it.
    greatest: f64,
    with_greatest: u32,
    /// How many chose each option, by its identifier.
    chosen: BTreeMap<String, u32>,
}

/// The tallies, by the key of the question and the version of its item.
type Tallies = BTreeMap<(String, u32), Tally>;

/// Adds the answer that `item` of a result records to `tallies`, unless its
/// score rests on one still awaited, or on processing that stopped.
fn add(item: ChosenItem, tallies: &mut Tallies) {
    let is_score = |outcome: &kernel_client::QtiIdentifier| outcome.as_str() == SCORE;
    if item.unsettled_outcomes.iter().any(is_score) {
        return;
    }
    let score = item.outcomes.iter().find(|(outcome, _)| is_score(outcome));
    let score = score.and_then(|(_, value)| value.number()).unwrap_or(0.0);
    let tally = tallies
        .entry((item.key.clone(), item.scored_version))
        .or_insert_with(|| Tally {
            key: item.key,
            item: item.item,
            version: item.scored_version,
            opened: 0,
            greatest: score,
            with_greatest: 0,
            chosen: BTreeMap::new(),
        });
    tally.opened += 1;
    if score > tally.greatest + ROUNDING {
        (tally.greatest, tally.with_greatest) = (score, 1);
    } else if score > tally.greatest - ROUNDING {
        tally.with_greatest += 1;
    }
    for option in item.responses.into_values().filter_map(|choice| choice.0) {
        *tally.chosen.entry(option).or_default() += 1;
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
    /// The candidates who opened it.
    #[schema(minimum = 30)]
    opened: u32,
    /// Those of them who answered it right, which is with the greatest score
    /// it gives.
    #[schema(minimum = 0)]
    right: u32,
    /// The question, for a request with `content:read` as well.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    question: Option<CountedQuestion>,
}

impl RightAnswers {
    /// What is told of it to who reads no content, which is nothing where it
    /// has no number, since its title alone names it.
    pub(super) fn without_question(self) -> Option<Self> {
        self.number?;
        Some(Self {
            question: None,
            ..self
        })
    }

    /// Whether it names the right option.
    pub(super) fn names_key(&self) -> bool {
        self.question
            .as_ref()
            .is_some_and(|question| question.key.is_some())
    }
}

/// Makes the count of `examination`, of the organisation `transaction` acts
/// for, due now, where it is closed and staff release its results, and
/// forgets what was counted before.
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
         WHERE examination_id = $1 AND state = 'closed' AND results_released = 'by_staff'
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET due_at = excluded.due_at, counted_to = NULL, counted = '[]',
                       least_right = '[]'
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
/// `transaction` acts for, are being counted, and may name questions before a
/// release: none is named of fewer candidates than [`MIN_OPENED`], or once
/// every result is released. `None` before its close, where its results are
/// not released by staff, and where the scopes `held` do not read them.
pub(crate) async fn load_counting(
    transaction: &mut PgConnection,
    held: &[Scope],
    examination: &Examination,
) -> Result<Option<bool>, sqlx::Error> {
    if examination.state != ExaminationState::Closed
        || examination.settings.results_released != ResultsReleased::ByStaff
        || !held.contains(&Scope::ResultsRead)
    {
        return Ok(None);
    }
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM right_answers
                        WHERE examination_id = $1 AND due_at IS NOT NULL)
            AND (SELECT count(*) >= $2 AND bool_or(released_at IS NULL) FROM entries
                 WHERE examination_id = $1 AND attempt_id IS NOT NULL AND state <> 'withdrawn')",
    )
    .bind(examination.id)
    .bind(i64::from(MIN_OPENED))
    .fetch_one(transaction)
    .await
    .map(Some)
}

/// The questions of `examination`, of the organisation `transaction` acts
/// for, answered right least often, the least first; none until they are
/// counted.
pub(super) async fn list_least_right(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<RightAnswers>, sqlx::Error> {
    let kept: Option<Stored<Vec<RightAnswers>>> =
        sqlx::query_scalar("SELECT least_right FROM right_answers WHERE examination_id = $1")
            .bind(examination)
            .fetch_optional(transaction)
            .await?;
    Ok(kept.map_or_else(Vec::new, |kept| kept.0))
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
                "SELECT examination_id FROM right_answers WHERE due_at IS NOT NULL ORDER BY due_at",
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
    /// When it was made due, by which its row is found while no other count
    /// has taken its place.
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
/// ends it. While an attempt is open it waits, since the kernel is still to
/// say that it is completed.
async fn count(
    tenant: &Tenant,
    &(examination, until): &(ExaminationId, Instant),
) -> Result<(), TenantError> {
    let started = tenant.read(async |transaction| load(transaction, examination).await);
    let Some(mut counting) = started.await? else {
        return Ok(());
    };
    let client = tenant.client().await?;
    loop {
        if Instant::now() >= until {
            return Ok(());
        }
        let counted_to = counting.counted_to;
        let next = tenant
            .read(async |transaction| list_attempts(transaction, examination, counted_to).await);
        let (entries, attempts): (Vec<EntryId>, Vec<AttemptId>) = next.await?.into_iter().unzip();
        let Some(last) = entries.last() else {
            break;
        };
        add_results(client, &counting.delivery, &attempts, &mut counting.tallies).await?;
        counting.counted_to = *last;
        if !update_counted(tenant, examination, &counting).await? {
            return Ok(());
        }
    }
    let least_right = least_right(client, &counting).await?;
    let mut transaction = tenant.begin().await?;
    sqlx::query(
        "UPDATE right_answers
         SET due_at = NULL, counted_to = NULL, counted = '[]', least_right = $3
         WHERE examination_id = $1 AND due_at = $2",
    )
    .bind(examination)
    .bind(counting.due_at)
    .bind(Stored(least_right))
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// The count of `examination`, of the organisation `transaction` acts for,
/// that is due, or `None` when none is, or an attempt is open.
async fn load(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Counting>, sqlx::Error> {
    if entries::load_open_attempt(transaction, examination).await? {
        return Ok(None);
    }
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
/// names, each with the last of its attempts that is completed and whose
/// result is not cancelled.
async fn list_attempts(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    counted_to: EntryId,
) -> Result<Vec<(EntryId, AttemptId)>, sqlx::Error> {
    let rows: Vec<(EntryId, String)> = sqlx::query_as(
        "SELECT entry.entry_id, last.attempt_id
         FROM entries AS entry CROSS JOIN LATERAL (
             SELECT attempt.attempt_id FROM entry_attempts AS attempt
             WHERE attempt.entry_id = entry.entry_id AND attempt.completed_at IS NOT NULL
               AND attempt.chosen IS DISTINCT FROM 'cancelled'
             ORDER BY attempt.started_at DESC LIMIT 1) AS last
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
        let page = client.list_result_choices(delivery, &query).await?;
        for result in page.data {
            let annulled = &result.annulled_items;
            let items = result.items.into_iter();
            for item in items.filter(|item| !annulled.contains(&item.item)) {
                add(item, tallies);
            }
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

/// A question whose right answers were counted, over every version of its
/// item that scored one.
struct Counted<'a> {
    /// Its number in the test, if it has one.
    number: Option<u32>,
    /// The last of those versions.
    tally: &'a Tally,
    /// The title of its item.
    title: String,
    opened: u32,
    right: u32,
    chosen: HashMap<&'a str, u32>,
}

/// The questions `counting` counted that were answered right least often, the
/// least first (`specs/platform/results-release` "Questions without a right
/// answer").
async fn least_right(
    client: &Client,
    counting: &Counting,
) -> Result<Vec<RightAnswers>, RequestError> {
    let tallies: Vec<&Tally> = counting.tallies.values().collect();
    let opened = |tallies: &[&Tally]| tallies.iter().map(|tally| tally.opened).sum::<u32>();
    let opened_enough: Vec<&[&Tally]> = tallies
        .chunk_by(|one, other| one.key == other.key)
        .filter(|tallies| opened(tallies) >= MIN_OPENED)
        .collect();
    if opened_enough.is_empty() {
        return Ok(Vec::new());
    }
    let (test, version) = (&counting.test.0, counting.test.1);
    let (offered, document) = tokio::try_join!(
        client.describe_content_version(test, version),
        client.read_content_version(test, version),
    )?;
    let document = document.unwrap_or_default();
    let questions = offered.questions.unwrap_or_default();
    let numbering = Numbering::of(&String::from_utf8_lossy(&document), &questions);
    let asked: Vec<_> = opened_enough
        .iter()
        .flat_map(|tallies| tallies.iter().map(|tally| describe(client, tally)))
        .collect();
    let described: HashMap<(&str, u32), ContentDescription> = stream::iter(asked)
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    let mut counted: Vec<Counted<'_>> = opened_enough
        .into_iter()
        .filter_map(|tallies| {
            let tally = *tallies.last()?;
            let stands_for = questions.get(tally.key.as_str());
            if stands_for.is_some_and(|questions| *questions != 1) {
                return None;
            }
            let mut right = 0;
            let mut chosen: HashMap<&str, u32> = HashMap::new();
            for tally in tallies {
                let greatest = greatest_score(&described[&(tally.key.as_str(), tally.version)])?;
                if tally.greatest > greatest - ROUNDING {
                    right += tally.with_greatest;
                }
                for (option, count) in &tally.chosen {
                    *chosen.entry(option).or_default() += count;
                }
            }
            Some(Counted {
                number: numbering.get(&tally.key),
                title: described[&(tally.key.as_str(), tally.version)]
                    .title
                    .clone(),
                tally,
                opened: opened(tallies),
                right,
                chosen,
            })
        })
        .collect();
    counted.sort_by(|one, other| {
        let of_all = |right: u32, opened: u32| u64::from(right) * u64::from(opened);
        of_all(one.right, other.opened)
            .cmp(&of_all(other.right, one.opened))
            .then(one.number.cmp(&other.number))
    });
    let mut least = Vec::with_capacity(NAMED);
    for counted in counted {
        if least.len() == NAMED {
            break;
        }
        least.extend(named(client, &counted).await?);
    }
    Ok(least)
}

/// The item version that scored what `tally` counts, as the kernel describes
/// it, by the key of the question and the number of the version.
async fn describe<'a>(
    client: &Client,
    tally: &'a Tally,
) -> Result<((&'a str, u32), ContentDescription), RequestError> {
    let Tally {
        key, item, version, ..
    } = tally;
    let described = client.describe_content_version(item, *version).await?;
    Ok(((key.as_str(), *version), described))
}

/// The greatest score that the item version `described` gives by itself, if
/// it declares one above 0, which a wrong answer reaches too, and nobody gives
/// an outcome that may be a part of it.
fn greatest_score(described: &ContentDescription) -> Option<f64> {
    let is_given = (described.outcomes.iter()).any(|outcome| outcome.external_scored.is_some());
    let greatest = described.outcome(SCORE)?.maximum?;
    (greatest > 0.0 && !is_given).then_some(greatest)
}

/// What was counted of a question as the count of a release names it, with
/// its options as its document, read with `client`, holds them; `None` where
/// each of them has points of its own.
async fn named(
    client: &Client,
    counted: &Counted<'_>,
) -> Result<Option<RightAnswers>, RequestError> {
    let Tally { item, version, .. } = counted.tally;
    let document = client.read_content_version(item, *version).await?;
    let read = document.and_then(|document| {
        let (question, is_shuffled) = Question::read_only(&String::from_utf8_lossy(&document))?;
        let labels = question.asked.look.labels.filter(|_| !is_shuffled);
        match question.answers {
            Answers::OneAnswer(one) => Some((one, labels)),
            _ => None,
        }
    });
    if read
        .as_ref()
        .is_some_and(|(one, _)| one.options_have_points())
    {
        return Ok(None);
    }
    let (key, most_chosen_wrong) = read.map_or((None, None), |(one, labels)| {
        options(&one, labels, &counted.chosen)
    });
    Ok(Some(RightAnswers {
        number: counted.number,
        opened: counted.opened,
        right: counted.right,
        question: Some(CountedQuestion {
            item: item.clone(),
            title: counted.title.clone(),
            key,
            most_chosen_wrong,
        }),
    }))
}

/// The right option of `one`, before whose options `labels` stand where every
/// candidate saw the same, and the wrong one chosen most by `chosen`, the
/// first of several; neither where one of them has no name.
fn options(
    one: &OneAnswer,
    labels: Option<OptionLabels>,
    chosen: &HashMap<&str, u32>,
) -> (Option<CountedOption>, Option<CountedOption>) {
    let count = |place: usize| {
        let id = one.options[place].option.id.as_str();
        chosen.get(id).copied().unwrap_or_default()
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
            chosen: count(place),
        })
    };
    let is_right = |place: &usize| one.options[*place].option.id == one.right;
    let places = 0..one.options.len();
    let right = places.clone().find(is_right).and_then(named);
    let wrong = places
        .rev()
        .filter(|place| !is_right(place) && count(*place) > 0)
        .max_by_key(|place| count(*place));
    match (right, wrong.map(named)) {
        (Some(right), None) => (Some(right), None),
        (Some(right), Some(Some(wrong))) => (Some(right), Some(wrong)),
        _ => (None, None),
    }
}
