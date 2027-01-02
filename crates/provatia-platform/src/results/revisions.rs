//! How a result came about: each revision of it, what made it, and what it
//! made of the test's outcomes, as the kernel keeps them. The assessment
//! platform keeps no copy, which would lack what another client of the kernel
//! changed.

use std::collections::BTreeMap;

use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_kernel_client::{
    AttemptId, AttemptResult, Client, ContentDescription, ItemInAnnulment, OutcomeScore,
    QtiIdentifier, QtiValue, RequestError, RevisionChange, ScoredItem,
};
use serde::Serialize;
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::annulments::{self, AnnulledItem};
use super::candidate::{CandidateOutcome, outcomes_for_candidates};
use super::rescored_versions::{AskedRescorings, RescoringOfResult};
use crate::cohort_scoring;
use crate::content::outcome_labels::label_of;
use crate::id::ResponseToMarkId;
use crate::kernel::REQUESTS_AT_ONCE;

provatia_api::named_values! {
    /// What made a revision of a result.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum RevisionKind("a kind of revision", "What made a revision of a result.") {
        /// The attempt completed.
        Completion = "completion",
        /// The marks of a response settled it.
        Mark = "mark",
        /// A score of a settled response was corrected.
        Correction = "correction",
        /// A score from outside the test was given.
        OutcomeGiven = "outcome_given",
        /// The cohort scores were computed.
        CohortScores = "cohort_scores",
        /// A rescoring changed an outcome.
        Rescored = "rescored",
        /// The CAT engine of an adaptive section counted the last answers.
        LastReport = "last_report",
    }
}

/// A revision of a result.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
#[schema(as = RevisionOfResult)]
pub(crate) struct Revision {
    /// Its number, counted from 1.
    #[schema(minimum = 1)]
    number: u32,
    /// What made it.
    kind: RevisionKind,
    /// When it was made: the `completion`, when the attempt completed.
    #[serde(with = "time::serde::rfc3339")]
    revised_at: OffsetDateTime,
    /// Who gave the scores of one that is `outcome_given`: the identifier of
    /// a staff member or of a platform credential, or what another client of
    /// the kernel calls who gave them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    given_by: Option<String>,
    /// Why, as they wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reason: Option<String>,
    /// The response to mark whose score it replaced, of a `correction`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    response: Option<ResponseToMarkId>,
    /// Each outcome it was given from outside: of the test, or of the question
    /// of `response`, without a label.
    given: Vec<OutcomeChange>,
    /// Each other outcome candidates read whose value it changed; none of the
    /// first revision.
    changed: Vec<OutcomeChange>,
    /// Each question annulled that the candidate has the points of since.
    annulled: Vec<AnnulledItem>,
    /// Each rescoring that put another version of a question or of the test in
    /// place, of one that is `rescored`.
    rescorings: Vec<RescoringOfResult>,
}

/// An outcome of the test, or of a question, before and after a change of a
/// result.
#[derive(Debug, PartialEq, Serialize, ToSchema)]
pub(super) struct OutcomeChange {
    /// The outcome's identifier, such as `SCORE`.
    pub(super) identifier: String,
    /// What the test says it means, its `interpretation`, when it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(super) label: Option<String>,
    /// Its value before, in the JSON binding of QTI values; absent where it
    /// had none, or one that rested on a score still awaited.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = provatia_api::QtiValue, required = false, nullable = false)]
    pub(super) before: Option<Value>,
    /// Its value after, as `before`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = provatia_api::QtiValue, required = false, nullable = false)]
    pub(super) after: Option<Value>,
}

/// The values a result holds: none that rests on a score still awaited, which
/// counts as 0 until it is given.
type Held<'r> = BTreeMap<&'r QtiIdentifier, &'r QtiValue>;

/// The revisions of the result of `attempt` before the one numbered `end`, in
/// order.
pub(super) async fn read_before(
    client: &Client,
    attempt: &AttemptId,
    end: u32,
) -> Result<Vec<AttemptResult<Vec<ScoredItem>>>, RequestError> {
    stream::iter(1..end)
        .map(|number| client.get_result_revision(attempt, number))
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
}

/// What a candidate read of each score of a result, by its outcome: `None` of
/// one that was awaited.
type Read = BTreeMap<String, Option<CandidateOutcome>>;

/// When what a candidate reads of a score, its value, its bounds, or the least
/// that passes, last became another after `since`, by what each of `revisions`,
/// those of a result in order, had them read from when it was made; `None`
/// where it never did. A score that takes the place of an awaited one corrects
/// nothing, and one that comes or goes where none was awaited does.
pub(super) fn last_correction(
    revisions: impl IntoIterator<Item = (OffsetDateTime, Vec<CandidateOutcome>)>,
    since: OffsetDateTime,
) -> Option<OffsetDateTime> {
    let mut revisions = revisions.into_iter();
    let (_, first) = revisions.next()?;
    let mut stood = by_outcome(first);
    let mut corrected = None;
    for (revised_at, outcomes) in revisions {
        let mut now = by_outcome(outcomes);
        let is_corrected = stood.keys().chain(now.keys()).any(|outcome| {
            let (before, after) = (stood.get(outcome), now.get(outcome));
            before != after && before != Some(&None) && after != Some(&None)
        });
        if is_corrected && revised_at > since {
            corrected = Some(revised_at);
        }
        // One that is awaited anew is compared with what it was before.
        for (outcome, awaited) in now.iter_mut().filter(|(_, score)| score.is_none()) {
            *awaited = stood.remove(outcome).flatten();
        }
        stood = now;
    }
    corrected
}

/// Each of `outcomes`, what a candidate reads of a result, that has a value or
/// awaits one, without its label, which says nothing of the score.
fn by_outcome(outcomes: Vec<CandidateOutcome>) -> Read {
    let told = outcomes
        .into_iter()
        .filter(|outcome| outcome.value.is_none() || outcome.has_value());
    told.map(|mut outcome| {
        outcome.label = None;
        let identifier = outcome.identifier.clone();
        (identifier, outcome.value.is_some().then_some(outcome))
    })
    .collect()
}

/// Every revision of `current`, a result of the test `described` describes,
/// whose earlier ones are `earlier`, in order, with the questions annulled that
/// each is the first to hold, by who of `asked` annulled them, and with
/// `rescorings`, those that each took in, by its number.
pub(super) fn list<Items>(
    (earlier, current): (&[AttemptResult<Vec<ScoredItem>>], &AttemptResult<Items>),
    described: &ContentDescription,
    asked: &AskedRescorings,
    mut rescorings: BTreeMap<u32, Vec<RescoringOfResult>>,
) -> Vec<Revision> {
    let mut taken_in = |number| rescorings.remove(&number).unwrap_or_default();
    let read = outcomes_for_candidates(described);
    let mut before = Held::new();
    let mut annulled: &[ItemInAnnulment] = &[];
    let mut items: &[ScoredItem] = &[];
    let mut revisions = Vec::with_capacity(earlier.len() + 1);
    for result in earlier {
        let after = held(result);
        revisions.push(Revision {
            annulled: annulments::first_held(asked, result, annulled),
            rescorings: taken_in(result.revision),
            ..revision(result, (&before, &after), items, &read, described)
        });
        before = after;
        annulled = &result.annulled_items;
        items = &result.items;
    }
    revisions.push(Revision {
        annulled: annulments::first_held(asked, current, annulled),
        rescorings: taken_in(current.revision),
        ..revision(current, (&before, &held(current)), items, &read, described)
    });
    revisions
}

/// The values `result` holds.
fn held<Items>(result: &AttemptResult<Items>) -> Held<'_> {
    result
        .test_outcomes
        .iter()
        .filter(|(outcome, value)| !value.is_null() && !result.unsettled_outcomes.contains(outcome))
        .collect()
}

/// The value that `score` takes the place of in `items`, those of the revision
/// before; `None` of one that was awaited.
fn replaced(score: &OutcomeScore, items: &[ScoredItem]) -> Option<Value> {
    let item = (items.iter()).find(|item| Some(&item.key) == score.key.as_ref())?;
    let value = item.outcomes.get(&score.outcome)?;
    (!item.awaiting_scores.contains(&score.outcome)).then(|| value.0.clone())
}

/// The revision `result` is as of, which made the values `after` of `before`
/// and followed one of `items`, where candidates read the outcomes `read`.
fn revision<Items>(
    result: &AttemptResult<Items>,
    (before, after): (&Held<'_>, &Held<'_>),
    items: &[ScoredItem],
    read: &[(QtiIdentifier, Option<String>)],
    described: &ContentDescription,
) -> Revision {
    let change_of = |outcome: &QtiIdentifier| OutcomeChange {
        identifier: outcome.as_str().to_owned(),
        label: described.outcome(outcome.as_str()).and_then(label_of),
        before: before.get(outcome).map(|value| value.0.clone()),
        after: after.get(outcome).map(|value| value.0.clone()),
    };
    let mut revision = Revision {
        number: result.revision,
        kind: RevisionKind::Completion,
        revised_at: result.revised_at,
        given_by: None,
        reason: None,
        response: None,
        given: Vec::new(),
        changed: Vec::new(),
        annulled: Vec::new(),
        rescorings: Vec::new(),
    };
    match &result.change {
        None => {
            return Revision {
                revised_at: result.completed_at,
                ..revision
            };
        }
        Some(RevisionChange::Rescoring { .. }) => revision.kind = RevisionKind::Rescored,
        Some(RevisionChange::LastReport { .. }) => revision.kind = RevisionKind::LastReport,
        Some(RevisionChange::ExternalScore {
            scorer,
            explanation,
            scores,
        }) => {
            let of_the_test = scores.iter().filter(|score| score.key.is_none());
            revision.given = of_the_test.map(|score| change_of(&score.outcome)).collect();
            revision.kind = if scorer == cohort_scoring::SCORER {
                RevisionKind::CohortScores
            } else if !revision.given.is_empty() {
                revision.given_by = Some(scorer.clone());
                revision.reason.clone_from(explanation);
                RevisionKind::OutcomeGiven
            } else if explanation.is_some() {
                revision.response = scorer.parse().ok();
                revision.given = (scores.iter())
                    .map(|score| OutcomeChange {
                        identifier: score.outcome.as_str().to_owned(),
                        label: None,
                        before: replaced(score, items),
                        after: Some(score.value.0.clone()),
                    })
                    .collect();
                RevisionKind::Correction
            } else {
                RevisionKind::Mark
            };
        }
    }
    // A correction gives the outcomes of a question, which the test may name too.
    let of_the_test = revision.kind != RevisionKind::Correction;
    let is_given = |outcome: &QtiIdentifier| {
        let mut given = revision.given.iter();
        of_the_test && given.any(|given| given.identifier == outcome.as_str())
    };
    revision.changed = read
        .iter()
        .map(|(outcome, _)| outcome)
        .filter(|outcome| !is_given(outcome) && before.get(outcome) != after.get(outcome))
        .map(change_of)
        .collect();
    revision
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use time::Duration;

    use super::*;

    /// `SCORE` as a candidate reads it where 40 is its greatest value: `value`,
    /// NULL while it is awaited, and the least that passes.
    fn score(value: Option<f64>, pass_score: Option<f64>) -> CandidateOutcome {
        let read = json!({
            "identifier": "SCORE", "value": value.map(|value| json!({ "base": { "float": value } })),
            "maximum": 40.0, "pass_score": pass_score,
        });
        serde_json::from_value(read).expect("an outcome")
    }

    /// Which of `revisions`, made a minute after each other, with the release
    /// after the first, corrected a result last.
    fn last_corrected(revisions: &[&[CandidateOutcome]]) -> Option<i64> {
        let minute = |place: usize| {
            let minutes = i64::try_from(place).expect("a few");
            OffsetDateTime::UNIX_EPOCH + Duration::minutes(minutes)
        };
        let made = revisions.iter().enumerate();
        let made = made.map(|(place, read)| (minute(place), read.to_vec()));
        last_correction(made, minute(0)).map(|at| at.unix_timestamp() / 60)
    }

    /// platform/results-release#Pass mark moved after the release
    #[test]
    fn a_pass_mark_that_moves_corrects_a_score_that_stays() {
        let [of_78, of_79] = [78.0, 79.0].map(|least| [score(Some(86.29), Some(least))]);
        let without = [score(Some(86.29), None)];

        assert_eq!(last_corrected(&[&of_78, &of_79]), Some(1));
        assert_eq!(last_corrected(&[&without, &of_78]), Some(1));
        assert_eq!(last_corrected(&[&of_78, &of_79, &of_79]), Some(1));
        assert_eq!(last_corrected(&[&of_78, &of_78]), None);
    }

    /// platform/results-release#Mark that comes after the release
    /// platform/results-release#Score that nobody awaited
    #[test]
    fn a_score_corrects_a_result_where_it_comes_or_goes_unless_it_was_awaited() {
        let [awaited, three, four] = [None, Some(3.0), Some(4.0)].map(|value| [score(value, None)]);
        let none: [CandidateOutcome; 0] = [];

        assert_eq!(last_corrected(&[&awaited, &three]), None);
        assert_eq!(last_corrected(&[&awaited, &none]), None);
        assert_eq!(last_corrected(&[&none, &awaited, &three]), None);
        assert_eq!(last_corrected(&[&none, &three]), Some(1));
        assert_eq!(last_corrected(&[&three, &none]), Some(1));
        assert_eq!(last_corrected(&[&three, &awaited, &three]), None);
        assert_eq!(last_corrected(&[&three, &awaited, &four]), Some(2));
    }
}
