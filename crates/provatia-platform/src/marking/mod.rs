//! Marking: a marker, a staff member or a platform credential with
//! `marks:write`, takes the next response of an item, chosen at random among
//! those that await a mark from them, which reserves it to them for 30
//! minutes, and records a mark, which settles it, or leaves it to another
//! marker or to adjudication. The module owns the table `responses`, and its
//! submodule `marks` the table `marks`; an examination's row holds its
//! marking settings.

pub mod corrections;
pub mod marks;
pub(crate) mod progress;
pub mod settings;
pub mod settlements;
pub(crate) mod taking;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;

use provatia_api::PageRequest;
use provatia_kernel_client::AttemptId;
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::id::{EntryId, ExaminationId, OrganizationId, ResponseToMarkId};
use crate::records::event_type::EventType;
use crate::records::{Event, StaffActor};

/// How long a taken response stays reserved to its marker.
pub const RESERVATION: Duration = Duration::from_mins(30);
/// The characters a mark's comment holds at most.
pub const MAX_COMMENT_CHARACTERS: usize = 2_000;

provatia_api::named_values! {
    /// Where a response to mark stands (`specs/platform/marking` "Marking
    /// progress").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ResponseState("a state of a response to mark", "Where a response to mark stands.") {
        /// No marker has marked it.
        AwaitingFirst = "awaiting_first",
        /// One of two markers has marked it.
        AwaitingSecond = "awaiting_second",
        /// Its two marks differ beyond what resolves them.
        AwaitingAdjudication = "awaiting_adjudication",
        /// Its scores are final.
        Settled = "settled",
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldResponse {
    /// The response's identifier, the only one the marker is shown.
    pub id: ResponseToMarkId,
    /// Its examination.
    pub examination: ExaminationId,
    /// The entry whose attempt it is of.
    pub entry: EntryId,
    /// The attempt whose result holds it.
    pub attempt: AttemptId,
    /// The item's key, as the result names it.
    pub key: String,
    /// The item's title.
    pub title: String,
    /// The item's number in the test, unless each attempt may be given its
    /// items in an order of its own.
    pub number: Option<u32>,
    /// The outcomes to mark.
    pub outcomes: Vec<String>,
    /// Where it stands.
    pub state: ResponseState,
    /// The marker it is reserved to, and since when, if any.
    pub reservation: Option<(StaffActor, OffsetDateTime)>,
    /// Whether that marker is told that the candidate may read their comment.
    pub comment_shown: bool,
}

/// The columns of a response, as [`HeldResponse::read`] reads them.
type Row = (
    Uuid,
    Uuid,
    Uuid,
    String,
    String,
    String,
    Option<i32>,
    Vec<String>,
    String,
    Option<String>,
    Option<Uuid>,
    Option<OffsetDateTime>,
    bool,
);

/// The columns of [`Row`], in its order.
macro_rules! response_columns {
    () => {
        "response_id, examination_id, entry_id, attempt_id, item_key, item_title,
         item_number, outcomes, state, reserved_by, reserved_by_id, reserved_at,
         comment_shown"
    };
}

impl HeldResponse {
    /// Whether `marker` took the response, and no other marker has since,
    /// though the 30 minutes may have passed.
    #[must_use]
    pub fn is_reserved_to(&self, marker: StaffActor) -> bool {
        self.reservation.is_some_and(|(by, _)| by == marker)
    }

    /// The event of the type `kind` that the response records when it
    /// becomes `state`.
    #[must_use]
    pub fn event(&self, kind: EventType, state: ResponseState) -> Event {
        Event {
            kind,
            resource: self.id.to_string(),
            state: json!({ "examination": self.examination, "state": state }),
        }
    }

    /// The response `row` holds.
    fn read(
        (
            id,
            examination,
            entry,
            attempt,
            key,
            title,
            number,
            outcomes,
            state,
            by,
            by_id,
            at,
            comment_shown,
        ): Row,
    ) -> Result<Self, sqlx::Error> {
        let reservation = match (by, by_id, at) {
            (Some(by), Some(by_id), Some(at)) => Some((StaffActor::read(&by, by_id)?, at)),
            _ => None,
        };
        Ok(Self {
            id: ResponseToMarkId::from(id),
            examination: ExaminationId::from(examination),
            entry: EntryId::from(entry),
            attempt: AttemptId::from(attempt),
            key,
            title,
            number: number.map(counted),
            outcomes,
            state: state
                .parse()
                .expect("the database holds a state of a response to mark"),
            reservation,
            comment_shown,
        })
    }
}

/// The number `stored` the database holds of an item, which is above 0.
fn counted(stored: i32) -> u32 {
    u32::try_from(stored).expect("the number of an item is above 0")
}

/// Reserves to `marker` a response of the item `key` of `examination`,
/// taken for `taken_for`: the one reserved to `marker` already, so that a
/// marker who takes again after a failure receives it, for what is left of
/// [`RESERVATION`] or, once that is over, for all of it again; or else one
/// chosen at random among those that await it, that are reserved to no one
/// or were taken more than [`RESERVATION`] ago, and that `marker` has not
/// marked; `None` when no response awaits `marker`. A response with a pending
/// mark is given to no other marker, since the kernel may have taken the
/// mark's scores. Two markers who take at once receive two responses.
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
    let states: Vec<&str> = taken_for
        .states()
        .iter()
        .map(|state| state.name())
        .collect();
    let row: Option<Row> = sqlx::query_as(concat!(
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
             END
         WHERE response_id = (
             SELECT response.response_id FROM responses AS response
             WHERE response.examination_id = $1 AND response.item_key = $2
               AND response.state = ANY($6)
               AND (response.reserved_at IS NULL
                    OR (response.reserved_by = $3 AND response.reserved_by_id = $4)
                    OR response.reserved_at <= now() - make_interval(secs => $5))
               AND NOT EXISTS (SELECT FROM marks AS mark
                               WHERE mark.response_id = response.response_id
                                 AND (mark.marker = $3 AND mark.marker_id = $4) <> mark.pending)
             ORDER BY (response.reserved_by = $3 AND response.reserved_by_id = $4)
                        IS TRUE DESC,
                      random()
             LIMIT 1
             FOR UPDATE SKIP LOCKED)
         RETURNING ",
        response_columns!()
    ))
    .bind(examination.uuid())
    .bind(key)
    .bind(marker.kind())
    .bind(marker.uuid())
    .bind(RESERVATION.as_secs_f64())
    .bind(states)
    .fetch_optional(transaction)
    .await?;
    row.map(HeldResponse::read).transpose()
}

/// The response `response`, of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<HeldResponse>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE response_id = $1"
    ))
    .bind(response.uuid())
    .fetch_optional(transaction)
    .await?;
    row.map(HeldResponse::read).transpose()
}

/// The response `response`, of the organisation `transaction` acts for,
/// locked until the transaction ends.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
) -> Result<Option<HeldResponse>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE response_id = $1 FOR UPDATE"
    ))
    .bind(response.uuid())
    .fetch_optional(transaction)
    .await?;
    row.map(HeldResponse::read).transpose()
}

/// The responses to mark of the result of `attempt`, of the organisation
/// `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_by_attempt(
    transaction: &mut PgConnection,
    attempt: &AttemptId,
) -> Result<Vec<HeldResponse>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE attempt_id = $1"
    ))
    .bind(attempt.as_str())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(HeldResponse::read).collect()
}

/// The responses to mark of the examination `examination`, of the
/// organisation `transaction` acts for, that are not settled.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_unsettled(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<HeldResponse>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        response_columns!(),
        " FROM responses WHERE examination_id = $1 AND state <> 'settled'"
    ))
    .bind(examination.uuid())
    .fetch_all(transaction)
    .await?;
    rows.into_iter().map(HeldResponse::read).collect()
}

/// The attempts of the examination `examination`, of the organisation
/// `transaction` acts for, of which a response to mark is not settled, whose
/// result their candidate has not cancelled, and whose entry is not
/// withdrawn, in order of identifier, `limit` of them at most when given.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_attempts_awaiting_marks(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    limit: Option<i64>,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let attempts: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT attempt_id FROM responses
         WHERE examination_id = $1 AND state <> 'settled'
           AND NOT EXISTS (SELECT FROM entry_attempts AS attempt
                                       JOIN entries AS entry USING (organization_id, entry_id)
                           WHERE attempt.attempt_id = responses.attempt_id
                             AND (attempt.chosen = 'cancelled' OR entry.state = 'withdrawn'))
         ORDER BY attempt_id LIMIT $2",
    )
    .bind(examination.uuid())
    .bind(limit)
    .fetch_all(transaction)
    .await?;
    Ok(attempts.into_iter().map(AttemptId::from).collect())
}

/// Those of `attempts`, of the organisation `transaction` acts for, of which
/// a response to mark is not settled.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_unsettled_attempts(
    transaction: &mut PgConnection,
    attempts: &[&AttemptId],
) -> Result<BTreeSet<AttemptId>, sqlx::Error> {
    let attempts: Vec<&str> = attempts.iter().map(|attempt| attempt.as_str()).collect();
    let unsettled: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT attempt_id FROM responses
         WHERE attempt_id = ANY($1) AND state <> 'settled'",
    )
    .bind(&attempts)
    .fetch_all(transaction)
    .await?;
    Ok(unsettled.into_iter().map(AttemptId::from).collect())
}

/// The items of `attempts`, of the organisation `transaction` acts for, whose
/// response to mark is settled, each by its attempt and its key.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_settled_items(
    transaction: &mut PgConnection,
    attempts: &[&AttemptId],
) -> Result<BTreeSet<(AttemptId, String)>, sqlx::Error> {
    let attempts: Vec<&str> = attempts.iter().map(|attempt| attempt.as_str()).collect();
    let settled: Vec<(String, String)> = sqlx::query_as(
        "SELECT attempt_id, item_key FROM responses
         WHERE attempt_id = ANY($1) AND state = 'settled'",
    )
    .bind(&attempts)
    .fetch_all(transaction)
    .await?;
    let settled = settled.into_iter();
    Ok(settled
        .map(|(attempt, key)| (attempt.into(), key))
        .collect())
}

/// The examinations in which a response to mark of one of `entries`, of the
/// organisation `transaction` acts for, is not settled, in order of
/// identifier.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn list_examinations_awaiting(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let entries: Vec<Uuid> = entries.iter().map(|entry| entry.uuid()).collect();
    let awaiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT examination_id FROM responses
         WHERE entry_id = ANY($1) AND state <> 'settled' ORDER BY examination_id",
    )
    .bind(&entries)
    .fetch_all(transaction)
    .await?;
    Ok(awaiting.into_iter().map(ExaminationId::from).collect())
}

/// How many responses to mark of an item of an examination stand in one
/// state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountedResponses {
    /// The examination.
    pub examination: ExaminationId,
    /// The item's key, as the results name it.
    pub key: String,
    /// The item's title.
    pub title: String,
    /// The item's number in the test, if it has one.
    pub number: Option<u32>,
    /// Where they stand.
    pub state: ResponseState,
    /// How many they are.
    pub count: i64,
}

/// The examinations of the organisation `transaction` acts for of which a
/// response to mark is not settled, in order of identifier: those of `page`
/// and the first of the next, or every one without it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_examinations_to_mark(
    transaction: &mut PgConnection,
    page: Option<PageRequest>,
) -> Result<Vec<ExaminationId>, sqlx::Error> {
    let to_mark: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT examination_id FROM responses
         WHERE state <> 'settled' AND ($1::uuid IS NULL OR examination_id > $1)
         ORDER BY examination_id LIMIT $2",
    )
    .bind(page.and_then(PageRequest::after))
    .bind(page.map(PageRequest::rows_to_fetch))
    .fetch_all(transaction)
    .await?;
    Ok(to_mark.into_iter().map(ExaminationId::from).collect())
}

/// How many responses to mark of each of `examinations`, of the organisation
/// `transaction` acts for, are not settled; an examination of none is left
/// out.
///
/// # Errors
///
/// Returns the database's error.
pub async fn count_unsettled(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<HashMap<ExaminationId, i64>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let rows: Vec<(Uuid, i64)> = sqlx::query_as(
        "SELECT examination_id, count(*) FROM responses
         WHERE examination_id = ANY($1) AND state <> 'settled'
         GROUP BY examination_id",
    )
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(examination, count)| (ExaminationId::from(examination), count))
        .collect())
}

/// The responses to mark of each of `examinations`, of the organisation
/// `transaction` acts for, counted by examination, item, and state.
///
/// # Errors
///
/// Returns the database's error.
///
/// # Panics
///
/// Panics if the database holds a state no response to mark has.
pub async fn list_counts(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<Vec<CountedResponses>, sqlx::Error> {
    let examinations: Vec<Uuid> = examinations.iter().map(|named| named.uuid()).collect();
    let rows: Vec<(Uuid, String, String, Option<i32>, String, i64)> = sqlx::query_as(
        "SELECT examination_id, item_key, min(item_title), min(item_number), state, count(*)
         FROM responses
         WHERE examination_id = ANY($1)
         GROUP BY examination_id, item_key, state",
    )
    .bind(&examinations)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(examination, key, title, number, state, count)| CountedResponses {
                examination: ExaminationId::from(examination),
                key,
                title,
                number: number.map(counted),
                state: state
                    .parse()
                    .expect("the database holds a state of a response to mark"),
                count,
            },
        )
        .collect())
}

/// Renews the reservation of `response` to `marker` from now, when it is
/// reserved to `marker`.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_reserved_at(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE responses SET reserved_at = now()
         WHERE response_id = $1 AND reserved_by = $2 AND reserved_by_id = $3",
    )
    .bind(response.uuid())
    .bind(marker.kind())
    .bind(marker.uuid())
    .execute(transaction)
    .await?;
    Ok(())
}

/// Ends the reservation of `response` to `marker`, and whether it was
/// reserved to them.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_reservation(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    marker: StaffActor,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query(
        "UPDATE responses SET reserved_by = NULL, reserved_by_id = NULL, reserved_at = NULL
         WHERE response_id = $1 AND reserved_by = $2 AND reserved_by_id = $3",
    )
    .bind(response.uuid())
    .bind(marker.kind())
    .bind(marker.uuid())
    .execute(transaction)
    .await?;
    Ok(ended.rows_affected() == 1)
}

/// Gives the response `response` the state `state`, which ends its
/// reservation.
///
/// # Errors
///
/// Returns the database's error.
pub async fn update_state(
    transaction: &mut PgConnection,
    response: ResponseToMarkId,
    state: ResponseState,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE responses
         SET state = $2, reserved_by = NULL, reserved_by_id = NULL, reserved_at = NULL
         WHERE response_id = $1",
    )
    .bind(response.uuid())
    .bind(state.name())
    .execute(transaction)
    .await?;
    Ok(())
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
    let column = |value: fn(&NewResponse<'_>) -> Uuid| -> Vec<Uuid> {
        responses.iter().map(value).collect()
    };
    let ids: Vec<Uuid> = column(|_| ResponseToMarkId::generate().uuid());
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
    let created: HashSet<Uuid> = sqlx::query_scalar(
        "INSERT INTO responses
           (organization_id, response_id, examination_id, entry_id, attempt_id, item_key,
            item_title, item_number, outcomes)
         SELECT $1, response_id, examination_id, entry_id, attempt_id, item_key, item_title,
                item_number, ARRAY(SELECT jsonb_array_elements_text(outcomes))
         FROM unnest($2::uuid[], $3::uuid[], $4::uuid[], $5::text[], $6::text[], $7::text[],
                     $8::integer[], $9::jsonb[])
           AS new (response_id, examination_id, entry_id, attempt_id, item_key, item_title,
                   item_number, outcomes)
         ON CONFLICT (organization_id, attempt_id, item_key) DO NOTHING
         RETURNING response_id",
    )
    .bind(organization.uuid())
    .bind(&ids)
    .bind(column(|new| new.examination.uuid()))
    .bind(column(|new| new.entry.uuid()))
    .bind(&attempts)
    .bind(&keys)
    .bind(&titles)
    .bind(&numbers)
    .bind(&outcomes)
    .fetch_all(transaction)
    .await?
    .into_iter()
    .collect();
    Ok(ids
        .into_iter()
        .map(|id| created.contains(&id).then(|| ResponseToMarkId::from(id)))
        .collect())
}
