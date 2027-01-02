//! What a computation of an examination's cohort scores writes, from the
//! results of its completed attempts, or why it is refused
//! (`specs/platform/cohort-scoring`). It reads and writes nothing itself.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{
    AttemptId, AttemptResult, ItemId, QtiIdentifier, QtiValue, ScoredItem,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use super::estimates::{self, AnsweredItem, Scale};
use super::settings::Structure;
use crate::decimals::settled;
use crate::id::EntryId;
use crate::results::reference_of;

/// The item outcome whose greatest value makes an item correct.
pub(super) const SCORE: &str = "SCORE";

provatia_api::named_values! {
    /// Why a computation of cohort scores wrote no score.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Refusal(
        "a refusal of cohort scores",
        "Why a computation of an examination's cohort scores wrote no score."
    ) {
        /// A score of the whole test covers no completed attempt.
        NoCompletedAttempts = "no_completed_attempts",
        /// The source of a standardised score is NULL in the attempt the
        /// refusal names, or rests on a score that it still awaits.
        SourceMissing = "source_missing",
    }
}

/// A refused computation: why, and the attempt it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// Why.
    pub(crate) refusal: Refusal,
    /// The attempt that it names.
    pub(crate) attempt: Option<AttemptId>,
}

impl Refused {
    /// A refusal that names nothing.
    const fn of(refusal: Refusal) -> Self {
        Self {
            refusal,
            attempt: None,
        }
    }

    /// A refusal that names `attempt`.
    fn naming(refusal: Refusal, attempt: &AttemptId) -> Self {
        Self {
            refusal,
            attempt: Some(attempt.clone()),
        }
    }
}

/// A completed attempt of the examination, with its result.
#[derive(Debug)]
pub struct Completed {
    /// The entry it was made by.
    pub entry: EntryId,
    /// When it started.
    pub started_at: OffsetDateTime,
    /// Whether staff terminated it, so that it shapes no scale.
    pub terminated: bool,
    /// Its result, with the scores of its items.
    pub result: AttemptResult<Vec<ScoredItem>>,
}

/// What the abilities of an examination read of its items, beside what each
/// attempt was given for them.
#[derive(Debug, Default)]
pub struct Items {
    /// The greatest `SCORE` that a version of an item declares, by the item and
    /// the number of the version.
    pub greatest: HashMap<(ItemId, u32), f64>,
    /// The item of each item reference of the test, which tells whether one
    /// that a candidate never opened is annulled.
    pub of_references: HashMap<String, ItemId>,
}

/// A score to write to an attempt.
#[derive(Debug, Clone, PartialEq)]
pub struct Written<'a> {
    /// The attempt.
    pub attempt: &'a AttemptId,
    /// The entity tag of its result as read.
    pub(crate) read: &'a str,
    /// The test outcome.
    pub(crate) outcome: &'a str,
    /// The value, or `None` for NULL, which settles the outcome of an
    /// attempt the score does not cover.
    pub value: Option<f64>,
}

/// What a computation gives.
#[derive(Debug, Default)]
pub struct Computed<'a> {
    /// The scores to write.
    pub written: Vec<Written<'a>>,
    /// The scale they are of.
    pub(crate) scale: Spreads,
    /// The entries one of whose scores lies beyond a bound of its outcome, and
    /// is that bound instead.
    pub(crate) bounded: BTreeSet<EntryId>,
}

/// The scale of a computation: for each cohort score, in order, how its source
/// spreads over the cohort; `None` for an ability, which rests on no other
/// attempt.
pub type Spreads = Vec<Option<Spread>>;

/// How the source of a standardised score spreads over its cohort.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    /// How many candidates the cohort has.
    pub(crate) candidates: u32,
    /// The mean and the standard deviation; `None` where it is equal
    /// throughout.
    pub(crate) mean_and_deviation: Option<(f64, f64)>,
}

/// The bounds an outcome declares, its normal minimum and maximum.
pub(crate) type Bounds = (Option<f64>, Option<f64>);

/// The completed attempts of an examination, as its cohort scores read them.
/// The result of an attempt holds every outcome of every item, a megabyte
/// where 160 items have four each, so a cohort keeps what the scores read of
/// it alone, and holds an examination of any size.
#[derive(Debug)]
pub struct Cohort<'a> {
    /// Each score, with the item references of the test part or section that it
    /// names, if it names one.
    scores: Vec<(&'a CohortScore, Option<HashSet<String>>)>,
    attempts: Vec<Attempt>,
}

/// What the cohort scores read of a completed attempt.
#[derive(Debug)]
struct Attempt {
    id: AttemptId,
    entry: EntryId,
    started_at: OffsetDateTime,
    terminated: bool,
    /// The entity tag of its result as read.
    read: String,
    /// What each score reads, at its position.
    of_scores: Box<[Read]>,
}

impl Attempt {
    /// Why a score is refused for it, the first of them.
    fn refused(&self) -> Option<&Refused> {
        self.of_scores.iter().find_map(|read| match &read.basis {
            Some(Err(refused)) => Some(&**refused),
            _ => None,
        })
    }

    /// Whether its result holds a score that an earlier computation wrote: a
    /// target that awaits one holds the value it starts with.
    fn holds_score(&self) -> bool {
        (self.of_scores.iter()).any(|read| read.held.is_some() && !read.awaits)
    }
}

/// What one cohort score reads of a completed attempt.
#[derive(Debug)]
struct Read {
    /// The source of a standardised score, or the ability its items give,
    /// unless either is refused; `None` where the score does not cover the
    /// attempt, or its ability has no item, as an annulment may leave it.
    basis: Option<Result<f64, Box<Refused>>>,
    /// The value that its target holds.
    held: Option<f64>,
    /// Whether its target awaits a score.
    awaits: bool,
}

impl<'a> Cohort<'a> {
    /// The cohort of `scores`, without an attempt. `structure` is the
    /// test's, which names the items of a test part or section.
    #[must_use]
    pub fn new(scores: &'a [CohortScore], structure: Option<&Structure>) -> Self {
        let items_of = |score: &CohortScore| {
            score.items_of.as_ref().map(|part| {
                structure
                    .and_then(|structure| structure.parts.get(part.as_str()).cloned().flatten())
                    .unwrap_or_default()
            })
        };
        Self {
            scores: scores
                .iter()
                .map(|score| (score, items_of(score)))
                .collect(),
            attempts: Vec::new(),
        }
    }

    /// Adds `completed`, whose items `items` describes.
    pub fn add(&mut self, completed: Completed, items: &Items) {
        let result = completed.result;
        let of_scores = self
            .scores
            .iter()
            .map(|(score, within)| {
                let target = score.target.as_str();
                Read {
                    basis: basis(score, within.as_ref(), &result, items),
                    held: result.test_outcomes.get(target).and_then(QtiValue::number),
                    awaits: result
                        .awaiting_scores
                        .iter()
                        .any(|awaiting| awaiting.as_str() == target),
                }
            })
            .collect();
        self.attempts.push(Attempt {
            id: result.attempt,
            entry: completed.entry,
            started_at: completed.started_at,
            terminated: completed.terminated,
            read: result.etag,
            of_scores,
        });
    }

    /// Leaves out each entry with an attempt that a score would be refused
    /// for, and that `may_wait`, unless a result of the entry holds a score,
    /// and returns them with the refusal for the first such attempt; `None`
    /// where there is none, or nobody would be left.
    pub(super) fn leave_out_refused(
        &mut self,
        may_wait: impl Fn(&AttemptId) -> bool,
    ) -> Option<(Vec<EntryId>, Refused)> {
        let holding: BTreeSet<EntryId> = (self.attempts.iter())
            .filter(|attempt| attempt.holds_score())
            .map(|attempt| attempt.entry)
            .collect();
        let refused: Vec<(&Attempt, &Refused)> = (self.attempts.iter())
            .filter(|attempt| may_wait(&attempt.id) && !holding.contains(&attempt.entry))
            .filter_map(|attempt| Some((attempt, attempt.refused()?)))
            .collect();
        let (_, first) = refused.iter().min_by_key(|(attempt, _)| &attempt.id)?;
        let first = Refused::clone(first);
        let entries: BTreeSet<EntryId> = refused.iter().map(|(attempt, _)| attempt.entry).collect();
        let is_left = |attempt: &Attempt| !entries.contains(&attempt.entry);
        if !self.attempts.iter().any(is_left) {
            return None;
        }
        self.attempts.retain(is_left);
        Some((entries.into_iter().collect(), first))
    }

    /// What the scores write to the attempts, by the scale `standing`, or else
    /// by the one that these attempts give. A value beyond what the target of
    /// its score declares, in `bounds` at the position of the score, is written
    /// as the bound. An attempt outside the test part or section that a score
    /// names is written NULL, and so is every attempt where nobody was given it.
    ///
    /// Left out is each value that the result holds already, its outcome
    /// awaiting no score, so that a computation repeated after one that ended
    /// half-way writes only what the first did not.
    ///
    /// # Errors
    ///
    /// Refuses as `specs/platform/cohort-scoring` "Refused computation"
    /// states, for the first score, in order, that is refused, and the first
    /// attempt it is refused for.
    pub fn compute(
        &mut self,
        bounds: &[Bounds],
        standing: Option<&Spreads>,
    ) -> Result<Computed<'_>, Refused> {
        self.attempts
            .sort_unstable_by(|one, other| one.id.cmp(&other.id));
        let mut computed = Computed::default();
        for (index, (score, within)) in self.scores.iter().enumerate() {
            let mut covered = Vec::new();
            for attempt in &self.attempts {
                if let Some(basis) = &attempt.of_scores[index].basis {
                    covered.push((attempt, basis.clone().map_err(|refused| *refused)?));
                }
            }
            // A test part or section that nobody was given, such as a subject
            // nobody chose, leaves each attempt NULL; an examination that
            // nobody took is refused.
            if self.attempts.is_empty() && within.is_none() {
                return Err(Refused::of(Refusal::NoCompletedAttempts));
            }
            let spread = match (score.method, standing) {
                (Method::Irt2pl, _) => None,
                (Method::Standardised, Some(standing)) => standing.get(index).copied().flatten(),
                (Method::Standardised, None) => Some(spread(&covered)),
            };
            // How many standard deviations the source of each lies from the
            // mean: 0 where it is equal throughout the cohort.
            let around = spread.and_then(|spread| spread.mean_and_deviation);
            let mut deviations = covered.iter().map(|(_, basis)| match score.method {
                Method::Standardised => {
                    around.map_or(0.0, |(mean, deviation)| (basis - mean) / deviation)
                }
                Method::Irt2pl => *basis,
            });
            let scale = Scale::from(*score);
            let (minimum, maximum) = bounds.get(index).copied().unwrap_or_default();
            for attempt in &self.attempts {
                let read = &attempt.of_scores[index];
                let deviations = read.basis.as_ref().and_then(|_| deviations.next());
                let on_scale = deviations.map(|deviations| scale.at(deviations));
                let value = on_scale.map(|value| {
                    let raised = value.max(minimum.unwrap_or(value));
                    raised.min(maximum.unwrap_or(raised))
                });
                if value != on_scale {
                    computed.bounded.insert(attempt.entry);
                }
                if read.awaits || read.held != value {
                    computed.written.push(Written {
                        attempt: &attempt.id,
                        read: &attempt.read,
                        outcome: score.target.as_str(),
                        value,
                    });
                }
            }
            computed.scale.push(spread);
        }
        Ok(computed)
    }
}

/// How the source spreads over the cohort, the last of `covered` that each entry
/// started, but for those that staff terminated.
fn spread(covered: &[(&Attempt, f64)]) -> Spread {
    let mut last: Vec<_> = covered.iter().collect();
    last.sort_by_key(|(attempt, _)| (attempt.entry, Reverse(attempt.started_at)));
    last.dedup_by_key(|(attempt, _)| attempt.entry);
    let cohort: Vec<f64> = last
        .into_iter()
        .filter(|(attempt, _)| !attempt.terminated)
        .map(|(_, source)| *source)
        .collect();
    Spread {
        candidates: u32::try_from(cohort.len()).unwrap_or(u32::MAX),
        mean_and_deviation: estimates::mean_and_deviation(&cohort),
    }
}

/// What `score` is computed from in `result`: its source, or the ability that
/// the items of `within` give, or those of the whole test, as `items` describes
/// them; `None` where the attempt was given no item of `within`, or none of an
/// ability.
fn basis(
    score: &CohortScore,
    within: Option<&HashSet<String>>,
    result: &AttemptResult<Vec<ScoredItem>>,
    items: &Items,
) -> Option<Result<f64, Box<Refused>>> {
    let mut given = given(result, within).peekable();
    if within.is_some() && given.peek().is_none() {
        return None;
    }
    match score.method {
        Method::Standardised => {
            let source = score
                .source
                .as_ref()
                .expect("a standardised score has a source");
            let is = |outcome: &QtiIdentifier| outcome.as_str() == source.as_str();
            (result.test_outcomes)
                .get(source.as_str())
                .filter(|_| !result.unsettled_outcomes.iter().any(is))
                .and_then(QtiValue::number)
                .map(settled)
                .ok_or_else(|| Box::new(Refused::naming(Refusal::SourceMissing, &result.attempt)))
                .into()
        }
        Method::Irt2pl => {
            let (Some(discrimination), Some(difficulty)) =
                (&score.discrimination, &score.difficulty)
            else {
                unreachable!("an ability has its two parameters");
            };
            let answered: Vec<AnsweredItem> = given
                .filter(|item| !item.is_annulled(result, items))
                .filter_map(|item| {
                    item.answered(discrimination.as_str(), difficulty.as_str(), items)
                })
                .collect();
            (!answered.is_empty()).then(|| Ok(estimates::ability(&answered)))
        }
    }
}

/// An item that an attempt was given.
struct Given<'a> {
    key: &'a str,
    outcomes: &'a BTreeMap<QtiIdentifier, QtiValue>,
    /// The item with the number of the version that scored it, where its
    /// candidate opened it.
    opened: Option<(&'a ItemId, u32)>,
}

/// The items the attempt of `result` was given of `within`, or of the whole
/// test: those its candidate opened, and those they never did (design decision
/// "An ability counts every question given, by the parameters the items
/// state"). An item that a rule passed over is in neither list of the result,
/// and one that a selection or an adaptive section did not take is none of the
/// attempt's.
fn given<'a>(
    result: &'a AttemptResult<Vec<ScoredItem>>,
    within: Option<&'a HashSet<String>>,
) -> impl Iterator<Item = Given<'a>> {
    let opened = result.items.iter().map(|item| Given {
        key: &item.key,
        outcomes: &item.outcomes,
        opened: Some((&item.item, item.scored_version)),
    });
    let unopened = result.unopened_items.iter().flatten();
    opened
        .chain(unopened.map(|(key, outcomes)| Given {
            key,
            outcomes,
            opened: None,
        }))
        .filter(move |item| within.is_none_or(|within| within.contains(reference_of(item.key))))
}

impl Given<'_> {
    /// Whether the item is annulled in `result`, so that its `SCORE` tells
    /// nothing of the candidate.
    fn is_annulled(&self, result: &AttemptResult<Vec<ScoredItem>>, items: &Items) -> bool {
        let of_reference = || items.of_references.get(reference_of(self.key));
        let item = self.opened.map(|(item, _)| item).or_else(of_reference);
        item.is_some_and(|item| {
            let mut annulled = result.annulled_items.iter();
            annulled.any(|annulled| annulled.item == *item)
        })
    }

    /// The item as one of an ability whose parameters are the outcomes
    /// `discrimination` and `difficulty`, which hold their default values;
    /// `None` where it declares neither. The publication and each rescoring
    /// refuse one that gives either no number.
    fn answered(
        &self,
        discrimination: &str,
        difficulty: &str,
        items: &Items,
    ) -> Option<AnsweredItem> {
        let number = |outcome: &str| self.outcomes.get(outcome).and_then(QtiValue::number);
        let is_right = |(item, version): (&ItemId, u32)| {
            let greatest = items.greatest.get(&(item.clone(), version));
            let reached = number(SCORE).zip(greatest);
            reached.is_some_and(|(score, greatest)| settled(score) >= settled(*greatest))
        };
        Some(AnsweredItem {
            discrimination: number(discrimination)?,
            difficulty: number(difficulty)?,
            correct: self.opened.is_some_and(is_right),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use provatia_kernel_client::ItemInAnnulment;
    use provatia_kernel_testing::answer;
    use serde_json::{Value, json};

    use super::*;

    fn float(value: f64) -> Value {
        json!({ "base": { "float": value } })
    }

    /// A completed attempt of the entry numbered `entry`, started `order`
    /// minutes into the window, whose result holds `test_outcomes`, of which
    /// `PU_STD` awaits its score, and `items`, each a key and its outcomes.
    fn completed(
        entry: u128,
        order: i64,
        test_outcomes: &Value,
        items: &[(&str, Value)],
    ) -> Completed {
        let items: Vec<Value> = items
            .iter()
            .map(|(key, outcomes)| {
                json!({ "key": key, "item": format!("itm_{key}"), "outcomes": outcomes })
            })
            .collect();
        let result = answer(
            "AttemptResult",
            json!({
                "attempt": format!("att_{entry}_{order}"), "test_outcomes": test_outcomes,
                "awaiting_scores": ["PU_STD"], "items": items,
            }),
        );
        Completed {
            entry: EntryId::from(uuid::Uuid::from_u128(entry)),
            started_at: OffsetDateTime::UNIX_EPOCH + time::Duration::minutes(order),
            terminated: false,
            result: serde_json::from_value(result).expect("a result"),
        }
    }

    fn score(settings: &Value) -> CohortScore {
        serde_json::from_value(settings.clone()).expect("a cohort score")
    }

    fn standardised_score() -> CohortScore {
        score(&json!({
            "method": "standardised",
            "source": "PU_RAW",
            "mean": 500,
            "standard_deviation": 100,
            "target": "PU_STD",
        }))
    }

    /// An attempt whose `PU_RAW` is `value`, of the entry numbered `entry`.
    fn raw(entry: u128, order: i64, value: Option<f64>) -> Completed {
        let source = value.map_or(json!({ "base": null }), float);
        completed(
            entry,
            order,
            &json!({ "PU_RAW": source, "PU_STD": float(0.0) }),
            &[],
        )
    }

    /// The items of `attempts`, whose references are their identifiers after
    /// `itm_`, each of which gives `greatest` at most.
    fn items_worth(greatest: f64, attempts: &[Completed]) -> Items {
        let mut items = Items::default();
        for Completed { result, .. } in attempts {
            for item in &result.items {
                let version = (item.item.clone(), item.scored_version);
                items.greatest.insert(version, greatest);
            }
            for ItemInAnnulment { item, .. } in &result.annulled_items {
                let reference = item.as_str().trim_start_matches("itm_");
                items
                    .of_references
                    .insert(reference.to_owned(), item.clone());
            }
        }
        items
    }

    /// What `scores` write to `attempts`, whose items give 1 at most: the
    /// attempt, and the value.
    fn compute(
        scores: &[CohortScore],
        attempts: impl IntoIterator<Item = Completed>,
        structure: Option<&Structure>,
        bounds: &[Bounds],
    ) -> Result<Vec<(String, Option<f64>)>, Refused> {
        let attempts: Vec<Completed> = attempts.into_iter().collect();
        let items = items_worth(1.0, &attempts);
        let mut cohort = Cohort::new(scores, structure);
        for completed in attempts {
            cohort.add(completed, &items);
        }
        let computed = cohort.compute(bounds, None)?;
        Ok((computed.written.into_iter())
            .map(|written| (written.attempt.as_str().to_owned(), written.value))
            .collect())
    }

    fn values(written: &[(String, Option<f64>)]) -> Vec<Option<f64>> {
        written.iter().map(|(_, value)| *value).collect()
    }

    fn some(values: &[f64]) -> Vec<Option<f64>> {
        values.iter().copied().map(Some).collect()
    }

    // platform/cohort-scoring#Four attempts on the scale of 500 and 100
    #[test]
    fn four_raw_scores_are_written_on_the_scale_of_500_and_100() {
        let attempts: Vec<Completed> = (1..=4)
            .map(|entry| {
                raw(
                    entry,
                    1,
                    Some(10.0 * f64::from(u32::try_from(entry).expect("a small number"))),
                )
            })
            .collect();
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[365.84, 455.28, 544.72, 634.16]));
    }

    // platform/cohort-scoring#New scale while one waits for an interview
    #[test]
    fn whoever_lacks_a_source_is_left_out_with_every_attempt_while_another_is_left() {
        let scores = [standardised_score()];
        let mut cohort = Cohort::new(&scores, None);
        for completed in [
            raw(3, 1, None),
            raw(2, 1, Some(10.0)),
            raw(2, 2, None),
            raw(1, 1, Some(10.0)),
        ] {
            cohort.add(completed, &Items::default());
        }
        let (entries, refused) = cohort
            .leave_out_refused(|_| true)
            .expect("two are left out");
        let left: Vec<&str> = (cohort.attempts.iter())
            .map(|attempt| attempt.id.as_str())
            .collect();
        assert_eq!(left, ["att_1_1"]);
        let named = [2, 3].map(|entry| EntryId::from(uuid::Uuid::from_u128(entry)));
        assert_eq!(entries, named);
        assert_eq!(refused.attempt.expect("it").as_str(), "att_2_2");

        let mut nobody = Cohort::new(&scores, None);
        nobody.add(raw(1, 1, None), &Items::default());
        assert!(nobody.leave_out_refused(|_| true).is_none());
        assert_eq!(nobody.attempts.len(), 1);
    }

    // platform/cohort-scoring#Interview taken back while the scale is computed
    #[test]
    fn everybody_waits_for_a_source_that_an_entry_may_not_wait_for_alone() {
        let scores = [standardised_score()];
        let counted = |source| {
            let mut counted = raw(4, 1, source);
            counted.result.awaiting_scores.clear();
            counted
        };
        for (fourth, may_all_wait, lacking) in [
            (vec![raw(4, 1, None)], false, "att_4_1"),
            (vec![counted(None)], true, "att_4_1"),
            // Its first attempt counted, before the second was kept after all.
            (vec![counted(Some(30.0)), raw(4, 2, None)], true, "att_4_2"),
        ] {
            let mut cohort = Cohort::new(&scores, None);
            let others = [
                raw(1, 1, None),
                raw(2, 1, Some(10.0)),
                raw(3, 1, Some(20.0)),
            ];
            for completed in others.into_iter().chain(fourth) {
                cohort.add(completed, &Items::default());
            }
            let may_wait = |attempt: &AttemptId| may_all_wait || attempt.as_str() == "att_1_1";
            let (entries, _) = (cohort.leave_out_refused(may_wait)).expect("the first is left out");
            assert_eq!(entries, [EntryId::from(uuid::Uuid::from_u128(1))]);
            let refused = cohort.compute(&[(None, None)], None).expect_err("refused");
            assert_eq!(refused.attempt.expect("it").as_str(), lacking);
        }
    }

    // platform/cohort-scoring#Entry of two attempts counted once
    #[test]
    fn an_entry_of_two_attempts_counts_once_with_its_last() {
        let attempts = [
            raw(1, 1, Some(10.0)),
            raw(1, 2, Some(20.0)),
            raw(2, 1, Some(30.0)),
            raw(3, 1, Some(40.0)),
        ];
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[255.05, 377.53, 500.0, 622.47]));
    }

    // platform/cohort-scoring#Terminated attempt outside the scale
    #[test]
    fn a_terminated_attempt_shapes_no_scale_and_is_written_its_score() {
        let terminated = |entry, order, value| Completed {
            terminated: true,
            ..raw(entry, order, Some(value))
        };
        let attempts = [
            raw(1, 1, Some(8.0)),
            raw(2, 1, Some(6.0)),
            raw(3, 1, Some(4.0)),
            terminated(4, 1, 0.0),
            // Neither does an earlier attempt of its entry.
            raw(5, 1, Some(10.0)),
            terminated(5, 2, 2.0),
        ];
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(
            values(&written),
            some(&[622.47, 500.0, 377.53, 132.58, 744.95, 255.05])
        );
    }

    // platform/cohort-scoring#One raw score computed in two ways
    #[test]
    fn a_source_equal_but_for_its_floats_writes_the_mean_of_the_scale() {
        let attempts = [raw(1, 1, Some(4.2)), raw(2, 1, Some(4.199_999_999_999_999))];
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0; 2]));
    }

    // platform/cohort-scoring#Right answer worth 4 points
    // platform/cohort-scoring#Greatest score that a sum falls short of
    #[test]
    fn an_item_is_correct_at_the_greatest_score_that_its_version_declares() {
        let is_correct = |score: f64, greatest: f64| {
            let attempt = of_items(&[("q1", answered(1.0, 0.0, score))]);
            let items = items_worth(greatest, std::slice::from_ref(&attempt));
            let given = given(&attempt.result, None).next().expect("an item");
            let answered = given.answered("IRT_A", "IRT_B", &items);
            answered.expect("an item of the ability").correct
        };
        let summed = [0.1; 10].iter().sum::<f64>();
        assert!(summed < 1.0, "the sum is a float below 1");
        for (score, greatest, expected) in [
            (4.0, 4.0, true),
            (1.0, 4.0, false),
            (0.0, 4.0, false),
            (summed, 1.0, true),
            (0.99, 1.0, false),
        ] {
            assert_eq!(
                is_correct(score, greatest),
                expected,
                "{score} of {greatest}"
            );
        }
    }

    // platform/cohort-scoring#Subject not taken
    #[test]
    fn a_score_of_a_test_part_covers_the_attempts_given_it_and_settles_the_others() {
        let structure = Structure {
            parts: HashMap::from([("physics".to_owned(), Some(HashSet::from(["p1".to_owned()])))]),
        };
        let mut physics = score(&json!({
            "method": "standardised",
            "source": "PU_RAW",
            "mean": 500,
            "standard_deviation": 100,
            "target": "PU_STD",
        }));
        physics.items_of = Some("physics".parse().expect("an identifier"));
        let given = |entry: u128, value: f64| {
            completed(
                entry,
                1,
                &json!({ "PU_RAW": float(value), "PU_STD": float(0.0) }),
                &[("p1", json!({ "SCORE": float(1.0) }))],
            )
        };
        let attempts = [given(1, 10.0), given(2, 20.0), raw(3, 1, Some(99.0))];
        let scores = [physics];
        let written =
            compute(&scores, attempts, Some(&structure), &[(None, None)]).expect("computed");
        assert_eq!(values(&written), [Some(400.0), Some(600.0), None]);
        assert_eq!(written[2].0, "att_3_1");
    }

    // platform/cohort-scoring#Subject nobody chose
    #[test]
    fn a_score_of_a_test_part_nobody_was_given_writes_null_to_every_attempt() {
        let structure = Structure {
            parts: HashMap::from([("physics".to_owned(), Some(HashSet::from(["p1".to_owned()])))]),
        };
        let mut physics = standardised_score();
        physics.items_of = Some("physics".parse().expect("an identifier"));
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let scores = [physics];
        let written =
            compute(&scores, attempts, Some(&structure), &[(None, None)]).expect("computed");
        assert_eq!(values(&written), [None, None]);
    }

    // platform/cohort-scoring#Kernel gone half-way
    #[test]
    fn a_score_the_result_holds_already_is_not_written_again() {
        let mut attempts = vec![raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let first = &mut attempts[0].result;
        first.awaiting_scores.clear();
        first.test_outcomes.insert(
            QtiIdentifier::from("PU_STD".to_owned()),
            QtiValue(float(400.0)),
        );
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[600.0]));
        assert_eq!(written[0].0, "att_2_1");
    }

    #[test]
    fn a_score_equal_to_the_default_is_written_while_its_outcome_awaits_one() {
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let mut score = standardised_score();
        score.mean = 0.0;
        score.standard_deviation = 1.0;
        let scores = [score];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[-1.0, 1.0]));
        let zero = [raw(1, 1, Some(10.0))];
        let written = compute(&scores, zero, None, &[(None, None)]).expect("computed");
        assert_eq!(
            values(&written),
            some(&[0.0]),
            "0 is the outcome's default too"
        );
    }

    #[test]
    fn a_source_that_is_null_is_refused_naming_its_attempt() {
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, None)];
        let scores = [standardised_score()];
        let refused = compute(&scores, attempts, None, &[(None, None)])
            .expect_err("the computation is refused");
        assert_eq!(refused.refusal, Refusal::SourceMissing);
        assert_eq!(
            refused
                .attempt
                .expect("the refusal names an attempt")
                .as_str(),
            "att_2_1"
        );
    }

    // platform/cohort-scoring#Interview of one candidate not given yet
    #[test]
    fn a_source_that_rests_on_a_score_still_awaited_is_refused_naming_its_attempt() {
        let mut attempts = [raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let awaiting = &mut attempts[1].result.unsettled_outcomes;
        awaiting.push(QtiIdentifier::from("PU_RAW".to_owned()));
        let scores = [standardised_score()];
        let refused = compute(&scores, attempts, None, &[(None, None)])
            .expect_err("the computation is refused");
        let named = AttemptId::from("att_2_1".to_owned());
        assert_eq!(refused, Refused::naming(Refusal::SourceMissing, &named));
    }

    // platform/cohort-scoring#Score beyond its declared maximum
    #[test]
    fn a_value_beyond_a_declared_bound_is_the_bound_and_its_entry_named() {
        let scores = [standardised_score()];
        let mut cohort = Cohort::new(&scores, None);
        for (entry, raw_score) in [(1, 10.0), (2, 10.0), (3, 40.0)] {
            cohort.add(raw(entry, 1, Some(raw_score)), &Items::default());
        }
        let mut within = |least: f64, greatest: f64| {
            let computed = cohort.compute(&[(Some(least), Some(greatest))], None);
            let computed = computed.expect("computed");
            let written = computed.written.iter();
            let values: Vec<f64> = written.filter_map(|written| written.value).collect();
            let bounded = computed.bounded.iter();
            let bounded: Vec<u128> = bounded.map(|entry| entry.uuid().as_u128()).collect();
            (values, bounded)
        };
        let whole = vec![429.29, 429.29, 641.42];
        assert_eq!(within(429.29, 641.42), (whole, vec![]));
        assert_eq!(within(0.0, 600.0), (vec![429.29, 429.29, 600.0], vec![3]));
        assert_eq!(
            within(450.0, 800.0),
            (vec![450.0, 450.0, 641.42], vec![1, 2])
        );
    }

    fn ability_score(items_of: Option<&str>) -> CohortScore {
        let mut score = score(&json!({
            "method": "irt_2pl",
            "discrimination": "IRT_A",
            "difficulty": "IRT_B",
            "mean": 500,
            "standard_deviation": 100,
            "target": "PU_STD",
        }));
        score.items_of = items_of.map(|part| part.parse().expect("an identifier"));
        score
    }

    fn answered(a: f64, b: f64, score: f64) -> Value {
        json!({ "IRT_A": float(a), "IRT_B": float(b), "SCORE": float(score) })
    }

    fn of_items(items: &[(&str, Value)]) -> Completed {
        completed(1, 1, &json!({ "PU_STD": float(0.0) }), items)
    }

    /// An attempt whose candidate opened `opened` of the items it was given,
    /// and never `unopened`.
    fn leaving(opened: &[(&str, Value)], unopened: &[(&str, Value)]) -> Completed {
        let mut completed = of_items(opened);
        let left: serde_json::Map<String, Value> = unopened
            .iter()
            .map(|(key, outcomes)| ((*key).to_owned(), outcomes.clone()))
            .collect();
        completed.result.unopened_items =
            serde_json::from_value(left.into()).expect("the outcomes of items");
        completed
    }

    // platform/cohort-scoring#Two of three items correct
    #[test]
    fn an_ability_is_estimated_from_the_items_the_attempt_presented() {
        let attempts = [of_items(&[
            ("q1", answered(1.0, -1.0, 1.0)),
            ("q2", answered(1.5, 0.0, 1.0)),
            ("q3", answered(0.8, 1.0, 0.0)),
            ("intro", json!({ "SCORE": float(0.0) })),
        ])];
        let scores = [ability_score(None)];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[541.29]));
    }

    // platform/cohort-scoring#Items of one test part
    #[test]
    fn an_ability_of_a_test_part_uses_its_items_alone() {
        let structure = Structure {
            parts: HashMap::from([("math".to_owned(), Some(HashSet::from(["q1".to_owned()])))]),
        };
        let attempts = [of_items(&[
            ("q1", answered(1.0, 0.0, 1.0)),
            ("r1", answered(1.0, 0.0, 0.0)),
            ("r2", answered(1.0, 0.0, 0.0)),
        ])];
        let scores = [ability_score(Some("math"))];
        let written =
            compute(&scores, attempts, Some(&structure), &[(None, None)]).expect("computed");
        let alone = estimates::ability(&[AnsweredItem {
            discrimination: 1.0,
            difficulty: 0.0,
            correct: true,
        }]);
        assert_eq!(
            values(&written),
            some(&[Scale::from(&ability_score(None)).at(alone)])
        );
    }

    // platform/cohort-scoring#Question drawn twice
    #[test]
    fn an_ability_of_a_section_counts_each_time_it_drew_a_question() {
        let structure = Structure {
            parts: HashMap::from([("pool".to_owned(), Some(HashSet::from(["q1".to_owned()])))]),
        };
        let attempts = [of_items(&[
            ("q1[1]", answered(1.0, 0.0, 1.0)),
            ("q1[2]", answered(1.0, 0.0, 0.0)),
        ])];
        let scores = [ability_score(Some("pool"))];
        let written =
            compute(&scores, attempts, Some(&structure), &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0]));
    }

    // platform/cohort-scoring#One right answer, and the others never opened
    #[test]
    fn a_question_never_opened_counts_as_one_opened_and_left_unanswered() {
        let right = ("q1", answered(1.0, -1.0, 1.0));
        let others = [
            ("q2", answered(1.5, 0.0, 0.0)),
            ("q3", answered(0.8, 1.0, 0.0)),
        ];
        let all = [right.clone(), others[0].clone(), others[1].clone()];
        let attempts = [of_items(&all), leaving(&[right], &others)];
        let scores = [ability_score(None)];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[461.40; 2]));
    }

    // platform/cohort-scoring#Annulled question
    // platform/cohort-scoring#Every question annulled
    #[test]
    fn an_annulled_question_is_none_of_an_ability_opened_or_not() {
        let annulled = ("q2", answered(1.5, 0.0, 1.0));
        let others = [
            ("q1", answered(1.0, -1.0, 1.0)),
            ("q3", answered(0.8, 1.0, 0.0)),
        ];
        let all = [others[0].clone(), annulled.clone(), others[1].clone()];
        let alone = std::slice::from_ref(&annulled);
        let mut attempts = [
            of_items(&all),
            leaving(&others, alone),
            of_items(alone),
            leaving(&[], alone),
        ];
        for attempt in &mut attempts {
            let item = ItemId::from("itm_q2".to_owned());
            attempt
                .result
                .annulled_items
                .push(ItemInAnnulment { item, rescoring: 1 });
        }
        let scores = [ability_score(None)];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), [Some(501.57), Some(501.57), None, None]);
    }

    // platform/cohort-scoring#Question passed over
    #[test]
    fn a_question_that_a_rule_passed_over_is_none_of_an_ability() {
        let attempts = [of_items(&[
            ("q1", answered(1.0, -1.0, 1.0)),
            ("q3", answered(0.8, 1.0, 0.0)),
        ])];
        let scores = [ability_score(None)];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[501.57]));
    }

    // platform/cohort-scoring#Subject chosen and never opened
    #[test]
    fn an_ability_of_a_test_part_given_and_never_opened_counts_each_question_as_not_correct() {
        let structure = Structure {
            parts: HashMap::from([("physics".to_owned(), Some(HashSet::from(["p1".to_owned()])))]),
        };
        let before = [("m1", answered(1.0, 0.0, 1.0))];
        let physics = [("p1", answered(1.0, 0.0, 0.0))];
        let attempts = [leaving(&before, &physics), of_items(&before)];
        let scores = [ability_score(Some("physics"))];
        let written =
            compute(&scores, attempts, Some(&structure), &[(None, None)]).expect("computed");
        assert_eq!(values(&written), [Some(459.89), None]);
    }
}
