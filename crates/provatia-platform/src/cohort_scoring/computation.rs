//! What a computation of an examination's cohort scores writes, from the
//! results of its completed attempts, or why it is refused
//! (`specs/platform/cohort-scoring`). It reads and writes nothing itself.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{AttemptId, AttemptResult, QtiIdentifier, QtiValue, ScoredItem};
use time::OffsetDateTime;

use super::estimates::{self, AnsweredItem, Scale};
use super::settings::Structure;
use crate::decimals::settled;
use crate::id::EntryId;
use crate::results::reference_of;

/// The item outcome whose value of 1 or more makes an item correct.
const SCORE: &str = "SCORE";

provatia_api::named_values! {
    /// Why a computation of cohort scores wrote no score.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Refusal(
        "a refusal of cohort scores",
        "Why a computation of an examination's cohort scores wrote no score."
    ) {
        /// A score of the whole test covers no completed attempt.
        NoCompletedAttempts = "no_completed_attempts",
        /// An item of an ability lacks a value for a parameter, which the
        /// refusal names.
        ItemParametersMissing = "item_parameters_missing",
        /// The source of a standardised score is NULL in the attempt the
        /// refusal names, or rests on a score that it still awaits.
        SourceMissing = "source_missing",
        /// A value lies outside the bounds its outcome declares, in the
        /// attempt the refusal names.
        ScoreOutOfRange = "score_out_of_range",
    }
}

/// A refused computation: why, and the item or the attempt it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// Why.
    pub(crate) refusal: Refusal,
    /// The item, by its identifier in the test, that it names.
    pub(crate) item: Option<String>,
    /// The attempt that it names.
    pub(crate) attempt: Option<AttemptId>,
}

impl Refused {
    /// A refusal that names nothing.
    const fn of(refusal: Refusal) -> Self {
        Self {
            refusal,
            item: None,
            attempt: None,
        }
    }

    /// A refusal that names `attempt`.
    fn naming(refusal: Refusal, attempt: &AttemptId) -> Self {
        Self {
            attempt: Some(attempt.clone()),
            ..Self::of(refusal)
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
    /// Its result, with the scores of its items.
    pub result: AttemptResult<Vec<ScoredItem>>,
}

/// A score to write to an attempt.
#[derive(Debug, Clone, PartialEq)]
pub struct Written<'a> {
    /// The attempt.
    pub attempt: &'a AttemptId,
    /// The revision its result is at.
    pub(crate) revision: u32,
    /// The test outcome.
    pub(crate) outcome: &'a str,
    /// The value, or `None` for NULL, which settles the outcome of an
    /// attempt the score does not cover.
    pub value: Option<f64>,
}

/// The scale of a computation: for each cohort score, in order, the mean and
/// the standard deviation of its source over the cohort; `None` for a source
/// equal throughout it, and for an ability, which rests on no other attempt.
pub(crate) type Spreads = Vec<Option<(f64, f64)>>;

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
    /// The revision its result is at.
    revision: u32,
    /// What each score reads, at its position.
    of_scores: Box<[Read]>,
}

/// What one cohort score reads of a completed attempt.
#[derive(Debug)]
struct Read {
    /// The source of a standardised score, or the ability its items give,
    /// unless either is refused; `None` where the score does not cover the
    /// attempt.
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

    /// Adds `completed`.
    pub fn add(&mut self, completed: Completed) {
        let result = completed.result;
        let of_scores = self
            .scores
            .iter()
            .map(|(score, within)| {
                let target = score.target.as_str();
                Read {
                    basis: basis(score, within.as_ref(), &result),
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
            revision: result.revision,
            of_scores,
        });
    }

    /// What the scores write to the attempts, those of each score within the
    /// bounds its target declares in `bounds`, at its position, and NULL to
    /// each attempt outside the test part or section it names; left out is
    /// each that the result holds already, its outcome awaiting no score, so
    /// that a computation repeated after one that ended half-way writes only
    /// what the first did not. A score of a test part or section that no
    /// attempt was given writes NULL to every attempt. The scores are those of
    /// the scale `standing`, or else of the scale that these attempts give;
    /// either is returned with them.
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
    ) -> Result<(Vec<Written<'_>>, Spreads), Refused> {
        self.attempts
            .sort_unstable_by(|one, other| one.id.cmp(&other.id));
        let mut computed = Vec::new();
        let mut spreads = Spreads::with_capacity(self.scores.len());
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
            if covered.is_empty() && within.is_none() {
                return Err(Refused::of(Refusal::NoCompletedAttempts));
            }
            let spread = match (score.method, standing) {
                (Method::Irt2pl, _) => None,
                (Method::Standardised, Some(standing)) => standing.get(index).copied().flatten(),
                (Method::Standardised, None) => spread(&covered),
            };
            // How many standard deviations the source of each lies from the
            // mean: 0 where it is equal throughout the cohort.
            let mut deviations = covered.iter().map(|(_, basis)| match score.method {
                Method::Standardised => {
                    spread.map_or(0.0, |(mean, deviation)| (basis - mean) / deviation)
                }
                Method::Irt2pl => *basis,
            });
            let scale = Scale::from(*score);
            let (minimum, maximum) = bounds.get(index).copied().unwrap_or_default();
            for attempt in &self.attempts {
                let read = &attempt.of_scores[index];
                let value = read
                    .basis
                    .as_ref()
                    .and_then(|_| deviations.next())
                    .map(|deviations| scale.at(deviations));
                if value.is_some_and(|value| {
                    minimum.is_some_and(|minimum| value < minimum)
                        || maximum.is_some_and(|maximum| value > maximum)
                }) {
                    return Err(Refused::naming(Refusal::ScoreOutOfRange, &attempt.id));
                }
                if read.awaits || read.held != value {
                    computed.push(Written {
                        attempt: &attempt.id,
                        revision: attempt.revision,
                        outcome: score.target.as_str(),
                        value,
                    });
                }
            }
            spreads.push(spread);
        }
        Ok((computed, spreads))
    }
}

/// The mean and the standard deviation of the source over the cohort, the last
/// of `covered` that each entry started; `None` where it is equal throughout.
fn spread(covered: &[(&Attempt, f64)]) -> Option<(f64, f64)> {
    let mut last: Vec<_> = covered
        .iter()
        .map(|(attempt, source)| (attempt.entry, Reverse(attempt.started_at), *source))
        .collect();
    last.sort_by_key(|(entry, started_at, _)| (*entry, *started_at));
    last.dedup_by_key(|(entry, ..)| *entry);
    let cohort: Vec<f64> = last.into_iter().map(|(.., source)| source).collect();
    estimates::mean_and_deviation(&cohort)
}

/// What `score` is computed from in `result`: its source, or the ability that
/// the items of `within` give, or those of the whole test; `None` where the
/// attempt was given no item of `within`.
fn basis(
    score: &CohortScore,
    within: Option<&HashSet<String>>,
    result: &AttemptResult<Vec<ScoredItem>>,
) -> Option<Result<f64, Box<Refused>>> {
    let mut items = given(result, within).peekable();
    if within.is_some() && items.peek().is_none() {
        return None;
    }
    let basis = match score.method {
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
                .ok_or_else(|| Refused::naming(Refusal::SourceMissing, &result.attempt))
        }
        Method::Irt2pl => {
            let (Some(discrimination), Some(difficulty)) =
                (&score.discrimination, &score.difficulty)
            else {
                unreachable!("an ability has its two parameters");
            };
            items
                .filter_map(|item| {
                    parameters(item, (discrimination.as_str(), difficulty.as_str())).transpose()
                })
                .collect::<Result<Vec<AnsweredItem>, Refused>>()
                .map(|items| estimates::ability(&items))
        }
    };
    Some(basis.map_err(Box::new))
}

/// The items the attempt of `result` was given of `within`, or of the whole
/// test, each by its key with its outcomes: those its candidate opened, and
/// those they never did (design decision "An ability counts every question
/// given, by the parameters the items state"). An item that a rule passed over
/// is in neither list of the result, and one that a selection or an adaptive
/// section did not take is none of the attempt's.
fn given<'a>(
    result: &'a AttemptResult<Vec<ScoredItem>>,
    within: Option<&'a HashSet<String>>,
) -> impl Iterator<Item = (&'a String, &'a BTreeMap<QtiIdentifier, QtiValue>)> {
    let opened = result.items.iter().map(|item| (&item.key, &item.outcomes));
    opened
        .chain(result.unopened_items.iter().flatten())
        .filter(move |(key, _)| within.is_none_or(|within| within.contains(reference_of(key))))
}

/// The item of `key` as an item of an ability whose parameters are the
/// outcomes `discrimination` and `difficulty`, read from its `outcomes`, which
/// hold the default value of each that its response processing leaves alone;
/// `None` when it declares neither.
fn parameters(
    (key, outcomes): (&String, &BTreeMap<QtiIdentifier, QtiValue>),
    (discrimination, difficulty): (&str, &str),
) -> Result<Option<AnsweredItem>, Refused> {
    let (a, b) = (outcomes.get(discrimination), outcomes.get(difficulty));
    if a.is_none() && b.is_none() {
        return Ok(None);
    }
    let missing = || Refused {
        item: Some(key.clone()),
        ..Refused::of(Refusal::ItemParametersMissing)
    };
    Ok(Some(AnsweredItem {
        discrimination: a.and_then(QtiValue::number).ok_or_else(missing)?,
        difficulty: b.and_then(QtiValue::number).ok_or_else(missing)?,
        correct: outcomes
            .get(SCORE)
            .and_then(QtiValue::number)
            .is_some_and(|score| settled(score) >= 1.0),
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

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

    /// What `scores` write to `attempts`: the attempt, and the value.
    fn compute(
        scores: &[CohortScore],
        attempts: impl IntoIterator<Item = Completed>,
        structure: Option<&Structure>,
        bounds: &[Bounds],
    ) -> Result<Vec<(String, Option<f64>)>, Refused> {
        let mut cohort = Cohort::new(scores, structure);
        for completed in attempts {
            cohort.add(completed);
        }
        let (written, _) = cohort.compute(bounds, None)?;
        Ok(written
            .into_iter()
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

    // platform/cohort-scoring#One raw score computed in two ways
    #[test]
    fn a_source_equal_but_for_its_floats_writes_the_mean_of_the_scale() {
        let attempts = [raw(1, 1, Some(4.2)), raw(2, 1, Some(4.199_999_999_999_999))];
        let scores = [standardised_score()];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0; 2]));
    }

    // platform/cohort-scoring#Score of an item that adds up to 1
    #[test]
    fn an_item_whose_score_adds_up_to_1_is_correct() {
        let summed = [0.1; 10].iter().sum::<f64>();
        assert!(summed < 1.0, "the sum is a float below 1");
        let with = |score| {
            let outcomes = serde_json::from_value(answered(1.0, 0.0, score)).expect("outcomes");
            let read = parameters((&"i1".to_owned(), &outcomes), ("IRT_A", "IRT_B"));
            let item = read.expect("its parameters");
            item.expect("an item of the ability").correct
        };
        assert!(with(summed));
        assert!(!with(0.99));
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
    fn a_value_beyond_the_declared_maximum_is_refused_naming_its_attempt() {
        let attempts = [
            raw(1, 1, Some(10.0)),
            raw(2, 1, Some(10.0)),
            raw(3, 1, Some(40.0)),
        ];
        let scores = [standardised_score()];
        let refused = compute(&scores, attempts, None, &[(Some(0.0), Some(600.0))])
            .expect_err("the computation is refused");
        assert_eq!(refused.refusal, Refusal::ScoreOutOfRange);
        assert_eq!(
            refused
                .attempt
                .expect("the refusal names an attempt")
                .as_str(),
            "att_3_1"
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
    #[test]
    fn an_annulled_question_never_opened_counts_as_correct_as_one_opened_does() {
        let annulled = [("q1", answered(1.0, 0.0, 1.0))];
        let attempts = [of_items(&annulled), leaving(&[], &annulled)];
        let scores = [ability_score(None)];
        let written = compute(&scores, attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[540.11; 2]));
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

    // platform/cohort-scoring#Item without its parameters
    #[test]
    fn an_item_without_a_value_for_a_parameter_is_refused_naming_it() {
        let missing =
            json!({ "IRT_A": float(1.0), "IRT_B": { "base": null }, "SCORE": float(1.0) });
        let attempts = [of_items(&[("q12", missing)])];
        let scores = [ability_score(None)];
        let refused = compute(&scores, attempts, None, &[(None, None)])
            .expect_err("the computation is refused");
        assert_eq!(refused.refusal, Refusal::ItemParametersMissing);
        assert_eq!(refused.item.as_deref(), Some("q12"));
    }
}
