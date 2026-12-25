//! Results: the kernel's results of the attempts entries were admitted to.
//! The module owns the tables of `ranks` and `rescorings`, and no other.

pub(crate) mod candidate;
pub mod choices;
pub(crate) mod documents;
pub(crate) mod endpoints;
pub(crate) mod export;
pub(crate) mod outcomes;
pub mod ranks;
pub(crate) mod releases;
pub mod rescorings;

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use utoipa::ToSchema;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, DeliveryId, ProblemCode, QtiIdentifier, QtiValue,
    RequestError, ResultQuery, ResultStatus, RevisionReason,
};
use time::OffsetDateTime;

use crate::api::problem::ApiError;
use crate::cohort_scoring::settings::CohortScore;
use crate::examinations::Examination;
use crate::examinations::entries::AdmittedAttempt;
use crate::id::OrganizationId;
use crate::kernel::{ATTEMPTS_A_REQUEST, REQUESTS_AT_ONCE};
use crate::state::ApiState;
use crate::turns::{SharedTurn, SharedTurns, TURN_WAIT};

provatia_api::named_values! {
    /// Where an attempt's result stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Standing(
        "a status of a result",
        "Where an attempt's result stands: the attempt in progress, the result awaiting a mark, \
         awaiting only the cohort scores of its examination, awaiting an outcome of the test that \
         its CAT engine left out, final, or cancelled by its candidate."
    ) {
        /// The attempt is not completed.
        InProgress = "in_progress",
        /// The result awaits a mark.
        AwaitingMarking = "awaiting_marking",
        /// The result awaits only the cohort scores of its examination.
        AwaitingCohortScores = "awaiting_cohort_scores",
        /// The result awaits an outcome of the test that its CAT engine left
        /// out, and that staff give in its place.
        AwaitingOutcome = "awaiting_outcome",
        /// The result is final.
        Final = "final",
        /// The result is cancelled by its candidate, and never released.
        Cancelled = "cancelled",
    }
}

impl Standing {
    /// Where `result`, of an examination that states `scores`, stands.
    #[must_use]
    pub(crate) fn of<Items>(result: &AttemptResult<Items>, scores: &[CohortScore]) -> Self {
        if result.status == ResultStatus::Final {
            Self::Final
        } else if left_out(result, scores).next().is_some() {
            Self::AwaitingOutcome
        } else {
            Self::AwaitingMarking
        }
    }

    /// Where the result of `attempt`, of `examination`, stands, which the
    /// kernel holds at `self`: one that awaits a score in an examination
    /// with cohort scores awaits those alone when `attempt` is none of
    /// `marked`, the attempts with a response to mark that is not settled.
    #[must_use]
    pub(crate) fn with_cohort_scores(
        self,
        examination: &Examination,
        attempt: &AttemptId,
        marked: &BTreeSet<AttemptId>,
    ) -> Self {
        if self == Self::AwaitingMarking
            && !examination.cohort_scores.is_empty()
            && !marked.contains(attempt)
        {
            Self::AwaitingCohortScores
        } else {
            self
        }
    }
}

/// The test outcomes `result` awaits that none of `scores`, the cohort scores
/// of its examination, targets, as those its CAT engine left out.
pub(crate) fn left_out<'r, Items>(
    result: &'r AttemptResult<Items>,
    scores: &[CohortScore],
) -> impl Iterator<Item = &'r QtiIdentifier> {
    result
        .awaiting_scores
        .iter()
        .filter(|outcome| !is_target(outcome.as_str(), scores))
}

/// Whether one of `scores` targets the test outcome `outcome`.
pub(crate) fn is_target(outcome: &str, scores: &[CohortScore]) -> bool {
    scores.iter().any(|score| score.target.as_str() == outcome)
}

/// Gives each of `results`, of `examination`, where it stands with the
/// examination's cohort scores, as [`Standing::with_cohort_scores`] does.
pub(crate) fn restate<Outcomes>(
    results: &mut Results<Outcomes>,
    examination: &Examination,
    marked: &BTreeSet<AttemptId>,
) {
    for (attempt, result) in results {
        result.standing = result
            .standing
            .with_cohort_scores(examination, attempt, marked);
    }
}

/// The values of a test's outcomes, by identifier.
pub(crate) type Values = BTreeMap<QtiIdentifier, QtiValue>;

/// What a list of results shows of one, or an export of it, which holds the
/// outcomes as `Outcomes`.
#[derive(Debug)]
pub(crate) struct TestResult<Outcomes = Values> {
    /// Where it stands.
    pub(crate) standing: Standing,
    /// When the attempt completed.
    pub(crate) completed_at: OffsetDateTime,
    /// The test's outcomes.
    pub(crate) outcomes: Outcomes,
    /// Those whose value rests on a score still awaited.
    pub(crate) unsettled: Vec<QtiIdentifier>,
    /// The QTI identifier of each adaptive section the failure of its CAT
    /// engine cut short.
    pub(crate) sections_cut_short: Vec<QtiIdentifier>,
}

impl TestResult {
    /// The value of `outcome` where it holds one that stands: none while it
    /// rests on a score still awaited, which counts as 0 until it is given.
    pub(crate) fn settled(&self, outcome: &QtiIdentifier) -> Option<&QtiValue> {
        self.outcomes
            .get(outcome)
            .filter(|value| !value.is_null() && !self.unsettled.contains(outcome))
    }
}

/// Results by attempt.
pub(crate) type Results<Outcomes = Values> = BTreeMap<AttemptId, TestResult<Outcomes>>;

/// An attempt of an entry, numbered from 1 in the order the candidate
/// started them, with its result once completed.
#[derive(Debug)]
pub(crate) struct NumberedAttempt<Outcomes = Values> {
    /// The attempt's number.
    pub(crate) number: usize,
    /// The attempt.
    pub(crate) attempt: AdmittedAttempt,
    /// Its result, once completed.
    pub(crate) result: Option<TestResult<Outcomes>>,
}

/// The attempts `admitted` of an entry, in the order they started, numbered,
/// each completed one with its result, taken from `results`, which stands
/// `cancelled` where its candidate cancelled it. One whose result the kernel
/// holds no more, as of a candidate erased since it was read, is left out.
pub(crate) fn numbered<Outcomes>(
    admitted: Vec<AdmittedAttempt>,
    results: &mut Results<Outcomes>,
) -> Vec<NumberedAttempt<Outcomes>> {
    admitted
        .into_iter()
        .zip(1..)
        .filter_map(|(attempt, number)| {
            let result = results.remove(&attempt.id).map(|mut result| {
                if attempt.cancelled() {
                    result.standing = Standing::Cancelled;
                }
                result
            });
            (result.is_some() || !attempt.completed).then_some(NumberedAttempt {
                number,
                attempt,
                result,
            })
        })
        .collect()
}

provatia_api::named_values! {
    /// Why a revision of a result was made.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Reason(
        "a reason of a revision",
        "Why a revision of a result was made: the attempt completed, a score from outside the \
         test, a mark or a cohort score, settled an outcome, an administrator corrected a score, \
         or a rescoring changed an outcome."
    ) {
        /// The attempt completed.
        Completion = "completion",
        /// A score from outside the test, a mark or a cohort score, settled
        /// an outcome.
        ExternalScore = "external_score",
        /// An administrator corrected a score.
        ExternalScoreCorrected = "external_score_corrected",
        /// A rescoring changed an outcome.
        Rescored = "rescored",
    }
}

impl From<RevisionReason> for Reason {
    fn from(reason: RevisionReason) -> Self {
        match reason {
            RevisionReason::Completion => Self::Completion,
            RevisionReason::ExternalScore => Self::ExternalScore,
            RevisionReason::ExternalScoreCorrected => Self::ExternalScoreCorrected,
            RevisionReason::Rescored => Self::Rescored,
        }
    }
}

/// A revision of a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = RevisionOfResult)]
pub(crate) struct Revision {
    /// Its number, counted from 1.
    #[schema(minimum = 1)]
    pub(crate) number: u32,
    /// Why it was made.
    pub(crate) reason: Reason,
    /// When it was made.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) revised_at: OffsetDateTime,
}

impl<Items> From<&AttemptResult<Items>> for Revision {
    /// The revision `result` is as of.
    fn from(result: &AttemptResult<Items>) -> Self {
        Self {
            number: result.revision,
            reason: result.reason.into(),
            revised_at: result.revised_at,
        }
    }
}

/// How many readings of results an instance answers at once: lists of an
/// examination's or of a candidate's, and exports, each to its end. With more
/// at once it answers no more of them in a minute, and other organisations'
/// saves take longer (design decision "Reading many results takes turns").
const TURNS: usize = 4;

/// How many of them one organisation has at once, which leaves as many to the
/// others.
const TURNS_OF_ORGANIZATION: usize = 2;

/// The turns of reading results on an instance.
pub(crate) fn turns() -> SharedTurns {
    SharedTurns::new(TURNS, TURNS_OF_ORGANIZATION)
}

/// The turn of `organization` to read results, which the reading holds to its
/// end. It is taken before the first row is read, so that a request that waits
/// holds nothing.
///
/// # Errors
///
/// Returns `temporarily_unavailable` when none was free in time.
pub(crate) async fn turn(
    state: &ApiState,
    organization: OrganizationId,
) -> Result<SharedTurn, ApiError> {
    let turn = state.result_turns.turn(organization).await;
    turn.ok_or_else(|| {
        ApiError::no_room(
            "too many results are being read; the request may be repeated",
            TURN_WAIT,
        )
    })
}

/// The result of each completed attempt among `admitted`, of `examination`, as
/// the kernel holds it now, read as many as a request may name at a time; one
/// the kernel holds no more is left out.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub(crate) async fn read(
    client: &Client,
    examination: &Examination,
    admitted: impl Iterator<Item = &AdmittedAttempt>,
) -> Result<Results, RequestError> {
    let completed: Vec<AttemptId> = admitted
        .filter(|attempt| attempt.completed)
        .map(|attempt| attempt.id.clone())
        .collect();
    read_named(client, examination, &completed, |values| values).await
}

/// The result of each of `named`, attempts of `examination`, that has one, as
/// [`read`] gives it, with what `keep` gives of its outcomes.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
async fn read_named<Outcomes>(
    client: &Client,
    examination: &Examination,
    named: &[AttemptId],
    keep: impl Fn(Values) -> Outcomes,
) -> Result<Results<Outcomes>, RequestError> {
    let mut results = Results::new();
    // A draft has no delivery, and no attempt either.
    let Some(delivery) = &examination.delivery else {
        return Ok(results);
    };
    for attempts in named.chunks(ATTEMPTS_A_REQUEST) {
        let scores = &examination.cohort_scores;
        match read_pages(client, delivery, (attempts, scores), &keep).await {
            Ok(read) => results.extend(read),
            // The examination is being deleted, and its delivery is gone.
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(results)
}

/// The results of `attempts`, of `delivery`, read a page at a time: a page
/// may end early; its examination states `scores`.
/// `keep` gives what is kept of the
/// outcomes of each.
async fn read_pages<Outcomes>(
    client: &Client,
    delivery: &DeliveryId,
    (attempts, scores): (&[AttemptId], &[CohortScore]),
    keep: impl Fn(Values) -> Outcomes,
) -> Result<Results<Outcomes>, RequestError> {
    let mut results = Results::new();
    // A list that names no attempt is of every result.
    if attempts.is_empty() {
        return Ok(results);
    }
    let mut cursor = None;
    loop {
        let query = ResultQuery {
            attempts,
            cursor: cursor.as_ref(),
        };
        let page = client.list_results(delivery, &query).await?;
        results.extend(page.data.into_iter().map(|result| {
            let kept = TestResult {
                standing: Standing::of(&result, scores),
                completed_at: result.created_at,
                outcomes: keep(result.test_outcomes),
                unsettled: result.unsettled_outcomes,
                sections_cut_short: result.sections_cut_short,
            };
            (result.attempt, kept)
        }));
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(results);
        }
    }
}

/// Every revision of `result`, the current result of `attempt`, in order.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
pub(crate) async fn revisions_of(
    client: &Client,
    attempt: &AttemptId,
    result: &AttemptResult,
) -> Result<Vec<Revision>, RequestError> {
    let mut revisions: Vec<Revision> = stream::iter(1..result.revision)
        .map(async |number| {
            let earlier = client.get_result_revision(attempt, number).await?;
            Ok::<_, RequestError>(Revision::from(&earlier))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await?;
    revisions.push(Revision::from(result));
    Ok(revisions)
}

#[cfg(test)]
mod tests {
    use std::future;

    use axum::extract::RawQuery;
    use axum::routing::get;
    use axum::{Json, Router};
    use provatia_kernel_client::{ApiCredential, KernelUrl};
    use provatia_service_testing::LocalServer;
    use serde_json::{Value, json};

    use super::*;

    /// A page of the kernel may end before it holds every attempt named.
    #[tokio::test]
    async fn the_results_of_named_attempts_are_read_from_every_page_of_them() {
        let page = async |RawQuery(query): RawQuery| -> Json<Value> {
            let (attempt, next) = if query.unwrap_or_default().contains("cursor=next") {
                ("att_2", None)
            } else {
                ("att_1", Some("next"))
            };
            Json(json!({
                "data": [{
                    "id": "res_1",
                    "attempt": attempt,
                    "delivery": "dlv_1",
                    "candidate": "learner",
                    "status": "final",
                    "revision": 1,
                    "reason": "completion",
                    "revised_at": "2026-12-05T10:00:00Z",
                    "created_at": "2026-12-05T10:00:00Z",
                    "test_outcomes": {},
                }],
                "next_cursor": next,
            }))
        };
        let app = Router::new().route("/v1/deliveries/{delivery}/results", get(page));
        let kernel = LocalServer::start(future::ready(app)).await;
        let client = Client::new(
            KernelUrl::new(kernel.url().clone()).expect("a base URL"),
            ApiCredential::new(format!(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
                "0f".repeat(32)
            ))
            .expect("an API credential"),
        );
        let named = ["att_1", "att_2"].map(|id| AttemptId::from(id.to_owned()));
        let delivery = DeliveryId::from("dlv_1".to_owned());
        let read = read_pages(&client, &delivery, (&named, &[]), |values| values).await;
        let read = read.expect("the kernel answers");
        assert!(read.keys().eq(&named), "{read:?}");
    }
}
