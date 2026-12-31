//! Where the result of an attempt stands, and which of its outcomes count: the
//! one answer of every result that is read. It joins what the kernel holds of
//! the result with what the assessment platform holds of the attempt and of its
//! examination. A statement of the database that asks for final results alone,
//! as that of the ranks does, asks by `is_final` and `held_back`, which hold of
//! the same ones.

use provatia_kernel_client::{
    AttemptResult, Client, ItemResult, QtiIdentifier, RequestError, ResultStatus,
};

use super::is_target;
use crate::examinations::entries::AdmittedAttempt;
use crate::examinations::{Examination, HeldBack, ResultsReleased};
use crate::id::OrganizationId;
use crate::kernel::dependence::Dependences;

provatia_api::named_values! {
    /// Where an attempt's result stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Standing("a status of a result", "Where an attempt's result stands.") {
        /// The attempt is not completed, or the assessment platform has not
        /// learnt from the kernel yet that it is.
        InProgress = "in_progress",
        /// The result awaits the end of a rescoring of its examination.
        AwaitingRescoring = "awaiting_rescoring",
        /// The result awaits a mark.
        AwaitingMarking = "awaiting_marking",
        /// The result awaits only the cohort scores of its examination.
        AwaitingCohortScores = "awaiting_cohort_scores",
        /// The result awaits another score from outside the test, as one its
        /// CAT engine left out, which staff give, or for which it has yet to
        /// count the last answers.
        AwaitingOutcome = "awaiting_outcome",
        /// The result is final.
        Final = "final",
        /// The result is cancelled by its candidate, and not released.
        Cancelled = "cancelled",
    }
}

impl Standing {
    /// Where the result of `attempt`, of `examination`, stands, which awaits
    /// `awaited` of its test outcomes, and holds every other score where it
    /// `is_complete`.
    fn new<'o>(
        examination: &Examination,
        attempt: &AdmittedAttempt,
        awaited: impl Iterator<Item = &'o str>,
        is_complete: bool,
    ) -> Self {
        let scores = &examination.settings.cohort_scores;
        let (computed, given): (Vec<&str>, Vec<&str>) =
            awaited.partition(|outcome| is_target(outcome, scores));
        if attempt.cancelled() {
            Self::Cancelled
        } else if examination.held_back == Some(HeldBack::Rescoring) {
            Self::AwaitingRescoring
        } else if !given.is_empty() || attempt.unsettled.awaits_given {
            Self::AwaitingOutcome
        } else if attempt.unsettled.awaits_mark {
            Self::AwaitingMarking
        } else if !computed.is_empty()
            || examination.held_back.is_some()
            || attempt.unsettled.awaits_scale
        {
            Self::AwaitingCohortScores
        } else if is_complete {
            Self::Final
        } else {
            Self::AwaitingMarking
        }
    }

    /// Where the result of `attempt`, of `examination`, stands by what is kept
    /// of it here, which a release goes by: the kernel may have revised it
    /// since.
    pub(crate) fn kept(examination: &Examination, attempt: &AdmittedAttempt) -> Self {
        if !attempt.completed {
            return Self::InProgress;
        }
        // A computation over all has written its scores once it holds the
        // examination back no more, whether or not that was read here.
        let is_computed = examination.settings.results_released == ResultsReleased::ByStaff;
        let scores = &examination.settings.cohort_scores;
        let awaited = (attempt.unsettled.awaiting_outcomes.iter())
            .map(String::as_str)
            .filter(|outcome| !(is_computed && is_target(outcome, scores)));
        Self::new(
            examination,
            attempt,
            awaited,
            !attempt.unsettled.processing_stopped,
        )
    }
}

/// Where what a test says of its outcomes is read, for the results of an
/// organisation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules<'r> {
    pub(crate) client: &'r Client,
    pub(crate) organization: OrganizationId,
    pub(crate) kept: &'r Dependences,
}

/// Where `result`, that of `attempt`, of `examination`, stands, once its
/// `unsettled_outcomes` name every test outcome whose value does not count:
/// besides those that the kernel knows to rest on a score still awaited, all
/// while the examination is rescored, and where a score that it holds of an
/// item, or from elsewhere, counts no more, since any may rest on it, and,
/// where a cohort score that it holds counts no more, each cohort score and
/// what the test, as `rules` read it, makes of one.
pub(crate) async fn settle<Items>(
    result: &mut AttemptResult<Items>,
    examination: &Examination,
    attempt: &AdmittedAttempt,
    rules: Rules<'_>,
) -> Result<Standing, RequestError> {
    let scores = &examination.settings.cohort_scores;
    let none_counts = examination.held_back == Some(HeldBack::Rescoring)
        || !attempt.unsettled.reopened_items.is_empty()
        || attempt.unsettled.awaits_given;
    let is_superseded = (examination.held_back.is_some() || attempt.unsettled.awaits_scale)
        && (scores.iter()).any(|score| {
            let awaited = &mut result.awaiting_scores.iter();
            !awaited.any(|awaited| awaited.as_str() == score.target.as_str())
        });
    if none_counts {
        result.unsettled_outcomes = result.test_outcomes.keys().cloned().collect();
    } else if is_superseded {
        let (test, _) = examination.settings.tested();
        let scored_by = (&test, result.scored_test_version);
        let dependence = (rules.kept).of_test(rules.client, rules.organization, scored_by);
        let dependence = dependence.await?;
        let counts = |outcome: &QtiIdentifier| {
            !result.unsettled_outcomes.contains(outcome)
                && !(scores.iter()).any(|score| {
                    let target = score.target.as_str();
                    target == outcome.as_str() || dependence.may_rest(outcome.as_str(), target)
                })
        };
        let outcomes = result.test_outcomes.keys();
        result.unsettled_outcomes = outcomes.filter(|it| !counts(it)).cloned().collect();
    }
    let awaited = result.awaiting_scores.iter().map(QtiIdentifier::as_str);
    let is_complete = result.status == ResultStatus::Final;
    Ok(Standing::new(examination, attempt, awaited, is_complete))
}

/// Whether the scores that the kernel holds of the item `key` of the result of
/// `attempt`, of `examination`, count.
pub(super) fn item_counts(
    examination: &Examination,
    attempt: &AdmittedAttempt,
    key: &String,
) -> bool {
    examination.held_back != Some(HeldBack::Rescoring)
        && !attempt.unsettled.reopened_items.contains(key)
}

/// Has each of `items`, those of the result of `attempt`, of `examination`,
/// await its scores where those that the kernel holds count no more.
pub(super) fn settle_items(
    items: &mut [ItemResult],
    examination: &Examination,
    attempt: &AdmittedAttempt,
) {
    for item in items {
        if !item_counts(examination, attempt, &item.key) {
            item.unsettled_outcomes = item.outcomes.keys().cloned().collect();
            item.awaiting_scores.clone_from(&item.unsettled_outcomes);
        }
    }
}
