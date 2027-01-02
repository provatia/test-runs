//! The breaks an attempt allows and has taken (`specs/kernel/breaks`), as
//! its record keeps them.

use serde::Serialize;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use super::timers;
use crate::database::Transaction;
use crate::id::{AttemptId, TenantId};

/// The breaks of an attempt, as its record and its delivery hold them.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(super) struct Breaks {
    /// Whether the candidate may take breaks.
    #[sqlx(rename = "breaks_granted")]
    pub(super) granted: bool,
    /// How many seconds they may take together, if the delivery limits them.
    #[sqlx(rename = "break_seconds")]
    limit_seconds: Option<i32>,
    /// How long they took together, but for the one running.
    #[sqlx(rename = "break_milliseconds")]
    taken_milliseconds: i64,
    /// The identifier of the request that started the break the candidate is
    /// on, or that a client's suspension took over.
    #[sqlx(rename = "break_save")]
    save: Option<String>,
    /// When the break they are on started, or was given back.
    #[sqlx(rename = "break_started_at")]
    started_at: Option<OffsetDateTime>,
}

impl Breaks {
    /// Whether the candidate is on a break.
    pub(super) const fn is_running(&self) -> bool {
        self.started_at.is_some()
    }

    /// The identifier of the request that started the break the candidate is
    /// on.
    pub(super) fn current(&self) -> Option<&str> {
        self.save.as_deref().filter(|_| self.is_running())
    }

    /// Whether a client's suspension took over a break of the candidate.
    pub(super) const fn is_held(&self) -> bool {
        self.save.is_some() && !self.is_running()
    }

    /// What the attempt's record stores of the breaks: how long they took so
    /// far, and the identifier and the start of the one running or taken over.
    pub(super) fn stored(&self) -> (i64, Option<&str>, Option<OffsetDateTime>) {
        (
            self.taken_milliseconds,
            self.save.as_deref(),
            self.started_at,
        )
    }

    /// When the break the candidate is on reaches the limit, if it has one.
    pub(super) fn limit_reached_at(&self) -> Option<OffsetDateTime> {
        self.started_at?.checked_add(self.left_at_start()?)
    }

    /// Starts the break the request `save` asks for, at `now`.
    pub(super) fn start(&mut self, save: String, now: OffsetDateTime) {
        self.save = Some(save);
        self.started_at = Some(now);
    }

    /// Takes over the break the candidate is on, if they are on one, at `now`,
    /// and tells whether they were: the time from then on counts as no break,
    /// until [`Self::give_back`].
    pub(super) fn hold(&mut self, now: OffsetDateTime) -> bool {
        let running = self.is_running();
        let taken = self.running_for(now).whole_milliseconds();
        self.taken_milliseconds = self
            .taken_milliseconds
            .saturating_add(i64::try_from(taken).unwrap_or(i64::MAX));
        self.started_at = None;
        running
    }

    /// Has the break taken over, if one was, go on from `now`, and tells
    /// whether one was.
    pub(super) fn give_back(&mut self, now: OffsetDateTime) -> bool {
        let held = self.is_held();
        if held {
            self.started_at = Some(now);
        }
        held
    }

    /// Ends the break the candidate is on, or that was taken over, if any, at
    /// `now`.
    pub(super) fn end(&mut self, now: OffsetDateTime) {
        self.hold(now);
        self.save = None;
    }

    /// The time left for breaks when the one running, if any, started, where
    /// they are limited.
    pub(super) fn left_at_start(&self) -> Option<Duration> {
        let limit = Duration::seconds(i64::from(self.limit_seconds?));
        Some((limit - Duration::milliseconds(self.taken_milliseconds)).max(Duration::ZERO))
    }

    /// How long the break running has lasted at `now`, at most the time that
    /// was left for it.
    fn running_for(&self, now: OffsetDateTime) -> Duration {
        let lasted = self
            .started_at
            .map_or(Duration::ZERO, |started| now - started)
            .max(Duration::ZERO);
        self.left_at_start().map_or(lasted, |left| lasted.min(left))
    }

    /// The seconds left for breaks at `now`, where they are limited.
    fn seconds_left(&self, now: OffsetDateTime) -> Option<f64> {
        let left = self.left_at_start()? - self.running_for(now);
        Some(timers::seconds_until(now + left, now))
    }

    /// The breaks as the candidate is told of them at `now`: nothing unless
    /// they are granted any.
    pub(super) fn told(&self, now: OffsetDateTime) -> Option<CandidateBreaks> {
        self.granted.then(|| CandidateBreaks {
            seconds_left: self.seconds_left(now),
            current: self.current().map(str::to_owned),
        })
    }

    /// The break the candidate is on at `now`, as a client observes it.
    pub(super) fn observed(&self, now: OffsetDateTime) -> Option<CurrentBreak> {
        Some(CurrentBreak {
            started_at: self.started_at?,
            seconds_left: self.seconds_left(now),
        })
    }
}

/// Keeps `save`, the identifier of a request for a break of `attempt`, of
/// `tenant`, that is being answered, and tells whether no earlier one had it.
pub(super) async fn insert_request(
    transaction: &mut Transaction,
    (tenant, attempt): (TenantId, AttemptId),
    save: &str,
) -> Result<bool, sqlx::Error> {
    let kept = sqlx::query(
        "INSERT INTO break_requests (tenant_id, attempt_id, save) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(tenant)
    .bind(attempt)
    .bind(save)
    .execute(&mut **transaction)
    .await?;
    Ok(kept.rows_affected() == 1)
}

/// The breaks of a candidate who is granted them.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateBreaks {
    /// The seconds left, to the millisecond, of the time the breaks of the
    /// attempt may take together, where the delivery limits it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
    /// While the candidate is on a break, the `save` of the request that
    /// started it, by which the return from it names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    current: Option<String>,
}

/// The break a candidate is on.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CurrentBreak {
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// The seconds left, to the millisecond, before the kernel ends it, where
    /// the delivery limits breaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    seconds_left: Option<f64>,
}
