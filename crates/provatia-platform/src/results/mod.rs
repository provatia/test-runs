//! Results: the kernel's results of the attempts entries were admitted to.
//! The module owns the tables of `ranks`, `rescorings`, `rescoring_changes`,
//! and `right_answers`, and no other.

pub(crate) mod annulments;
pub(crate) mod candidate;
pub(crate) mod choices;
pub(crate) mod corrected_content;
pub(crate) mod documents;
pub(crate) mod endpoints;
pub(crate) mod export;
pub(crate) mod of_attempt;
pub(crate) mod outcomes;
pub mod ranks;
pub mod releases;
pub mod rescoring_changes;
pub mod rescorings;
mod revisions;
pub mod right_answers;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, ContentDescription, DeliveryId, QtiIdentifier, QtiValue,
    RequestError, ResultQuery, ResultStatus,
};
use time::OffsetDateTime;

use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::examinations::Examination;
use crate::examinations::entries::AdmittedAttempt;
use crate::id::OrganizationId;
use crate::kernel::{ATTEMPTS_A_REQUEST, if_held};
use crate::state::ApiState;
use crate::turns::{SharedTurn, SharedTurns, TURN_WAIT};

provatia_api::named_values! {
    /// Where an attempt's result stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Standing(
        "a status of a result",
        "Where an attempt's result stands: the attempt in progress, the result awaiting a mark, \
         awaiting only the cohort scores of its examination, awaiting another score from outside \
         the test, final, or cancelled by its candidate."
    ) {
        /// The attempt is not completed.
        InProgress = "in_progress",
        /// The result awaits a mark.
        AwaitingMarking = "awaiting_marking",
        /// The result awaits only the cohort scores of its examination.
        AwaitingCohortScores = "awaiting_cohort_scores",
        /// The result awaits another score from outside the test, as one its
        /// CAT engine left out, which staff give.
        AwaitingOutcome = "awaiting_outcome",
        /// The result is final.
        Final = "final",
        /// The result is cancelled by its candidate, and never released.
        Cancelled = "cancelled",
    }
}

impl Standing {
    /// Where `result`, of an examination that states `scores`, stands.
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
    /// `awaiting_marks`, those with a response to mark that is not settled.
    fn with_cohort_scores(
        self,
        examination: &Examination,
        attempt: &AttemptId,
        awaiting_marks: &BTreeSet<AttemptId>,
    ) -> Self {
        if self == Self::AwaitingMarking
            && !examination.settings.cohort_scores.is_empty()
            && !awaiting_marks.contains(attempt)
        {
            Self::AwaitingCohortScores
        } else {
            self
        }
    }
}

/// The test outcomes `result` awaits that none of `scores`, the cohort scores
/// of its examination, targets, as one its CAT engine left out.
pub(crate) fn left_out<'r, Items>(
    result: &'r AttemptResult<Items>,
    scores: &[CohortScore],
) -> impl Iterator<Item = &'r QtiIdentifier> {
    result
        .awaiting_scores
        .iter()
        .filter(|outcome| !is_target(outcome.as_str(), scores))
}

/// The identifier of the item reference that `key`, of an item in a result,
/// names: a number in brackets, as in `I1[2]`, tells the times apart that a
/// section with replacement selected it.
pub(crate) fn reference_of(key: &str) -> &str {
    key.split_once('[').map_or(key, |(reference, _)| reference)
}

/// Whether one of `scores` targets the test outcome `outcome`.
pub(crate) fn is_target(outcome: &str, scores: &[CohortScore]) -> bool {
    scores.iter().any(|score| score.target.as_str() == outcome)
}

/// Gives each of `results`, of `examination`, where it stands with the
/// examination's cohort scores, as [`Standing::with_cohort_scores`] does.
fn restate<Outcomes>(
    results: &mut Results<Outcomes>,
    examination: &Examination,
    awaiting_marks: &BTreeSet<AttemptId>,
) {
    for (attempt, result) in results {
        result.standing = result
            .standing
            .with_cohort_scores(examination, attempt, awaiting_marks);
    }
}

/// The values of a test's outcomes, by identifier.
type Values = BTreeMap<QtiIdentifier, QtiValue>;

/// What a list of results shows of one, or an export of it, which holds the
/// outcomes as `Outcomes`.
#[derive(Debug)]
pub(crate) struct TestResult<Outcomes = Values> {
    /// Where it stands.
    pub(crate) standing: Standing,
    /// When the attempt completed.
    pub(crate) completed_at: OffsetDateTime,
    /// The version of the test that scored it.
    pub(crate) scored_test_version: u32,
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
        settled(&self.outcomes, &self.unsettled, outcome)
    }
}

/// The value of `outcome` among `outcomes` where it holds one that stands, as
/// [`TestResult::settled`] gives it, of a result in which `unsettled` rest on
/// a score still awaited.
fn settled<'v>(
    outcomes: &'v Values,
    unsettled: &[QtiIdentifier],
    outcome: &QtiIdentifier,
) -> Option<&'v QtiValue> {
    outcomes
        .get(outcome)
        .filter(|value| !value.is_null() && !unsettled.contains(outcome))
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

/// Has `result`, that of an attempt with a reopened response
/// ([`marking::reopened`]), await its score, whatever the kernel says: it holds
/// the one given before, and any outcome of the test may rest on that.
///
/// [`marking::reopened`]: crate::marking::reopened
pub(crate) fn reopen<Items>(result: &mut AttemptResult<Items>) {
    result.status = ResultStatus::PendingExternalScoring;
    result.unsettled_outcomes = result.test_outcomes.keys().cloned().collect();
}

/// An attempt whose result is read.
#[derive(Debug, Clone)]
pub(crate) struct NamedAttempt {
    /// The attempt.
    pub(crate) id: AttemptId,
    /// Whether a response of it is reopened ([`reopen`]).
    pub(crate) is_reopened: bool,
}

impl From<&AdmittedAttempt> for NamedAttempt {
    fn from(attempt: &AdmittedAttempt) -> Self {
        Self {
            id: attempt.id.clone(),
            is_reopened: !attempt.reopened_items.is_empty(),
        }
    }
}

/// The result of each completed attempt among `admitted`, of `examination`, as
/// the kernel holds it now, read as many as a request may name at a time; one
/// the kernel holds no more is left out.
pub(crate) async fn read(
    client: &Client,
    examination: &Examination,
    admitted: impl Iterator<Item = &AdmittedAttempt>,
) -> Result<Results, RequestError> {
    read_named(client, examination, &with_result(admitted), |values| values).await
}

/// Those of `admitted` that have a result, the completed ones.
fn with_result<'a>(admitted: impl IntoIterator<Item = &'a AdmittedAttempt>) -> Vec<NamedAttempt> {
    let completed = admitted.into_iter().filter(|attempt| attempt.completed);
    completed.map(NamedAttempt::from).collect()
}

/// The versions of a test that scored results, each as the kernel describes
/// it: two while a rescoring goes on, or once it has skipped an attempt
/// (`specs/platform/rescoring` "Results while a rescoring goes on").
#[derive(Debug)]
pub(crate) struct ScoringVersions(HashMap<u32, Arc<ContentDescription>>);

impl ScoringVersions {
    /// The one that scored `result`.
    pub(crate) fn of<Outcomes>(&self, result: &TestResult<Outcomes>) -> &ContentDescription {
        &self.0[&result.scored_test_version]
    }

    /// Whether any of them lets a review show a solution.
    pub(crate) fn show_solutions(&self) -> bool {
        (self.0.values()).any(|version| version.shows_solutions())
    }
}

/// The result of each of `named`, as [`read_named`] gives it, with the versions
/// of the test that scored them.
pub(crate) async fn read_described(
    (state, client): (&ApiState, &Client),
    organization: OrganizationId,
    examination: &Examination,
    named: &[NamedAttempt],
) -> Result<(Results, ScoringVersions), ApiError> {
    let failed = |error| kernel::failure(&error);
    let read = read_named(client, examination, named, |values| values).await;
    let results = read.map_err(failed)?;
    let (test, _) = examination.settings.tested();
    let scored_by: BTreeSet<u32> = results
        .values()
        .map(|result| result.scored_test_version)
        .collect();
    let mut versions = HashMap::new();
    for version in scored_by {
        let described = (state.descriptions).of_test(client, organization, (&test, version));
        versions.insert(version, described.await.map_err(failed)?);
    }
    Ok((results, ScoringVersions(versions)))
}

/// The result of each of `named`, attempts of `examination`, that has one, as
/// [`read`] gives it, with what `keep` gives of its outcomes.
async fn read_named<Outcomes>(
    client: &Client,
    examination: &Examination,
    named: &[NamedAttempt],
    keep: impl Fn(Values) -> Outcomes,
) -> Result<Results<Outcomes>, RequestError> {
    let mut results = Results::new();
    // A draft has no delivery, and no attempt either.
    let Some(delivery) = &examination.delivery else {
        return Ok(results);
    };
    for attempts in named.chunks(ATTEMPTS_A_REQUEST) {
        let scores = &examination.settings.cohort_scores;
        let read = read_pages(client, delivery, (attempts, scores), &keep).await;
        // The delivery is gone where the examination is being deleted.
        results.extend(if_held(read)?.into_iter().flatten());
    }
    Ok(results)
}

/// The results of `attempts`, of `delivery`, read a page at a time: a page
/// may end early; its examination states `scores`. `keep` gives what is kept of
/// the outcomes of each.
async fn read_pages<Outcomes>(
    client: &Client,
    delivery: &DeliveryId,
    (attempts, scores): (&[NamedAttempt], &[CohortScore]),
    keep: impl Fn(Values) -> Outcomes,
) -> Result<Results<Outcomes>, RequestError> {
    let mut results = Results::new();
    // A list that names no attempt is of every result.
    if attempts.is_empty() {
        return Ok(results);
    }
    let named: Vec<AttemptId> = attempts.iter().map(|named| named.id.clone()).collect();
    let mut cursor = None;
    loop {
        let query = ResultQuery {
            attempts: &named,
            cursor: cursor.as_ref(),
        };
        let page = client.list_results(delivery, &query).await?;
        results.extend(page.data.into_iter().map(|mut result| {
            let mut reopened = attempts.iter().filter(|named| named.is_reopened);
            if reopened.any(|named| named.id == result.attempt) {
                reopen(&mut result);
            }
            let kept = TestResult {
                standing: Standing::of(&result, scores),
                completed_at: result.completed_at,
                scored_test_version: result.scored_test_version,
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
                    "completed_at": "2026-12-05T10:00:00Z",
                    "scored_test_version": 1,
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
        let named = ["att_1", "att_2"].map(|id| NamedAttempt {
            id: AttemptId::from(id.to_owned()),
            is_reopened: false,
        });
        let delivery = DeliveryId::from("dlv_1".to_owned());
        let read = read_pages(&client, &delivery, (&named, &[]), |values| values).await;
        let read = read.expect("the kernel answers");
        assert!(
            read.keys().eq(named.iter().map(|named| &named.id)),
            "{read:?}"
        );
    }
}
