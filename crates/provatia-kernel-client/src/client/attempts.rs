//! Attempts: starting and intervening in them, their candidate session
//! tokens and activity trails, and the erasure of a candidate's.

use serde::Serialize;

use super::{Client, MAX_ATTEMPT_PAGE_BYTES, MAX_BODY_BYTES};
use crate::error::RequestError;
use crate::identifiers::{CandidateId, Cursor, QtiIdentifier};
use crate::lists::Page;
use crate::messages::{
    Attempt, AttemptId, AttemptReviewPolicy, AttemptState, CandidateSessionToken,
    ClientSuspensionReason, DeliveryId, EraseCandidate, Erasure, GrantTime,
    IssueCandidateSessionToken, ResumeAttempt, ReviewPolicy, StartAttempt, StartedAttempt,
    SuspendAttempt, TrailEntry,
};

/// Whether the candidate session tokens issued earlier for an attempt stay
/// valid when a new one is issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierTokens {
    /// They stay valid until they expire.
    Kept,
    /// They are revoked, so the new one is the only one the kernel accepts.
    Revoked,
}

/// What a list of a delivery's attempts asks for.
#[derive(Debug, Default, Serialize)]
pub struct AttemptQuery<'a> {
    /// The candidate whose attempts to list, or `None` for every
    /// candidate's.
    pub candidate: Option<&'a CandidateId>,
    /// The state of the attempts to list, or `None` for every state.
    pub state: Option<AttemptState>,
    /// A previous page's `next_cursor`, after which the list goes on;
    /// `None` reads from the first attempt.
    pub cursor: Option<&'a Cursor>,
}

impl Client {
    /// A page of the attempts of `delivery` that `query` asks for, oldest
    /// first. Needs the scope `attempts:read`.
    pub async fn list_attempts(
        &self,
        delivery: &DeliveryId,
        query: &AttemptQuery<'_>,
    ) -> Result<Page<Attempt>, RequestError> {
        self.send_within(
            self.get(&["deliveries", delivery.as_str(), "attempts"])
                .query(query),
            MAX_ATTEMPT_PAGE_BYTES,
        )
        .await
    }

    /// The attempt `attempt`. Needs the scope `attempts:read`.
    pub async fn get_attempt(&self, attempt: &AttemptId) -> Result<Attempt, RequestError> {
        self.send_within(
            self.get(&["attempts", attempt.as_str()]),
            MAX_ATTEMPT_PAGE_BYTES,
        )
        .await
    }

    /// Starts the attempt of `delivery` that `start` asks for, or returns
    /// the candidate's open attempt as it was started, each with a new
    /// candidate session token. Needs the scope `attempts:write`.
    pub async fn start_attempt(
        &self,
        delivery: &DeliveryId,
        start: &StartAttempt,
    ) -> Result<StartedAttempt, RequestError> {
        let request = self
            .post(&["deliveries", delivery.as_str(), "attempts"])
            .json(start);
        // A start sent again is answered with the candidate's open attempt.
        self.send_repeatable(request).await
    }

    /// Issues a new candidate session token for `attempt`, open or
    /// completed, as a launch tool does to resume an attempt or open a
    /// completed one for review, with the earlier ones kept or revoked as
    /// `earlier` says. Needs the scope `attempts:write`.
    pub async fn issue_candidate_session_token(
        &self,
        attempt: &AttemptId,
        earlier: EarlierTokens,
    ) -> Result<CandidateSessionToken, RequestError> {
        let request = self
            .post(&["attempts", attempt.as_str(), "candidate-session-tokens"])
            .json(&IssueCandidateSessionToken {
                revoke_earlier: Some(earlier == EarlierTokens::Revoked),
            });
        if earlier == EarlierTokens::Revoked {
            // The token answered last is the attempt's only one.
            self.send_repeatable(request).await
        } else {
            self.send(request).await
        }
    }

    /// Revokes every candidate session token of `attempt`, open or
    /// completed, which changes nothing else of it. Needs the scope
    /// `attempts:write`.
    pub async fn revoke_candidate_session_tokens(
        &self,
        attempt: &AttemptId,
    ) -> Result<(), RequestError> {
        self.delete(&["attempts", attempt.as_str(), "candidate-session-tokens"])
            .await
    }

    /// Gives `attempt`, completed, the review policy `policy` of its own,
    /// which holds for its review in the place of its delivery's. Needs the
    /// scope `deliveries:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `attempt_not_completed`, or
    /// the failure of the request.
    pub async fn set_attempt_review_policy(
        &self,
        attempt: &AttemptId,
        policy: ReviewPolicy,
    ) -> Result<(), RequestError> {
        let request = self
            .authorized(self.http.requests.put(self.url(&[
                "attempts",
                attempt.as_str(),
                "review-policy",
            ])))
            .json(&AttemptReviewPolicy {
                review_policy: policy,
            });
        self.exchange(request, MAX_BODY_BYTES, false)
            .await
            .map(drop)
    }

    /// Suspends `attempt`, in progress, which stops its time, for `reason`,
    /// which the attempt gives while it is suspended, when there is one. Of
    /// the suspensions and resumptions of an attempt that state their `order`,
    /// the highest decides, whichever arrives last. A request repeated with the
    /// same `idempotency_key` within 24 hours returns the attempt again. Needs
    /// the scope `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `attempt_suspended` or
    /// `stale_order`, or the failure of the request.
    pub async fn suspend_attempt(
        &self,
        attempt: &AttemptId,
        reason: Option<ClientSuspensionReason>,
        order: Option<u64>,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let request = self
            .post_once(
                &["attempts", attempt.as_str(), "suspension"],
                idempotency_key,
            )
            .json(&SuspendAttempt { reason, order });
        self.send(request).await
    }

    /// Resumes `attempt`, suspended, whose time runs again from where it
    /// stopped, unless `keeps_break` and its candidate was on a break as it was
    /// suspended: they are on that break again. Its `order` is as that of
    /// [`Self::suspend_attempt`]. A request repeated with the same
    /// `idempotency_key` within 24 hours returns the attempt again. Needs the
    /// scope `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `attempt_not_suspended` or
    /// `stale_order`, or the failure of the request.
    pub async fn resume_attempt(
        &self,
        attempt: &AttemptId,
        keeps_break: bool,
        order: Option<u64>,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let request = self
            .post_once(
                &["attempts", attempt.as_str(), "resumption"],
                idempotency_key,
            )
            .json(&ResumeAttempt {
                keeps_break: Some(keeps_break),
                order,
            });
        self.send(request).await
    }

    /// Adds `seconds`, from 1 to 86,400, to the maximum time of the timed
    /// unit `unit` of `attempt`: the test, a test part, a section, or an
    /// item reference; or to the close of a scheduled test part. A request
    /// repeated with the same `idempotency_key` within 24 hours returns the
    /// attempt again. Needs the scope `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, which is `invalid_request` naming
    /// `/unit` when the unit has neither, or the failure of the
    /// request.
    pub async fn grant_time(
        &self,
        attempt: &AttemptId,
        unit: &QtiIdentifier,
        seconds: u32,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let request = self
            .post_once(&["attempts", attempt.as_str(), "time"], idempotency_key)
            .json(&GrantTime {
                seconds,
                unit: unit.clone(),
            });
        self.send(request).await
    }

    /// Terminates `attempt`, which completes it as it stands. A request
    /// repeated with the same `idempotency_key` within 24 hours returns the
    /// attempt again. Needs the scope `attempts:write`.
    pub async fn terminate_attempt(
        &self,
        attempt: &AttemptId,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let request = self.post_once(
            &["attempts", attempt.as_str(), "termination"],
            idempotency_key,
        );
        self.send(request).await
    }

    /// A page of the activity trail of `attempt` after `cursor`, oldest
    /// first. Needs the scope `attempts:read`.
    pub async fn list_trail(
        &self,
        attempt: &AttemptId,
        cursor: Option<&Cursor>,
    ) -> Result<Page<TrailEntry>, RequestError> {
        let request = self
            .get(&["attempts", attempt.as_str(), "trail"])
            .query(&[("cursor", cursor)]);
        self.send(request).await
    }

    /// Erases every attempt of `candidate`, open or completed, with its
    /// result: none is retrievable from then on, and once their data is
    /// removed, the event log says so in a [`CandidateRemoved`] event that
    /// names the erasure. A request repeated with the same
    /// `idempotency_key` within 24 hours returns the same erasure until
    /// then, and erases anew after. Needs the scope `attempts:write`.
    ///
    /// [`CandidateRemoved`]: crate::EventType::CandidateRemoved
    pub async fn erase_candidate(
        &self,
        candidate: &CandidateId,
        idempotency_key: &str,
    ) -> Result<Erasure, RequestError> {
        let request = self
            .post_once(&["erasures"], idempotency_key)
            .json(&EraseCandidate {
                candidate: candidate.clone(),
            });
        self.send(request).await
    }
}
