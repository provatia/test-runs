//! Attempts: starting and intervening in them, their candidate session
//! tokens and activity trails, and the erasure of a candidate's.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

use super::results::QtiValue;
use super::{Client, MAX_ATTEMPT_PAGE_BYTES, MAX_BODY_BYTES, ReviewPolicy};
use crate::error::RequestError;
use crate::identifiers::{
    AttemptId, CandidateId, CredentialId, Cursor, DeliveryId, ErasureId, Page, QtiIdentifier,
};

/// A request to start an attempt of a delivery for a candidate.
#[derive(Debug, Serialize)]
pub struct StartAttempt<'a> {
    /// The candidate.
    pub candidate: &'a CandidateId,
    /// Whether the attempt is a preview, as an authoring tool starts one,
    /// which a client leaves out of what it reports about candidates.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
    /// The environment identifier the attempt's items read in
    /// `QTI_CONTEXT`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment_identifier: Option<&'a str>,
    /// Values of context variables the test or its items declare, each in
    /// the JSON binding of QTI values.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub context_values: BTreeMap<&'a str, &'a QtiValue>,
    /// The candidate's PNP document, as XML text in the QTI 3 profile of
    /// AccessForAll PNP 3.0, which the kernel keeps with the attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pnp_document: Option<&'a str>,
    /// Seconds added to the maximum time of each timed unit named, by its
    /// identifier, in place of the additional testing time of the PNP
    /// document.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub additional_seconds: BTreeMap<&'a str, u32>,
}

impl<'a> StartAttempt<'a> {
    /// An ordinary attempt for `candidate`, with no context.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::{CandidateId, StartAttempt};
    ///
    /// let candidate = CandidateId::from("candidate-7f3a".to_owned());
    /// let start = StartAttempt::of(&candidate);
    /// assert!(!start.preview && start.context_values.is_empty() && start.pnp_document.is_none());
    /// ```
    #[must_use]
    pub const fn of(candidate: &'a CandidateId) -> Self {
        Self {
            candidate,
            preview: false,
            environment_identifier: None,
            context_values: BTreeMap::new(),
            pnp_document: None,
            additional_seconds: BTreeMap::new(),
        }
    }
}

/// Whether the candidate session tokens issued earlier for an attempt stay
/// valid when a new one is issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierTokens {
    /// They stay valid until they expire.
    Kept,
    /// They are revoked, so the new one is the only one the kernel accepts.
    Revoked,
}

/// An attempt: one candidate taking a delivery.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Attempt {
    /// The attempt's identifier.
    pub id: AttemptId,
    /// The candidate taking it.
    pub candidate: CandidateId,
    /// Where it stands.
    pub state: AttemptState,
    /// When it was started, by the clock of the kernel's database. A
    /// candidate has one open attempt in a delivery at a time, so of two
    /// attempts the one started later was completed later.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// How many of its items have been presented to the candidate.
    pub items_presented: u32,
    /// How many of its items hold a response the candidate gave.
    pub items_responded: u32,
    /// The time left in each active timed unit, the test first.
    pub remaining_times: Vec<RemainingTime>,
    /// Why it is suspended, while it is and where its suspension gave a
    /// reason.
    #[serde(default)]
    pub suspension_reason: Option<SuspensionReason>,
    /// The break its candidate is on, if they are on one.
    #[serde(default, rename = "break")]
    pub current_break: Option<Break>,
}

/// A break a candidate takes from an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Break {
    /// When it started.
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// The seconds left before the kernel ends it, to the millisecond, where
    /// the delivery limits breaks.
    pub seconds_left: Option<f64>,
}

/// Why an attempt was suspended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SuspensionReason {
    /// A request of its candidate came from outside Safe Exam Browser.
    SafeExamBrowserRequired,
    /// Its candidate takes a break, which no client suspends an attempt for.
    Break,
}

/// The time left in an active timed unit of an attempt.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RemainingTime {
    /// The unit's QTI identifier: that of the test, the current test part,
    /// a section holding the current item, or its item reference.
    pub identifier: QtiIdentifier,
    /// The seconds left before the unit's maximum time elapses, to the
    /// millisecond.
    pub seconds: f64,
}

/// An entry of an attempt's activity trail.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TrailEntry {
    /// Its place in the trail, counted from 1.
    pub sequence: i64,
    /// What it records.
    pub kind: TrailKind,
    /// Who acted.
    pub actor: TrailActor,
    /// The kernel's time when it occurred.
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    /// The key of the item it concerns, as the candidate's item view gives
    /// it.
    pub item: Option<String>,
    /// The QTI identifier of the timed unit or the adaptive section it
    /// concerns.
    pub unit: Option<QtiIdentifier>,
    /// The seconds granted to the unit.
    pub seconds: Option<u32>,
    /// Why the attempt was suspended, if the suspension gave a reason, or
    /// [`SuspensionReason::Break`] where a break ended.
    pub reason: Option<SuspensionReason>,
}

/// What an entry of an activity trail records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TrailKind {
    /// The candidate was presented an item.
    ItemViewed,
    /// The candidate saved responses to an item.
    ResponseSaved,
    /// The candidate submitted an item.
    ItemSubmitted,
    /// The candidate moved to another item.
    Navigated,
    /// A client or the kernel suspended the attempt, or its candidate took a
    /// break.
    Suspended,
    /// A client resumed the attempt, or a break ended.
    Resumed,
    /// A client granted time to a timed unit.
    TimeGranted,
    /// The maximum time of a timed unit elapsed.
    TimeLimitElapsed,
    /// A stage of an adaptive section was received.
    AdaptiveStageReceived,
    /// The CAT engine of an adaptive section failed.
    CatEngineFailure,
    /// A client terminated the attempt.
    Terminated,
    /// The delivery ended, which ended the attempt.
    DeliveryEnded,
    /// The attempt was completed.
    AttemptCompleted,
    /// A kind this client does not know.
    #[serde(other)]
    Other,
}

/// Who an activity trail names as having acted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrailActor {
    /// The candidate of the attempt.
    Candidate,
    /// A client, with the API credential named.
    Credential {
        /// The credential.
        credential: CredentialId,
    },
    /// The kernel, as when a time limit elapses.
    Kernel,
}

/// Where an attempt stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AttemptState {
    /// The candidate is taking it.
    InProgress,
    /// A client suspended it; its time stands still.
    Suspended,
    /// It ended, and has a result.
    Completed,
}

/// A candidate session token: the secret with which a candidate takes part
/// in one attempt. Its `Debug` form omits the secret.
///
/// # Examples
///
/// ```
/// use provatia_kernel_client::CandidateSessionToken;
///
/// let token: CandidateSessionToken = serde_json::from_str(
///     r#"{ "token": "<candidate session token>" }"#,
/// )?;
/// assert!(!format!("{token:?}").contains("candidate session token"));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Deserialize)]
pub struct CandidateSessionToken {
    /// The token, which the candidate's requests carry as a bearer token.
    pub token: String,
}

impl fmt::Debug for CandidateSessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateSessionToken")
            .finish_non_exhaustive()
    }
}

/// An attempt, with a candidate session token for it.
#[derive(Debug, Deserialize)]
pub struct StartedAttempt {
    /// The attempt: a new one, or the candidate's open one.
    pub attempt: Attempt,
    /// A new candidate session token for it.
    pub candidate_session_token: CandidateSessionToken,
}

/// The erasure of a candidate the kernel accepted.
#[derive(Debug, Deserialize)]
pub struct Erasure {
    /// Its identifier, which the event that its data is removed names.
    pub id: ErasureId,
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
        start: &StartAttempt<'_>,
    ) -> Result<StartedAttempt, RequestError> {
        let request = self
            .post(&["deliveries", delivery.as_str(), "attempts"])
            .json(start);
        // The candidate's open attempt is answered again
        // (`docs/kernel-api/attempts.md`, "Starting an attempt").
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
            .json(&json!({ "revoke_earlier": earlier == EarlierTokens::Revoked }));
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
            .json(&json!({ "review_policy": policy }));
        self.exchange(request, MAX_BODY_BYTES, false)
            .await
            .map(drop)
    }

    /// Suspends `attempt`, in progress, which stops its time, for `reason`,
    /// which the attempt gives while it is suspended, when there is one. A
    /// request repeated with the same `idempotency_key` within 24 hours
    /// returns the attempt again. Needs the scope `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `attempt_suspended`, or the
    /// failure of the request.
    pub async fn suspend_attempt(
        &self,
        attempt: &AttemptId,
        reason: Option<SuspensionReason>,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let mut request = self.post_once(
            &["attempts", attempt.as_str(), "suspension"],
            idempotency_key,
        );
        if let Some(reason) = reason {
            request = request.json(&json!({ "reason": reason }));
        }
        self.send(request).await
    }

    /// Resumes `attempt`, suspended, whose time runs again from where it
    /// stopped. A request repeated with the same `idempotency_key` within 24
    /// hours returns the attempt again. Needs the scope `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `attempt_not_suspended`, or the
    /// failure of the request.
    pub async fn resume_attempt(
        &self,
        attempt: &AttemptId,
        idempotency_key: &str,
    ) -> Result<Attempt, RequestError> {
        let request = self.post_once(
            &["attempts", attempt.as_str(), "resumption"],
            idempotency_key,
        );
        self.send(request).await
    }

    /// Adds `seconds`, from 1 to 86,400, to the maximum time of the timed
    /// unit `unit` of `attempt`: the test, a test part, a section, or an
    /// item reference. A request repeated with the same `idempotency_key`
    /// within 24 hours returns the attempt again. Needs the scope
    /// `attempts:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, which is `invalid_request` naming
    /// `/unit` when the unit has no maximum time, or the failure of the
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
            .json(&json!({ "unit": unit.as_str(), "seconds": seconds }));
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
            .json(&json!({ "candidate": candidate }));
        self.send(request).await
    }
}
