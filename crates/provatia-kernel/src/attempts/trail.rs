//! The activity trail of an attempt: every action in it, appended in the
//! transaction of the change it records.

use provatia_qti::Identifier;
use provatia_qti_runtime::ItemKey;
use time::OffsetDateTime;

use crate::database::Transaction;
use crate::events::EventActor;
use crate::id::{AttemptId, TenantId};

provatia_api::named_values! {
    /// What an entry of the trail records.
    #[derive(Debug, Clone, Copy)]
    pub(crate) enum TrailKind("a kind of trail entry", "What an entry of the trail records.") {
        /// The candidate retrieved an item, or moved to one.
        ItemViewed = "item_viewed",
        /// A save of responses to an item, a play of its media, a file, or a
        /// comment was applied. One repeated is not recorded again.
        ResponseSaved = "response_saved",
        /// An item was submitted, by the candidate or by their move to the
        /// next item.
        ItemSubmitted = "item_submitted",
        /// The candidate moved to `item`, or the end of the time of the one
        /// they were at moved them on, the actor then being the kernel.
        Navigated = "navigated",
        /// A client suspended the attempt, the kernel did for a request from
        /// outside Safe Exam Browser, or the candidate did, for a break at
        /// `item`. Where a client suspends an attempt on a break, this one
        /// entry ends the break too, and one with the `reason` `break` by a
        /// client says that its resumption gave the break back. With the
        /// `reason` `outage`, the time of the attempt, which stayed in
        /// progress, stood still from here on.
        Suspended = "suspended",
        /// A client resumed the attempt. With the `reason` `break`, a break
        /// ended: the candidate returned from it, a client resumed the attempt,
        /// or the kernel did at the limit of the breaks. With the `reason`
        /// `outage`, the time of the attempt ran again.
        Resumed = "resumed",
        /// The candidate of an attempt in progress was heard again, of whom
        /// nothing had been since `last_heard_at`, more than 90 seconds
        /// before.
        Reconnected = "reconnected",
        /// A client granted `seconds` to the timed unit `unit`.
        TimeGranted = "time_granted",
        /// The maximum time of the timed unit `unit` elapsed, or the scheduled
        /// test part `unit` closed, which ended it.
        TimeLimitElapsed = "time_limit_elapsed",
        /// A CAT engine's stage of the adaptive section `unit` arrived.
        AdaptiveStageReceived = "adaptive_stage_received",
        /// A call to the CAT engine of the adaptive section `unit` failed, or
        /// brought a stage the section cannot take. The kernel sends it again,
        /// or, once it has failed for 10 minutes, ends the section.
        CatEngineFailure = "cat_engine_failure",
        /// A client terminated the attempt.
        Terminated = "terminated",
        /// The delivery's end completed the attempt.
        DeliveryEnded = "delivery_ended",
        /// The attempt was completed: by the candidate; by the client that
        /// terminated it, or that resumed it where nothing was left to take;
        /// or by the kernel, where time ended the test, as its own, the close
        /// of its last scheduled part, or the delivery's end does, or where
        /// its CAT engine did, with a stage of no items or by failing too
        /// long.
        AttemptCompleted = "attempt_completed",
    }
}

provatia_api::named_values! {
    /// Why an attempt was suspended, where a reason was given.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum SuspensionReason(
        "a reason of a suspension",
        "Why an attempt was suspended, where a reason was given."
    ) {
        /// A request of the candidate came from outside Safe Exam Browser.
        SafeExamBrowserRequired = "safe_exam_browser_required",
        /// The candidate takes a break.
        Break = "break",
        /// No instance of the kernel served, so that nobody could send an
        /// answer or be given time.
        Outage = "outage",
    }
}

/// An action to append to an attempt's trail.
#[derive(Debug)]
pub(super) struct Action<'a> {
    kind: TrailKind,
    actor: EventActor,
    /// The item the action concerns, if one.
    item: Option<&'a ItemKey>,
    /// The item session's revision the action produced, if it changed one.
    revision: Option<i32>,
    /// The identifier of the request it carried out, if the request has one:
    /// the one a candidate's names, or the idempotency key of a client's.
    request: Option<&'a str>,
    /// The timed unit the action concerns, if one, and the seconds it
    /// granted the unit.
    unit: Option<(&'a Identifier, Option<i32>)>,
    /// Why the attempt was suspended, where a reason was given, or what its
    /// resumption ended, a break or an outage.
    reason: Option<SuspensionReason>,
    /// Since when nothing had been heard of the candidate, where the action
    /// ended a silence.
    last_heard_at: Option<OffsetDateTime>,
    /// The kernel's time of the action.
    at: OffsetDateTime,
}

impl<'a> Action<'a> {
    /// The candidate's action `kind` at the kernel's time `at` on `item`,
    /// which produced the item session's `revision` when it changed the
    /// session.
    pub(super) fn candidate(
        kind: TrailKind,
        item: Option<&'a ItemKey>,
        revision: Option<i32>,
        at: OffsetDateTime,
    ) -> Self {
        Self {
            kind,
            actor: EventActor::Candidate,
            item,
            revision,
            request: None,
            unit: None,
            reason: None,
            last_heard_at: None,
            at,
        }
    }

    /// The candidate's save `save` of the responses of `item` at the kernel's
    /// time `at`, which produced the item session's `revision`.
    pub(super) fn saved(
        save: &'a str,
        item: &'a ItemKey,
        revision: i32,
        at: OffsetDateTime,
    ) -> Self {
        Self::candidate(TrailKind::ResponseSaved, Some(item), Some(revision), at)
            .for_request(Some(save))
    }

    /// The action `kind` of `actor` on the attempt as a whole at the
    /// kernel's time `at`.
    pub(super) fn of(kind: TrailKind, actor: EventActor, at: OffsetDateTime) -> Self {
        Self {
            kind,
            actor,
            item: None,
            revision: None,
            request: None,
            unit: None,
            reason: None,
            last_heard_at: None,
            at,
        }
    }

    /// The action that carried out the request identified by `request`, if it
    /// has an identifier.
    pub(super) const fn for_request(mut self, request: Option<&'a str>) -> Self {
        self.request = request;
        self
    }

    /// The action on `item`, if one.
    pub(super) const fn on_item(mut self, item: Option<&'a ItemKey>) -> Self {
        self.item = item;
        self
    }

    /// The action, a suspension made for `reason` or the resumption that ended
    /// a break or an outage.
    pub(super) fn for_reason(mut self, reason: SuspensionReason) -> Self {
        self.reason = Some(reason);
        self
    }

    /// The action, which ended a silence that had lasted since `last_heard_at`,
    /// where there was one.
    pub(super) const fn after_silence(mut self, last_heard_at: Option<OffsetDateTime>) -> Self {
        self.last_heard_at = last_heard_at;
        self
    }

    /// The action on the timed unit or adaptive section `unit`, granting it
    /// `seconds` when given.
    pub(super) fn on_unit(mut self, unit: &'a Identifier, seconds: Option<i32>) -> Self {
        self.unit = Some((unit, seconds));
        self
    }
}

/// Appends `action` to the trail of the attempt `attempt`, whose record the
/// transaction has locked.
pub(super) async fn insert(
    transaction: &mut Transaction,
    tenant: TenantId,
    attempt: AttemptId,
    action: Action<'_>,
) -> Result<(), sqlx::Error> {
    let (actor, credential) = action.actor.stored();
    sqlx::query(
        "INSERT INTO attempt_trail
             (tenant_id, attempt_id, sequence, kind, actor, credential_id, item, revision, unit, seconds,
              occurred_at, request, reason, last_heard_at)
         SELECT $1, $2, coalesce(max(sequence), 0) + 1, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13
         FROM attempt_trail WHERE attempt_id = $2",
    )
    .bind(tenant)
    .bind(attempt)
    .bind(action.kind)
    .bind(actor)
    .bind(credential)
    .bind(action.item.map(ItemKey::to_string))
    .bind(action.revision)
    .bind(action.unit.map(|(unit, _)| unit.as_str()))
    .bind(action.unit.and_then(|(_, seconds)| seconds))
    .bind(action.at)
    .bind(action.request)
    .bind(action.reason)
    .bind(action.last_heard_at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Whether the trail of `attempt` holds an action `kind`, on `item` where one
/// is given, that carried out the request identified by `request`.
pub(super) async fn holds(
    transaction: &mut Transaction,
    attempt: AttemptId,
    (kind, item): (TrailKind, Option<&ItemKey>),
    request: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM attempt_trail
                        WHERE attempt_id = $1 AND request = $2 AND kind = $3
                          AND ($4::text IS NULL OR item = $4))",
    )
    .bind(attempt)
    .bind(request)
    .bind(kind)
    .bind(item.map(ItemKey::to_string))
    .fetch_one(&mut **transaction)
    .await
}

/// When a client suspended `attempt`, which is suspended, where one did
/// without a reason: a break and a request from outside Safe Exam Browser have
/// one, whoever suspends for them. It reads the trail back to that entry, after
/// which a suspended attempt has few.
pub(super) async fn suspended_by_client(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    let suspended: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
        "SELECT CASE WHEN actor = 'credential' AND reason IS NULL THEN occurred_at END
         FROM attempt_trail
         WHERE attempt_id = $1 AND kind = 'suspended'
         ORDER BY sequence DESC LIMIT 1",
    )
    .bind(attempt)
    .fetch_optional(&mut **transaction)
    .await?;
    Ok(suspended.flatten())
}
