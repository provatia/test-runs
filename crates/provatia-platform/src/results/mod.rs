//! Results: the kernel's results of the attempts that entries made. The module
//! owns the tables of `ranks`, `rescorings`, `rescoring_changes`, and
//! `right_answers`, and no other.

pub(crate) mod annulled_elsewhere;
pub(crate) mod annulments;
pub(crate) mod answers;
pub(crate) mod candidate;
pub(crate) mod choices;
pub(crate) mod corrected_content;
pub(crate) mod corrected_elsewhere;
pub(crate) mod endpoints;
pub(crate) mod export;
pub(crate) mod files;
pub(crate) mod key_confirmations;
pub(crate) mod of_attempt;
pub(crate) mod outcomes;
pub mod ranks;
pub mod releases;
mod rescored_versions;
pub mod rescoring_changes;
pub mod rescorings;
mod revisions;
pub mod right_answers;
mod standing;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, ContentDescription, DeliveryId, QtiIdentifier, QtiValue,
    RequestError, ResultQuery,
};
use serde::de::IgnoredAny;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

pub use self::standing::Standing;
pub(crate) use self::standing::{Rules, settle};
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::examinations::Examination;
use crate::examinations::entries::{self, AdmittedAttempt};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::{ATTEMPTS_A_REQUEST, if_held};
use crate::records::event_type::EventType;
use crate::records::{self, Actor, Event};
use crate::score_reports;
use crate::state::ApiState;
use crate::turns::{SharedTurn, SharedTurns, TURN_WAIT};

/// The events one statement writes at most, so that those of a large
/// examination are not all held at once. Chosen, not measured.
const EVENTS_AT_ONCE: usize = 1000;

/// Has what rests on the results of `changed`, entries each with its
/// examination, follow what `transaction` changed of them: what the event log
/// says of each, their score reports, and the ranks. The transaction holds each
/// examination against its change, and each entry, and calls this once every
/// other lock is taken.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn propagate(
    transaction: &mut PgConnection,
    changed: &[(ExaminationId, EntryId)],
) -> Result<(), sqlx::Error> {
    if changed.is_empty() {
        return Ok(());
    }
    let (examinations, entries): (BTreeSet<ExaminationId>, Vec<EntryId>) =
        changed.iter().copied().unzip();
    let examinations: Vec<ExaminationId> = examinations.into_iter().collect();
    tell(transaction, &examinations, Some(&entries)).await?;
    score_reports::queue(transaction, &entries).await?;
    ranks::make_due(transaction, &examinations).await
}

/// Has what waited while no result of `examination` counted go on, now that
/// `transaction`, which holds the examination, has ended why: what the event log
/// says of each result, the score report of each that it says something of, the
/// computation of the ranks, and the comparison of a rescoring. Each waits on
/// while another reason is left
/// ([`HeldBack`](crate::examinations::HeldBack)), whose end calls this again. It
/// is called after every other lock the transaction takes.
///
/// # Errors
///
/// Returns the database's error.
pub async fn resume(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let told = tell(transaction, &[examination], None).await?;
    score_reports::queue(transaction, &told).await?;
    ranks::make_due(transaction, &[examination]).await?;
    rescoring_changes::end_held_back(transaction, examination).await
}

/// Writes what the event log is to say of the results of `entries`, or of every
/// entry, of `examinations` ([`entries::update_told`]), and returns the entry of
/// each result that it says something of.
async fn tell(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
    entries: Option<&[EntryId]>,
) -> Result<Vec<EntryId>, sqlx::Error> {
    let told = entries::update_told(transaction, examinations, entries).await?;
    for told in told.chunks(EVENTS_AT_ONCE) {
        let events: Vec<Event> = told
            .iter()
            .map(|result| Event {
                kind: if result.was_final {
                    EventType::ResultRevised
                } else {
                    EventType::ResultFinalized
                },
                resource: result.attempt.clone(),
                state: json!({
                    "examination": result.examination,
                    "entry": result.entry,
                    "attempt": result.attempt,
                    "revision": result.revision,
                }),
            })
            .collect();
        let organization = told[0].organization;
        let actor = Actor::AssessmentPlatform;
        records::write(transaction, organization, actor, &[], &events).await?;
    }
    Ok(told.iter().map(|result| result.entry).collect())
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
    /// Its last revision, and when that was made.
    pub(crate) revision: u32,
    pub(crate) revised_at: OffsetDateTime,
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
/// each completed one with its result, taken from `results`. One whose result
/// the kernel holds no more, as of a candidate erased since it was read, is
/// left out.
pub(crate) fn numbered<Outcomes>(
    admitted: Vec<AdmittedAttempt>,
    results: &mut Results<Outcomes>,
) -> Vec<NumberedAttempt<Outcomes>> {
    admitted
        .into_iter()
        .zip(1..)
        .filter_map(|(attempt, number)| {
            let result = results.remove(&attempt.id);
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

/// Those of `admitted` that have a result, the completed ones.
pub(crate) fn with_result<'a>(
    admitted: impl IntoIterator<Item = &'a AdmittedAttempt>,
) -> Vec<&'a AdmittedAttempt> {
    let admitted = admitted.into_iter();
    admitted.filter(|attempt| attempt.completed).collect()
}

/// The versions of a test that scored results, each as the kernel describes
/// it: two while a rescoring goes on, or once it has skipped an attempt
/// (`specs/platform/rescoring` "Version that gave a score").
#[derive(Debug)]
pub(crate) struct ScoringVersions(HashMap<u32, Arc<ContentDescription>>);

impl ScoringVersions {
    /// The one that scored `result`.
    pub(crate) fn of<Outcomes>(&self, result: &TestResult<Outcomes>) -> &ContentDescription {
        self.numbered(result.scored_test_version)
    }

    /// The one numbered `version`.
    fn numbered(&self, version: u32) -> &ContentDescription {
        &self.0[&version]
    }

    /// Those numbered `scored_by`, of the test of `examination`, which is of
    /// `organization`.
    async fn describe(
        (state, client): (&ApiState, &Client),
        organization: OrganizationId,
        examination: &Examination,
        scored_by: BTreeSet<u32>,
    ) -> Result<Self, RequestError> {
        let (test, _) = examination.settings.tested();
        let mut versions = HashMap::new();
        for version in scored_by {
            let described = (state.descriptions).of_test(client, organization, (&test, version));
            versions.insert(version, described.await?);
        }
        Ok(Self(versions))
    }

    /// Whether any of them lets a review show a solution.
    pub(crate) fn show_solutions(&self) -> bool {
        (self.0.values()).any(|version| version.shows_solutions())
    }
}

/// The result of each of `named`, as [`read`] gives it, with the versions of the
/// test that scored them.
pub(crate) async fn read_described(
    reader: (&ApiState, &Client),
    organization: OrganizationId,
    examination: &Examination,
    named: &[&AdmittedAttempt],
) -> Result<(Results, ScoringVersions), ApiError> {
    let failed = |error| kernel::failure(&error);
    let rules = reader.0.kernel.rules(reader.1, organization);
    let read = read(rules, examination, named, |values| values).await;
    let results = read.map_err(failed)?;
    let scored_by = results
        .values()
        .map(|result| result.scored_test_version)
        .collect();
    let versions = ScoringVersions::describe(reader, organization, examination, scored_by).await;
    Ok((results, versions.map_err(failed)?))
}

/// The result of each of `named`, attempts of `examination`, that has one, as
/// the kernel that `rules` ask holds it now, with what `keep` gives of its
/// outcomes, read as many as a request may name at a time.
pub(crate) async fn read<Outcomes>(
    rules: Rules<'_>,
    examination: &Examination,
    named: &[&AdmittedAttempt],
    keep: impl Fn(Values) -> Outcomes,
) -> Result<Results<Outcomes>, RequestError> {
    let mut results = Results::new();
    // A draft has no delivery, and no attempt either.
    let Some(delivery) = &examination.delivery else {
        return Ok(results);
    };
    for attempts in named.chunks(ATTEMPTS_A_REQUEST) {
        let named: Vec<AttemptId> = attempts.iter().map(|attempt| attempt.id.clone()).collect();
        // The delivery is gone where the examination is being deleted.
        let read = if_held(read_pages(rules.client, delivery, &named).await)?;
        for mut result in read.into_iter().flatten() {
            let mut attempts = attempts.iter();
            let Some(attempt) = attempts.find(|attempt| attempt.id == result.attempt) else {
                continue;
            };
            let kept = TestResult {
                standing: settle(&mut result, examination, attempt, rules).await?,
                completed_at: result.completed_at,
                revision: result.revision,
                revised_at: result.revised_at,
                scored_test_version: result.scored_test_version,
                outcomes: keep(result.test_outcomes),
                unsettled: result.unsettled_outcomes,
                sections_cut_short: result.sections_cut_short,
            };
            results.insert(result.attempt, kept);
        }
    }
    Ok(results)
}

/// The results of `attempts`, of `delivery`, without their items, read a page
/// at a time: a page may end early.
async fn read_pages(
    client: &Client,
    delivery: &DeliveryId,
    attempts: &[AttemptId],
) -> Result<Vec<AttemptResult<Option<IgnoredAny>>>, RequestError> {
    let mut results = Vec::with_capacity(attempts.len());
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
        results.extend(page.data);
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
    use provatia_kernel_testing::answer;
    use provatia_service_testing::LocalServer;
    use serde_json::Value;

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
            let result = answer("AttemptResult", json!({ "attempt": attempt }));
            Json(json!({ "data": [result], "next_cursor": next }))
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
        let read = read_pages(&client, &delivery, &named).await;
        let read = read.expect("the kernel answers");
        assert!(
            read.iter().map(|result| &result.attempt).eq(&named),
            "{read:?}"
        );
    }
}
