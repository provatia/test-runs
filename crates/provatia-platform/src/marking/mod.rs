//! Marking: a marker, a staff member or a platform credential with
//! `marks:write`, takes the next response of an item, chosen at random among
//! those that await a mark from them, which reserves it to them for 30
//! minutes, and returns it, or records a mark, which gives it its scores or
//! leaves it to another marker or to adjudication. The module owns the table
//! `responses`, and its submodules `marks` and `corrections` the tables of
//! their names, and `markers` that of who marks an examination, whose row holds
//! its marking settings.

pub(crate) mod comparison;
pub(crate) mod corrected_ranges;
pub mod corrections;
pub(crate) mod markers;
pub mod marks;
pub mod outcome_values;
pub(crate) mod progress;
pub(crate) mod settings;
pub mod settlements;
pub(crate) mod taking;

use std::collections::{HashMap, HashSet};
use std::num::TryFromIntError;
use std::slice;
use std::time::Duration;

use provatia_api::PageRequest;
use provatia_kernel_client::{
    AttemptId, AttemptResult, ContentDescription, RequestError, ScoredItem,
};
use reqwest::StatusCode;
use serde::de::Error;
use serde_json::{Value, json};
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, Row};
use time::OffsetDateTime;

use self::markers::may_mark;
use self::marks::{Mark, changeable};
use self::outcome_values::{OutcomeRanges, ranges_of};
use self::settings::MarkingSettings;
use crate::examinations;
use crate::examinations::entries::given_scores::LEFT_TO_THE_REQUEST;
use crate::examinations::entries::unreleased;
use crate::id::{EntryId, ExaminationId, OrganizationId, ResponseToMarkId};
use crate::queue::{self, Kind};
use crate::records::event_type::EventType;
use crate::records::{Event, StaffActor};

/// How long a taken response stays reserved to its marker.
pub(crate) const RESERVATION: Duration = Duration::from_mins(30);
/// The characters a mark's comment holds at most.
pub(crate) const MAX_COMMENT_CHARACTERS: usize = 2_000;

provatia_api::named_values! {
    /// Where a response to mark stands (`specs/platform/marking` "Marking
    /// progress").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ResponseState("a state of a response to mark", "Where a response to mark stands.") {
        /// No mark of it counts: nobody has marked it, or a rescoring has given
        /// an outcome another range than its marks were given in.
        AwaitingFirst = "awaiting_first",
        /// One of two markers has marked it.
        AwaitingSecond = "awaiting_second",
        /// Its two marks give an outcome no score: they differ by more than
        /// the tolerance, or their mean is no whole number where its type is
        /// `integer`.
        AwaitingAdjudication = "awaiting_adjudication",
        /// Its marks, or a correction, give its scores, which the kernel does
        /// not hold yet.
        Settling = "settling",
        /// The kernel holds its scores.
        Settled = "settled",
    }
}

impl ResponseState {
    /// What a response awaits that has `marks` marks, which give it no score.
    pub(crate) const fn awaiting(marks: usize) -> Self {
        match marks {
            0 => Self::AwaitingFirst,
            1 => Self::AwaitingSecond,
            _ => Self::AwaitingAdjudication,
        }
    }
}

/// What a marker takes a response for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakenFor {
    /// The first or the second mark.
    Mark,
    /// The adjudication of two marks no resolution settles.
    Adjudication,
}

impl TakenFor {
    /// The states whose responses are taken for it.
    const fn states(self) -> &'static [ResponseState] {
        match self {
            Self::Mark => &[ResponseState::AwaitingFirst, ResponseState::AwaitingSecond],
            Self::Adjudication => &[ResponseState::AwaitingAdjudication],
        }
    }
}

/// A response to mark as the assessment platform holds it: what the kernel
/// reads it by, which the marker is never shown.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct HeldResponse {
    /// The response's identifier, the only one the marker is shown.
    #[sqlx(rename = "response_id")]
    pub(crate) id: ResponseToMarkId,
    /// Its examination.
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    /// The entry whose attempt it is of.
    #[sqlx(rename = "entry_id")]
    pub(crate) entry: EntryId,
    /// The attempt whose result holds it.
    #[sqlx(rename = "attempt_id", try_from = "String")]
    pub(crate) attempt: AttemptId,
    /// The item's key, as the result names it.
    #[sqlx(rename = "item_key")]
    pub(crate) key: String,
    /// The item's title.
    #[sqlx(rename = "item_title")]
    pub(crate) title: String,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    #[sqlx(rename = "item_number", try_from = "HeldNumber")]
    pub(crate) number: Option<u32>,
    /// The outcomes to mark.
    pub(crate) outcomes: Vec<String>,
    /// Where it stands.
    pub(crate) state: ResponseState,
    /// The marker it is reserved to, and since when, if any.
    #[sqlx(flatten, try_from = "Reservation")]
    pub reservation: Option<(StaffActor, OffsetDateTime)>,
    /// Whether that marker is told that the candidate may read their comment.
    pub(crate) comment_shown: bool,
    /// The range of each outcome that that marker was shown last.
    #[sqlx(json(nullable))]
    pub(crate) shown_ranges: Option<OutcomeRanges>,
    /// From when on the queue sends the kernel its scores, while it is
    /// settling, which is another each time it is.
    pub(crate) scores_due_at: Option<OffsetDateTime>,
    /// Whether the kernel holds scores of it.
    pub(crate) scored: bool,
}

/// The number of an item, or none, as an `integer` holds it.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct HeldNumber(Option<i32>);

impl TryFrom<HeldNumber> for Option<u32> {
    type Error = TryFromIntError;

    fn try_from(HeldNumber(held): HeldNumber) -> Result<Self, Self::Error> {
        held.map(u32::try_from).transpose()
    }
}

/// The marker a response is reserved to, and since when, if any.
struct Reservation(Option<(StaffActor, OffsetDateTime)>);

impl FromRow<'_, PgRow> for Reservation {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let since: Option<OffsetDateTime> = row.try_get("reserved_at")?;
        let reserved = since.map(|since| Ok((StaffActor::from_row(row)?, since)));
        reserved.transpose().map(Self)
    }
}

impl From<Reservation> for Option<(StaffActor, OffsetDateTime)> {
    fn from(Reservation(reserved): Reservation) -> Self {
        reserved
    }
}

/// The condition that the result which the response named `response` adds to is
/// given up: its candidate cancelled it, or its entry is withdrawn.
macro_rules! given_up {
    () => {
        "(EXISTS (SELECT FROM entry_attempts AS attempt
                  WHERE attempt.attempt_id = response.attempt_id AND attempt.chosen = 'cancelled')
          OR EXISTS (SELECT FROM entries AS entry
                     WHERE entry.entry_id = response.entry_id AND entry.state = 'withdrawn'))"
    };
}
pub(crate) use given_up;

/// The columns of a [`HeldResponse`].
macro_rules! response_columns {
    () => {
        "response_id, examination_id, entry_id, attempt_id, item_key, item_title,
         item_number, outcomes, state, reserved_by AS actor,
         reserved_by_id AS actor_id, reserved_at, comment_shown, shown_ranges, scores_due_at,
         scored"
    };
}

impl HeldResponse {
    /// Whether `marker` took the response, and no other marker has since,
    /// though the 30 minutes may have passed.
    pub(crate) fn is_reserved_to(&self, marker: StaffActor) -> bool {
        self.reservation.is_some_and(|(by, _)| by == marker)
    }

    /// The event of the type `kind` that the response records when it
    /// becomes `state`.
    pub(crate) fn event(&self, kind: EventType, state: ResponseState) -> Event {
        Event {
            kind,
            resource: self.id.to_string(),
            state: json!({ "examination": self.examination, "state": state }),
        }
    }

    /// The event that the response awaits adjudication, when it becomes
    /// `state` and that is what it awaits.
    pub(crate) fn sent_to_adjudication(&self, state: ResponseState) -> Option<Event> {
        (state == ResponseState::AwaitingAdjudication)
            .then(|| self.event(EventType::ResponseAwaitingAdjudication, state))
    }
}

/// Reserves to `marker` a response of the item `key` of `examination`,
/// taken for `taken_for`: the one reserved to `marker` already, so that a
/// marker who takes again after a failure receives it, for what is left of
/// [`RESERVATION`] or, once that is over, for all of it again; or else one
/// chosen at random among those that await it, that are reserved to no one,
/// were taken more than [`RESERVATION`] ago, or were taken by who marks the
/// examination no more, and that `marker` has not marked, one that `marker`
/// has returned only when there is no other; `None` when no response awaits
/// `marker`. Two markers who take at once receive two responses.
///
/// Whether the candidate may read the marker's comment is what the
/// examination states as the response passes to `marker`, who is told nothing
/// else while they hold it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_reservation(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    key: &str,
    marker: StaffActor,
    taken_for: TakenFor,
) -> Result<Option<HeldResponse>, sqlx::Error> {
    sqlx::query_as(concat!(
        "UPDATE responses
         SET reserved_by = $3, reserved_by_id = $4,
             reserved_at = CASE
               WHEN reserved_by = $3 AND reserved_by_id = $4
               AND reserved_at > now() - make_interval(secs => $5)
               THEN reserved_at ELSE now()
             END,
             comment_shown = CASE
               WHEN reserved_by = $3 AND reserved_by_id = $4 THEN comment_shown
               ELSE (SELECT marker_comments_shown FROM examinations WHERE examination_id = $1)
             END,
             shown_ranges = CASE
               WHEN reserved_by = $3 AND reserved_by_id = $4 THEN shown_ranges
             END
         WHERE response_id = (
             SELECT response.response_id FROM responses AS response
             WHERE response.examination_id = $1 AND response.item_key = $2
               AND response.state = ANY($6) AND NOT ",
        given_up!(),
        " AND (response.reserved_at IS NULL
                    OR (response.reserved_by = $3 AND response.reserved_by_id = $4)
                    OR response.reserved_at <= now() - make_interval(secs => $5)
                    OR NOT ",
        may_mark!("$1", "response.reserved_by_id"),
        ")
               AND NOT EXISTS (SELECT FROM marks AS mark
                               WHERE mark.response_id = response.response_id
                                 AND mark.marked_by = $3 AND mark.marked_by_id = $4
                                 AND mark.counts)
             ORDER BY (response.reserved_by = $3 AND response.reserved_by_id = $4)
                        IS TRUE DESC,
                      $4 = ANY(response.returned_by),
                      random()
             LIMIT 1
             FOR UPDATE SKIP LOCKED)
         RETURNING ",
        response_columns!()
    ))
    .bind(examination)
    .bind(key)
    .bind(marker.kind())
    .bind(marker.uuid())
    .bind(RESERVATION.as_secs_f64())
    .bind(taken_for.states())
    .fetch_optional(transaction)
    .await
}

/// The response `response`, of the organisation `transaction` acts for.
pub(crate) async fn load(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<HeldResponse>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE response_id = $1"
    ))
    .bind(response)
    .fetch_optional(transaction)
    .await
}

/// The item of the key `key` in `result`, of the attempt of a response to it.
///
/// # Errors
///
/// A result without the item, which no revision of it takes away, is
/// malformed.
pub(crate) fn item_of<'a>(
    result: &'a AttemptResult<Vec<ScoredItem>>,
    key: &str,
) -> Result<&'a ScoredItem, RequestError> {
    let mut items = result.items.iter();
    items
        .find(|item| item.key == key)
        .ok_or_else(|| RequestError::MalformedBody {
            status: StatusCode::OK,
            error: Error::custom(format!("the result holds no item {key}")),
        })
}

/// The response `response`, of the organisation `transaction` acts for,
/// locked until the transaction ends.
pub(crate) async fn lock(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<HeldResponse>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE response_id = $1 FOR UPDATE"
    ))
    .bind(response)
    .fetch_optional(transaction)
    .await
}

/// The responses to mark of the result of `attempt`, of the organisation
/// `transaction` acts for.
pub(crate) async fn list_by_attempt(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
) -> Result<Vec<HeldResponse>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE attempt_id = $1"
    ))
    .bind(attempt.as_str())
    .fetch_all(transaction)
    .await
}

/// The attempts of the examination `examination`, of the organisation
/// `transaction` acts for, of which a response to mark is not settled and whose
/// result is not given up, in order of identifier, `limit` of them at most when
/// given.
pub(crate) async fn list_attempts_awaiting_marks(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    limit: Option<i64>,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let attempts: Vec<String> = sqlx::query_scalar(concat!(
        "SELECT DISTINCT response.attempt_id FROM responses AS response
         WHERE response.examination_id = $1 AND response.state <> 'settled' AND NOT ",
        given_up!(),
        " ORDER BY response.attempt_id LIMIT $2"
    ))
    .bind(examination)
    .bind(limit)
    .fetch_all(transaction)
    .await?;
    Ok(attempts.into_iter().map(AttemptId::from).collect())
}

/// A response to mark, with what it takes to tell whether a rescoring changes
/// which of its marks count.
#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Rescorable {
    attempt_id: String,
    item_key: String,
    outcomes: Vec<String>,
    state: ResponseState,
    /// The ranges that each of its marks was given in, but those that another
    /// took the place of.
    #[sqlx(json)]
    given_in: Vec<OutcomeRanges>,
    /// The ranges that those of them wait for which do not count.
    #[sqlx(json)]
    waiting_for: Vec<OutcomeRanges>,
}

/// A response to mark whose item a rescoring has scored anew.
#[derive(Debug)]
pub(crate) struct RescoredResponse {
    /// The attempt whose result holds the item.
    pub(crate) attempt: AttemptId,
    /// The item's key, as the result names it.
    pub(crate) key: String,
    /// The range of each of its outcomes in the version that scores it.
    pub(crate) ranges: OutcomeRanges,
    /// Whether the kernel awaits a score of one of its outcomes.
    pub(crate) is_awaited: bool,
    /// Whether the kernel holds no score of it.
    pub(crate) is_let_go: bool,
}

impl RescoredResponse {
    /// The response `held`, of which the version that gives its outcomes
    /// `ranges` scores `item`.
    fn new(held: &HeldResponse, item: &ScoredItem, ranges: OutcomeRanges) -> Self {
        let (attempt, key) = (held.attempt.clone(), held.key.clone());
        Self {
            attempt,
            key,
            ranges,
            is_awaited: awaits(item, &held.outcomes),
            is_let_go: awaits_all(item, &held.outcomes),
        }
    }
}

impl Rescorable {
    /// What a rescoring has made of the response, where `item`, of the result
    /// of its attempt, which a rescoring revised last where `is_rescoring`, is
    /// its item, scored by the version that `described` describes: `None`
    /// where this has the same marks count and the kernel keep every score.
    pub(crate) fn rescored_in(
        &self,
        item: &ScoredItem,
        described: &ContentDescription,
        is_rescoring: bool,
    ) -> Option<RescoredResponse> {
        let ranges = ranges_of(described, &self.outcomes);
        let is_awaited = awaits(item, &self.outcomes);
        let may_be_let_go = match self.state {
            ResponseState::Settled => true,
            // Its scores are on their way, or were let go as they arrived.
            ResponseState::Settling => {
                is_rescoring || item.scored_version != item.delivered_version
            }
            _ => false,
        };
        let waiting = self.given_in.iter().filter(|given| **given != ranges);
        let is_changed = waiting.count() != self.waiting_for.len()
            || self.waiting_for.iter().any(|awaited| *awaited != ranges);
        (is_changed || may_be_let_go && is_awaited).then(|| RescoredResponse {
            attempt: AttemptId::from(self.attempt_id.clone()),
            key: self.item_key.clone(),
            ranges,
            is_awaited,
            is_let_go: awaits_all(item, &self.outcomes),
        })
    }

    /// Whether the response is to the item of the key `key`.
    pub(crate) fn is_to(&self, key: &str) -> bool {
        self.item_key == key
    }
}

/// Whether `item` awaits a score of one of `outcomes`, those that its response
/// is marked in.
fn awaits(item: &ScoredItem, outcomes: &[String]) -> bool {
    let mut awaited = item.awaiting_scores.iter();
    awaited.any(|awaited| outcomes.iter().any(|outcome| outcome == awaited.as_str()))
}

/// Whether `item` holds a score of none of `outcomes`.
fn awaits_all(item: &ScoredItem, outcomes: &[String]) -> bool {
    let mut outcomes = outcomes.iter();
    outcomes.all(|outcome| awaits(item, slice::from_ref(outcome)))
}

/// The responses to mark of each of `attempts`, of the organisation
/// `transaction` acts for, that have been given a mark.
pub(crate) async fn list_rescorable(
    transaction: &mut PgConnection,
    attempts: &[AttemptId],
) -> Result<HashMap<AttemptId, Vec<Rescorable>>, sqlx::Error> {
    let mut rescorable: HashMap<AttemptId, Vec<Rescorable>> = HashMap::new();
    if attempts.is_empty() {
        return Ok(rescorable);
    }
    let attempts: Vec<&str> = attempts.iter().map(AttemptId::as_str).collect();
    let responses: Vec<Rescorable> = sqlx::query_as(
        "SELECT attempt_id, item_key, outcomes, state, jsonb_agg(outcome_ranges) AS given_in,
                coalesce(jsonb_agg(other_ranges) FILTER (WHERE other_ranges IS NOT NULL), '[]')
                    AS waiting_for
         FROM responses JOIN marks USING (organization_id, response_id)
         WHERE attempt_id = ANY($1) AND replaced_at IS NULL
         GROUP BY organization_id, response_id",
    )
    .bind(&attempts)
    .fetch_all(transaction)
    .await?;
    for response in responses {
        let attempt = AttemptId::from(response.attempt_id.clone());
        rescorable.entry(attempt).or_default().push(response);
    }
    Ok(rescorable)
}

/// How many responses to mark of an item of an examination stand in one
/// state.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct CountedResponses {
    /// The examination.
    #[sqlx(rename = "examination_id")]
    pub(crate) examination: ExaminationId,
    /// The item's key, as the results name it.
    #[sqlx(rename = "item_key")]
    pub(crate) key: String,
    /// The item's title.
    #[sqlx(rename = "item_title")]
    pub(crate) title: String,
    /// The item's number in the test, if it has one.
    #[sqlx(rename = "item_number", try_from = "HeldNumber")]
    pub(crate) number: Option<u32>,
    /// Where they stand.
    pub(crate) state: ResponseState,
    /// Whether they await another marker than the one who asks, who has
    /// marked them.
    pub(crate) awaits_another: bool,
    /// How many they are.
    pub(crate) count: i64,
}

/// The condition that a response named `response` lacks a mark or an
/// adjudication, put so that the index of those not settled serves it.
macro_rules! lacks_mark {
    () => {
        "(response.state <> 'settled' AND response.state <> 'settling')"
    };
}
pub(crate) use lacks_mark;

/// The condition that a response named `response` awaits a mark or an
/// adjudication: it lacks one, and its result is not given up.
macro_rules! awaits_mark {
    () => {
        concat!(
            "(",
            crate::marking::lacks_mark!(),
            " AND NOT ",
            crate::marking::given_up!(),
            ")"
        )
    };
}
pub(crate) use awaits_mark;

/// The condition that a response named `response` is reopened: it is not
/// settled, though the kernel holds scores of it, those given before a mark of
/// it was changed (design decision "A response may await adjudication again
/// after it was settled"), or before a correction that is on its way, or that
/// of one outcome while a rescoring has let go that of another.
macro_rules! reopened {
    () => {
        "(response.scored AND response.state <> 'settled')"
    };
}
pub(crate) use reopened;

/// The condition that a response named `response` lacks a mark and that the
/// marker whose identifier is `$marker` has marked it, so that it awaits
/// another's. An `EXISTS` could be planned as a reading of every mark of the
/// organisation, which a subquery of one row cannot.
macro_rules! awaits_another {
    ($marker:literal) => {
        concat!(
            "(",
            crate::marking::lacks_mark!(),
            " AND (SELECT true FROM marks AS mark
                   WHERE mark.response_id = response.response_id AND mark.counts
                     AND mark.marked_by_id = ",
            $marker,
            ") IS NOT NULL)"
        )
    };
}
pub(crate) use awaits_another;

/// The examinations, each once as a row of `response`, of which a response
/// awaits a mark or an adjudication that the marker whose identifier is
/// `$marker` may give, with the condition that ends the statement's `FROM`:
/// whether they mark an examination is asked once for each.
macro_rules! examinations_to_mark {
    ($marker:literal) => {
        concat!(
            "(SELECT DISTINCT response.examination_id FROM responses AS response WHERE ",
            crate::marking::awaits_mark!(),
            " AND NOT ",
            crate::marking::awaits_another!($marker),
            ") AS response WHERE ",
            crate::marking::markers::may_mark!("response.examination_id", $marker)
        )
    };
}
pub(crate) use examinations_to_mark;

/// The examinations of the organisation `transaction` acts for of which a
/// response awaits a mark or an adjudication that `marker` may give, in order
/// of identifier: those of `page` and the first of the next.
pub(crate) async fn list_examinations_to_mark(
    transaction: &mut PgConnection,
    marker: StaffActor,
    page: PageRequest,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT response.examination_id FROM ",
        examinations_to_mark!("$1"),
        " AND ($2::uuid IS NULL OR response.examination_id > $2)
         ORDER BY response.examination_id LIMIT $3",
    ))
    .bind(marker.uuid())
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await
}

/// The examinations of the organisation `transaction` acts for in which
/// `marker` may still change a mark and of which no response awaits one that
/// they may give, the newest first: those of `page` and the first of the next.
/// One without a result to release, where every mark stands, is passed over
/// before a mark of it is read.
pub(crate) async fn list_examinations_marked(
    transaction: &mut PgConnection,
    marker: StaffActor,
    page: PageRequest,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT listed.examination_id FROM examinations AS listed
         WHERE ($3::uuid IS NULL OR listed.examination_id < $3)
           AND (SELECT true FROM entries
                WHERE entries.examination_id = listed.examination_id AND ",
        unreleased!(),
        " LIMIT 1) IS NOT NULL
           AND (SELECT true FROM ",
        changeable!("listed.examination_id", "$1", "$2"),
        " LIMIT 1) IS NOT NULL
           AND ",
        may_mark!("listed.examination_id", "$2"),
        " AND (SELECT true FROM responses AS response
               WHERE response.examination_id = listed.examination_id AND ",
        awaits_mark!(),
        " AND NOT ",
        awaits_another!("$2"),
        " LIMIT 1) IS NULL
         ORDER BY listed.examination_id DESC LIMIT $4",
    ))
    .bind(marker.kind())
    .bind(marker.uuid())
    .bind(page.after())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await
}

/// How many responses of each of `examinations`, of the organisation
/// `transaction` acts for, await a mark or an adjudication, of `marker` where
/// one is given; an examination of none is left out.
pub(crate) async fn count_awaiting(
    transaction: &mut PgConnection,
    marker: Option<StaffActor>,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, i64>, sqlx::Error> {
    let rows: Vec<(ExaminationId, i64)> = sqlx::query_as(concat!(
        "SELECT response.examination_id, count(*)
         FROM unnest($1::uuid[]) AS listed (examination_id)
         JOIN responses AS response USING (examination_id)
         WHERE ",
        awaits_mark!(),
        " AND ($2::uuid IS NULL OR ",
        may_mark!("listed.examination_id", "$2"),
        ") AND ($2::uuid IS NULL OR NOT ",
        awaits_another!("$2"),
        ") GROUP BY response.examination_id",
    ))
    .bind(examinations)
    .bind(marker.map(StaffActor::uuid))
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The responses to mark of each of `examinations`, of the organisation
/// `transaction` acts for, but those that lack a mark and whose result is given
/// up, counted by examination, item, state, and whether they await another
/// marker than `marker`.
pub(crate) async fn list_counts(
    transaction: &mut PgConnection,
    marker: StaffActor,
    examinations: &[ExaminationId],
) -> Result<Vec<CountedResponses>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT examination_id, item_key, min(item_title) AS item_title,
                min(item_number) AS item_number, state, awaits_another, count(*)
         FROM responses AS response
         CROSS JOIN LATERAL (SELECT ",
        awaits_another!("$1"),
        ") AS of_marker (awaits_another)
         WHERE examination_id = ANY($2) AND NOT (",
        lacks_mark!(),
        " AND ",
        given_up!(),
        ") GROUP BY examination_id, item_key, state, awaits_another",
    ))
    .bind(marker.uuid())
    .bind(examinations)
    .fetch_all(transaction)
    .await
}

/// Holds `ranges` as what `marker`, to whom `response` is reserved, was shown
/// of its outcomes last.
pub(crate) async fn update_shown_ranges(
    transaction: &mut PgConnection,
    (response, marker): (ResponseToMarkId, StaffActor),
    ranges: &OutcomeRanges,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE responses SET shown_ranges = $4
         WHERE response_id = $1 AND reserved_by = $2 AND reserved_by_id = $3",
    )
    .bind(response)
    .bind(marker.kind())
    .bind(marker.uuid())
    .bind(Json(ranges))
    .execute(transaction)
    .await?;
    Ok(())
}

/// Ends the reservation of `response` to `marker`, who returns it, and
/// whether it was reserved to them.
pub(crate) async fn delete_reservation(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query(
        "UPDATE responses
         SET reserved_by = NULL, reserved_by_id = NULL, reserved_at = NULL,
             returned_by = array_append(array_remove(returned_by, $3), $3)
         WHERE response_id = $1 AND reserved_by = $2 AND reserved_by_id = $3",
    )
    .bind(response)
    .bind(marker.kind())
    .bind(marker.uuid())
    .execute(transaction)
    .await?;
    Ok(ended.rows_affected() == 1)
}

/// Gives the response `response` the state `state`, which ends its
/// reservation. The kernel holds scores of one from when it is settled on
/// ([`update_rescored`]). The queue sends the kernel the scores of one that is
/// settling once the request that made it so has had time to.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_state(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    state: ResponseState,
) -> Result<(), sqlx::Error> {
    update_states(transaction, &[(response, state)], LEFT_TO_THE_REQUEST).await
}

/// Gives each of `changes`, a response, the state beside it, as
/// [`update_state`] does. The queue sends the scores of those that are settling
/// once `left` is over.
async fn update_states(
    transaction: &mut PgConnection,
    changes: &[(ResponseToMarkId, ResponseState)],
    left: Duration,
) -> Result<(), sqlx::Error> {
    if changes.is_empty() {
        return Ok(());
    }
    let (responses, states): (Vec<ResponseToMarkId>, Vec<&str>) = (changes
        .iter()
        .map(|(response, state)| (*response, state.name())))
    .unzip();
    sqlx::query(
        "UPDATE responses
         SET state = given.state,
             scores_due_at = CASE given.state WHEN 'settling'
                             THEN clock_timestamp() + make_interval(secs => $3) END,
             scored = scored OR given.state = 'settled',
             reserved_by = NULL, reserved_by_id = NULL, reserved_at = NULL
         FROM unnest($1::uuid[], $2::text[]) AS given (response, state)
         WHERE response_id = given.response",
    )
    .bind(responses)
    .bind(states)
    .bind(left.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    if (changes.iter()).any(|(_, state)| *state == ResponseState::Settling) {
        queue::insert_after(transaction, Kind::Marks, left).await?;
    }
    Ok(())
}

/// Has each mark and each correction of `response` count where it was given in
/// `ranges`, those of the version that scores the response.
pub(crate) async fn update_ranges(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    ranges: &OutcomeRanges,
) -> Result<(), sqlx::Error> {
    let (responses, ranges) = ([response], [Json(ranges)]);
    marks::update_ranges(&mut *transaction, &responses, &ranges).await?;
    corrections::update_ranges(transaction, &responses, &ranges).await
}

/// What [`update_rescored`] changed.
#[derive(Debug, Default)]
pub(crate) struct Rescored {
    /// The entries whose responses stand elsewhere than before, each with its
    /// examination.
    pub(crate) entries: Vec<(ExaminationId, EntryId)>,
    /// What the log says of it.
    pub(crate) events: Vec<Event>,
}

/// Has the marks and the corrections of each of `rescored` count that were
/// given in its ranges, and no other, and gives it the state that those leave
/// it in: the queue sends the kernel at once the scores that they give, where
/// it holds others or none, and where they give none it awaits another marker.
pub(crate) async fn update_rescored(
    transaction: &mut PgConnection,
    rescored: &[&RescoredResponse],
) -> Result<Rescored, sqlx::Error> {
    if rescored.is_empty() {
        return Ok(Rescored::default());
    }
    let attempts: Vec<&str> = rescored.iter().map(|one| one.attempt.as_str()).collect();
    let keys: Vec<&str> = rescored.iter().map(|one| one.key.as_str()).collect();
    // Locked in a statement of its own: one that waited for a mark to be
    // stored would still read the marks as they were before it.
    let held: Vec<HeldResponse> = sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses
         WHERE (attempt_id, item_key) IN (SELECT * FROM unnest($1::text[], $2::text[]))
         ORDER BY response_id FOR UPDATE"
    ))
    .bind(&attempts)
    .bind(&keys)
    .fetch_all(&mut *transaction)
    .await?;
    let by_item: HashMap<(&str, &str), &RescoredResponse> = (rescored.iter())
        .map(|one| ((one.attempt.as_str(), one.key.as_str()), *one))
        .collect();
    let held: Vec<(HeldResponse, &RescoredResponse)> = held
        .into_iter()
        .filter_map(|held| {
            let rescored = *by_item.get(&(held.attempt.as_str(), held.key.as_str()))?;
            Some((held, rescored))
        })
        .collect();
    let let_go = held.iter().filter(|(_, rescored)| rescored.is_let_go);
    let let_go: Vec<ResponseToMarkId> = let_go.map(|(held, _)| held.id).collect();
    // Of a result that is final since it was read, the kernel holds every
    // score.
    sqlx::query(
        "UPDATE responses SET scored = false FROM entry_attempts
         WHERE response_id = ANY($1) AND finalized_at IS NULL
           AND entry_attempts.attempt_id = responses.attempt_id",
    )
    .bind(&let_go)
    .execute(&mut *transaction)
    .await?;
    let responses: Vec<ResponseToMarkId> = held.iter().map(|(held, _)| held.id).collect();
    let ranges: Vec<Json<&OutcomeRanges>> = (held.iter())
        .map(|(_, rescored)| Json(&rescored.ranges))
        .collect();
    let changed = marks::update_ranges(&mut *transaction, &responses, &ranges).await?;
    corrections::update_ranges(&mut *transaction, &responses, &ranges).await?;
    let mut counted: HashMap<ResponseToMarkId, Vec<Mark>> = HashMap::new();
    for mark in marks::list_counted(&mut *transaction, &responses).await? {
        counted.entry(mark.response).or_default().push(mark);
    }
    let examinations: Vec<ExaminationId> = held.iter().map(|(held, _)| held.examination).collect();
    let settings: HashMap<ExaminationId, MarkingSettings> =
        (examinations::load_each(&mut *transaction, &examinations).await?)
            .into_iter()
            .map(|examination| (examination.id, examination.settings.marking))
            .collect();
    let mut states = Vec::new();
    let mut made = Rescored::default();
    for (held, rescored) in &held {
        let marks = counted.remove(&held.id).unwrap_or_default();
        let Some(settings) = settings.get(&held.examination) else {
            continue;
        };
        let state = settlements::state_by(*settings, &marks);
        let stays = match held.state {
            ResponseState::Settled => {
                state == ResponseState::Settling
                    && !rescored.is_awaited
                    && !changed.contains(&held.id)
            }
            // Sent at once: the kernel scores it by the version of its marks.
            ResponseState::Settling => false,
            awaiting => state == awaiting,
        };
        if stays {
            continue;
        }
        states.push((held.id, state));
        made.entries.push((held.examination, held.entry));
        made.events.extend(match (held.state, state) {
            (ResponseState::AwaitingFirst, ResponseState::AwaitingSecond) => None,
            (_, ResponseState::AwaitingFirst | ResponseState::AwaitingSecond) => {
                Some(held.event(EventType::ResponseReopened, state))
            }
            _ => held.sent_to_adjudication(state),
        });
    }
    update_states(transaction, &states, Duration::ZERO).await?;
    Ok(made)
}

/// What a response to mark is created from: an item of the result of a
/// completed attempt whose outcomes await their scores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewResponse<'a> {
    /// The examination of the attempt.
    pub examination: ExaminationId,
    /// The entry the attempt belongs to.
    pub entry: EntryId,
    /// The attempt.
    pub attempt: &'a AttemptId,
    /// The item's key, as the result names it.
    pub key: &'a str,
    /// The item's title.
    pub title: &'a str,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    pub number: Option<u32>,
    /// The outcomes awaiting their scores.
    pub outcomes: &'a [String],
}

/// Creates each of `responses` in the organisation `transaction` acts for,
/// unless the attempt's item has one, and returns the identifier of each, in
/// order, `None` for one it did not create.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    responses: &[NewResponse<'_>],
) -> Result<Vec<Option<ResponseToMarkId>>, sqlx::Error> {
    if responses.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<ResponseToMarkId> = responses
        .iter()
        .map(|_| ResponseToMarkId::random())
        .collect();
    let examinations: Vec<ExaminationId> = responses.iter().map(|new| new.examination).collect();
    let entries: Vec<EntryId> = responses.iter().map(|new| new.entry).collect();
    let attempts: Vec<&str> = responses.iter().map(|new| new.attempt.as_str()).collect();
    let keys: Vec<&str> = responses.iter().map(|new| new.key).collect();
    let titles: Vec<&str> = responses.iter().map(|new| new.title).collect();
    let numbers: Vec<Option<i32>> = responses
        .iter()
        .map(|new| new.number.and_then(|number| i32::try_from(number).ok()))
        .collect();
    // An array of arrays has one length in each dimension, so the outcomes
    // of each response are sent as a JSON array.
    let outcomes: Vec<Value> = responses.iter().map(|new| json!(new.outcomes)).collect();
    let places: Vec<i32> = (1..).take(responses.len()).collect();
    let created: HashSet<ResponseToMarkId> = sqlx::query_scalar(
        "INSERT INTO responses
           (organization_id, response_id, examination_id, entry_id, attempt_id, item_key,
            item_title, item_number, outcomes, place)
         SELECT $1, response_id, examination_id, entry_id, attempt_id, item_key, item_title,
                item_number, ARRAY(SELECT jsonb_array_elements_text(outcomes)), place
         FROM unnest($2::uuid[], $3::uuid[], $4::uuid[], $5::text[], $6::text[], $7::text[],
                     $8::integer[], $9::jsonb[], $10::integer[])
           AS new (response_id, examination_id, entry_id, attempt_id, item_key, item_title,
                   item_number, outcomes, place)
         ON CONFLICT (organization_id, attempt_id, item_key) DO NOTHING
         RETURNING response_id",
    )
    .bind(organization)
    .bind(&ids)
    .bind(&examinations)
    .bind(&entries)
    .bind(&attempts)
    .bind(&keys)
    .bind(&titles)
    .bind(&numbers)
    .bind(&outcomes)
    .bind(&places)
    .fetch_all(transaction)
    .await?
    .into_iter()
    .collect();
    Ok(ids
        .into_iter()
        .map(|id| created.contains(&id).then_some(id))
        .collect())
}
