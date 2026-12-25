//! What a computation of an examination's cohort scores writes, from the
//! results of its completed attempts, or why it is refused
//! (`specs/platform/cohort-scoring`). It reads and writes nothing itself.

use std::collections::{BTreeMap, HashMap, HashSet};

use provatia_authoring::{CohortScore, Method};
use provatia_kernel_client::{AttemptId, AttemptResult, QtiValue, ScoredItem};
use time::OffsetDateTime;

use super::estimates::{self, AnsweredItem, Scale};
use super::settings::Structure;
use crate::decimals::settled;
use crate::id::EntryId;

/// The item outcome whose value of 1 or more makes an item correct.
const SCORE: &str = "SCORE";

provatia_api::named_values! {
    /// Why a computation of cohort scores wrote no score.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Refusal(
        "a refusal of cohort scores",
        "Why a computation of an examination's cohort scores wrote no score."
    ) {
        /// A score covers no completed attempt.
        NoCompletedAttempts = "no_completed_attempts",
        /// An item of an ability lacks a value for a parameter, which the
        /// refusal names.
        ItemParametersMissing = "item_parameters_missing",
        /// The source of a standardised score is NULL in the attempt the
        /// refusal names.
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
    pub(crate) attempt: &'a AttemptId,
    /// The revision its result is at.
    pub(crate) revision: u32,
    /// The test outcome.
    pub(crate) outcome: &'a str,
    /// The value, or `None` for NULL, which settles the outcome of an
    /// attempt the score does not cover.
    pub value: Option<f64>,
}

/// The bounds an outcome declares, its normal minimum and maximum.
pub(crate) type Bounds = (Option<f64>, Option<f64>);

/// The scores `scores` write to `attempts`, those of each score within the
/// bounds its target declares in `bounds`, at its position, and NULL to
/// each attempt outside the test part or section it names; left out is each
/// that the result holds already, its outcome awaiting no score, so that a
/// computation repeated after one that ended half-way writes only what the
/// first did not. `structure` is the test's, which names the items of a
/// test part or section; a score of one that no attempt entered writes NULL
/// to every attempt.
///
/// # Errors
///
/// Refuses as `specs/platform/cohort-scoring` "Refused computation" states,
/// for the first score, in order, that is refused.
pub fn compute<'a>(
    scores: &'a [CohortScore],
    attempts: &'a [Completed],
    structure: Option<&Structure>,
    bounds: &[Bounds],
) -> Result<Vec<Written<'a>>, Refused> {
    let mut computed = Vec::new();
    for (index, score) in scores.iter().enumerate() {
        let within = items_of(score, structure);
        let (covered, outside): (Vec<&Completed>, Vec<&Completed>) =
            attempts.iter().partition(|completed| {
                within.as_ref().is_none_or(|within| {
                    completed
                        .result
                        .items
                        .iter()
                        .any(|item| within.contains(&item.key))
                })
            });
        if covered.is_empty() {
            // A test part or section that nobody entered, such as a subject
            // nobody chose, leaves each attempt NULL; an examination that
            // nobody took is refused.
            if within.is_none() {
                return Err(Refused::of(Refusal::NoCompletedAttempts));
            }
            computed.extend(
                outside
                    .into_iter()
                    .filter_map(|completed| written(completed, score.target.as_str(), None)),
            );
            continue;
        }
        let values = match score.method {
            Method::Standardised => standardised(score, &covered)?,
            Method::Irt2pl => abilities(score, &covered, within.as_ref())?,
        };
        let (minimum, maximum) = bounds.get(index).copied().unwrap_or_default();
        let outcome = score.target.as_str();
        for (completed, value) in covered.iter().zip(values) {
            if minimum.is_some_and(|minimum| value < minimum)
                || maximum.is_some_and(|maximum| value > maximum)
            {
                return Err(Refused::naming(
                    Refusal::ScoreOutOfRange,
                    &completed.result.attempt,
                ));
            }
            computed.extend(written(completed, outcome, Some(value)));
        }
        computed.extend(
            outside
                .into_iter()
                .filter_map(|completed| written(completed, outcome, None)),
        );
    }
    Ok(computed)
}

/// The score `value` of `outcome` to write to `completed`, unless its
/// result holds it and awaits no score of the outcome.
fn written<'a>(
    completed: &'a Completed,
    outcome: &'a str,
    value: Option<f64>,
) -> Option<Written<'a>> {
    let result = &completed.result;
    let awaits = result
        .awaiting_scores
        .iter()
        .any(|awaiting| awaiting.as_str() == outcome);
    let held = result.test_outcomes.get(outcome).and_then(QtiValue::number);
    (awaits || held != value).then_some(Written {
        attempt: &result.attempt,
        revision: result.revision,
        outcome,
        value,
    })
}

/// The keys of the items of the test part or section `score` names, as
/// `structure` holds them; `None` when it names none.
fn items_of(score: &CohortScore, structure: Option<&Structure>) -> Option<HashSet<String>> {
    score.items_of.as_ref().map(|part| {
        structure
            .and_then(|structure| structure.parts.get(part.as_str()).cloned().flatten())
            .unwrap_or_default()
    })
}

/// The standardised score of each of `covered`, in order, over the cohort of
/// the last of them each entry started; the scale's mean where the source is
/// equal throughout the cohort.
fn standardised(score: &CohortScore, covered: &[&Completed]) -> Result<Vec<f64>, Refused> {
    let source = score
        .source
        .as_ref()
        .expect("a standardised score has a source");
    let raw = covered
        .iter()
        .map(|completed| {
            completed
                .result
                .test_outcomes
                .get(source.as_str())
                .and_then(QtiValue::number)
                .map(settled)
                .ok_or_else(|| Refused::naming(Refusal::SourceMissing, &completed.result.attempt))
        })
        .collect::<Result<Vec<f64>, Refused>>()?;
    let mut last: HashMap<EntryId, (OffsetDateTime, f64)> = HashMap::new();
    for (completed, &value) in covered.iter().zip(&raw) {
        let started = (completed.started_at, value);
        last.entry(completed.entry)
            .and_modify(|held| {
                if started.0 > held.0 {
                    *held = started;
                }
            })
            .or_insert(started);
    }
    let cohort: Vec<f64> = last.values().map(|(_, value)| *value).collect();
    let scale = Scale::from(score);
    Ok(match estimates::mean_and_deviation(&cohort) {
        Some((mean, deviation)) => raw
            .into_iter()
            .map(|value| scale.at((value - mean) / deviation))
            .collect(),
        None => vec![scale.at(0.0); raw.len()],
    })
}

/// The ability of each of `covered`, in order, on the scale of `score`,
/// from the items of `within`, or of the whole test.
fn abilities(
    score: &CohortScore,
    covered: &[&Completed],
    within: Option<&HashSet<String>>,
) -> Result<Vec<f64>, Refused> {
    let (Some(discrimination), Some(difficulty)) = (&score.discrimination, &score.difficulty)
    else {
        unreachable!("an ability has its two parameters");
    };
    covered
        .iter()
        .map(|completed| {
            let items = completed
                .result
                .items
                .iter()
                .filter(|item| within.is_none_or(|within| within.contains(&item.key)))
                .filter_map(|item| {
                    parameters(item, (discrimination.as_str(), difficulty.as_str())).transpose()
                })
                .collect::<Result<Vec<AnsweredItem>, Refused>>()?;
            Ok(Scale::from(score).at(estimates::ability(&items)))
        })
        .collect()
}

/// `item` as an item of an ability whose parameters are the outcomes
/// `names`, read from its result, which holds the default value of each
/// outcome its response processing leaves alone; `None` when it declares
/// neither.
fn parameters(
    item: &ScoredItem,
    (discrimination, difficulty): (&str, &str),
) -> Result<Option<AnsweredItem>, Refused> {
    let outcomes: &BTreeMap<_, QtiValue> = &item.outcomes;
    let (a, b) = (outcomes.get(discrimination), outcomes.get(difficulty));
    if a.is_none() && b.is_none() {
        return Ok(None);
    }
    let missing = || Refused {
        item: Some(item.key.clone()),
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
    use serde_json::{Value, json};

    use provatia_kernel_client::QtiIdentifier;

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
        let result = json!({
            "attempt": format!("att_{entry}_{order}"),
            "delivery": "dlv_1",
            "status": "pending_external_scoring",
            "revision": 1,
            "reason": "completion",
            "revised_at": "2026-12-05T10:00:00Z",
            "created_at": "2026-12-05T10:00:00Z",
            "scored_test_version": 1,
            "test_outcomes": test_outcomes,
            "awaiting_scores": ["PU_STD"],
            "items": items.iter().map(|(key, outcomes)| json!({
                "key": key, "item": format!("itm_{key}"), "delivered_version": 1, "scored_version": 1, "outcomes": outcomes, "awaiting_scores": [],
            })).collect::<Vec<_>>(),
        });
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

    fn values(written: &[Written<'_>]) -> Vec<Option<f64>> {
        written.iter().map(|written| written.value).collect()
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
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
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
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[255.05, 377.53, 500.0, 622.47]));
    }

    // platform/cohort-scoring#Every candidate with the same raw score
    #[test]
    fn a_source_equal_throughout_the_cohort_writes_the_mean_of_the_scale() {
        let scores = [standardised_score()];
        let thirty: Vec<Completed> = (1..=30).map(|entry| raw(entry, 1, Some(20.0))).collect();
        let written = compute(&scores, &thirty, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0; 30]));
        let one = [raw(1, 1, Some(20.0))];
        let written = compute(&scores, &one, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0]));
    }

    // platform/cohort-scoring#One raw score computed in two ways
    #[test]
    fn a_source_equal_but_for_its_floats_writes_the_mean_of_the_scale() {
        let attempts = [raw(1, 1, Some(4.2)), raw(2, 1, Some(4.199_999_999_999_999))];
        let scores = [standardised_score()];
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[500.0; 2]));
    }

    // platform/cohort-scoring#Score of an item that adds up to 1
    #[test]
    fn an_item_whose_score_adds_up_to_1_is_correct() {
        let summed = [0.1; 10].iter().sum::<f64>();
        assert!(summed < 1.0, "the sum is a float below 1");
        let with = |score| {
            let outcomes =
                json!({ "IRT_A": float(1.0), "IRT_B": float(0.0), "SCORE": float(score) });
            let item: ScoredItem = serde_json::from_value(json!({
                "key": "i1", "item": "itm_i1", "delivered_version": 1, "scored_version": 1, "outcomes": outcomes, "awaiting_scores": [],
            }))
            .expect("an item");
            let read = parameters(&item, ("IRT_A", "IRT_B")).expect("its parameters");
            read.expect("an item of the ability").correct
        };
        assert!(with(summed));
        assert!(!with(0.99));
    }

    // platform/cohort-scoring#Subject not taken
    #[test]
    fn a_score_of_a_test_part_covers_the_attempts_that_entered_it_and_settles_the_others() {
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
        let entered = |entry: u128, value: f64| {
            completed(
                entry,
                1,
                &json!({ "PU_RAW": float(value), "PU_STD": float(0.0) }),
                &[("p1", json!({ "SCORE": float(1.0) }))],
            )
        };
        let attempts = [entered(1, 10.0), entered(2, 20.0), raw(3, 1, Some(99.0))];
        let scores = [physics];
        let written =
            compute(&scores, &attempts, Some(&structure), &[(None, None)]).expect("computed");
        assert_eq!(values(&written), [Some(400.0), Some(600.0), None]);
        assert_eq!(written[2].attempt.as_str(), "att_3_1");
    }

    // platform/cohort-scoring#Subject nobody chose
    #[test]
    fn a_score_of_a_test_part_nobody_entered_writes_null_to_every_attempt() {
        let structure = Structure {
            parts: HashMap::from([("physics".to_owned(), Some(HashSet::from(["p1".to_owned()])))]),
        };
        let mut physics = standardised_score();
        physics.items_of = Some("physics".parse().expect("an identifier"));
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let scores = [physics];
        let written =
            compute(&scores, &attempts, Some(&structure), &[(None, None)]).expect("computed");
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
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[600.0]));
        assert_eq!(written[0].attempt.as_str(), "att_2_1");
    }

    #[test]
    fn a_score_equal_to_the_default_is_written_while_its_outcome_awaits_one() {
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, Some(20.0))];
        let mut score = standardised_score();
        score.mean = 0.0;
        score.standard_deviation = 1.0;
        let scores = [score];
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
        assert_eq!(values(&written), some(&[-1.0, 1.0]));
        let zero = [raw(1, 1, Some(10.0))];
        let written = compute(&scores, &zero, None, &[(None, None)]).expect("computed");
        assert_eq!(
            values(&written),
            some(&[0.0]),
            "0 is the outcome's default too"
        );
    }

    // platform/cohort-scoring#Examination no one took
    #[test]
    fn a_score_of_no_attempt_is_refused() {
        let scores = [standardised_score()];
        let refused =
            compute(&scores, &[], None, &[(None, None)]).expect_err("the computation is refused");
        assert_eq!(refused, Refused::of(Refusal::NoCompletedAttempts));
    }

    #[test]
    fn a_source_that_is_null_is_refused_naming_its_attempt() {
        let attempts = [raw(1, 1, Some(10.0)), raw(2, 1, None)];
        let scores = [standardised_score()];
        let refused = compute(&scores, &attempts, None, &[(None, None)])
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

    // platform/cohort-scoring#Score beyond its declared maximum
    #[test]
    fn a_value_beyond_the_declared_maximum_is_refused_naming_its_attempt() {
        let attempts = [
            raw(1, 1, Some(10.0)),
            raw(2, 1, Some(10.0)),
            raw(3, 1, Some(40.0)),
        ];
        let scores = [standardised_score()];
        let refused = compute(&scores, &attempts, None, &[(Some(0.0), Some(600.0))])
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
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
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
            compute(&scores, &attempts, Some(&structure), &[(None, None)]).expect("computed");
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

    // platform/cohort-scoring#Item presented and not answered
    #[test]
    fn an_item_presented_and_not_answered_counts_as_not_correct() {
        let unanswered =
            json!({ "IRT_A": float(1.0), "IRT_B": float(0.0), "SCORE": { "base": null } });
        let attempts = [of_items(&[("q4", unanswered)])];
        let scores = [ability_score(None)];
        let written = compute(&scores, &attempts, None, &[(None, None)]).expect("computed");
        let wrong = estimates::ability(&[AnsweredItem {
            discrimination: 1.0,
            difficulty: 0.0,
            correct: false,
        }]);
        assert_eq!(
            values(&written),
            some(&[Scale::from(&ability_score(None)).at(wrong)])
        );
    }

    // platform/cohort-scoring#Item without its parameters
    #[test]
    fn an_item_without_a_value_for_a_parameter_is_refused_naming_it() {
        let missing =
            json!({ "IRT_A": float(1.0), "IRT_B": { "base": null }, "SCORE": float(1.0) });
        let attempts = [of_items(&[("q12", missing)])];
        let scores = [ability_score(None)];
        let refused = compute(&scores, &attempts, None, &[(None, None)])
            .expect_err("the computation is refused");
        assert_eq!(refused.refusal, Refusal::ItemParametersMissing);
        assert_eq!(refused.item.as_deref(), Some("q12"));
    }
}
