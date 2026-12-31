//! Cohort scores beside a second computation of each: the abilities of the
//! R package `catR`, and standardised scores computed with exact fractions.
//! Each file of `computed_scores/` states what computed it.

use provatia_kernel_testing::answer;
use provatia_platform::cohort_scoring::computation::{self, Completed, Items};
use provatia_platform::cohort_scoring::estimates::Scale;
use provatia_platform::id::EntryId;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Deserialize)]
struct Computed<C> {
    cases: Vec<C>,
}

/// The abilities of one pattern of answers.
#[derive(Deserialize)]
struct Pattern {
    name: String,
    a: Vec<f64>,
    b: Vec<f64>,
    x: Vec<u8>,
    theta: f64,
}

/// The standardised scores of one cohort.
#[derive(Deserialize)]
struct Cohort {
    name: String,
    mean: f64,
    standard_deviation: f64,
    /// Each raw score, with how many hold it.
    marks: Vec<(f64, usize)>,
    /// The standardised score of each raw score.
    scores: Vec<f64>,
}

fn float(value: f64) -> Value {
    json!({ "base": { "float": value } })
}

/// The completed attempt of an entry of its own, numbered `number`, whose
/// result awaits `TARGET`.
fn completed(number: usize, test_outcomes: &Value, items: &[Value]) -> Completed {
    let result = answer(
        "AttemptResult",
        json!({
            "attempt": format!("att_{number:06}"), "test_outcomes": test_outcomes,
            "awaiting_scores": ["TARGET"], "items": items,
        }),
    );
    Completed {
        entry: EntryId::from(Uuid::from_u128(number as u128)),
        started_at: OffsetDateTime::UNIX_EPOCH,
        terminated: false,
        result: serde_json::from_value(result).expect("the result reads"),
    }
}

/// The values of the cohort score `score` for `attempts`, whose items give 1 at
/// most, in their order.
fn values(score: &Value, attempts: Vec<Completed>) -> Vec<f64> {
    let scores = [serde_json::from_value(score.clone()).expect("a cohort score")];
    let mut cohort = computation::Cohort::new(&scores, None);
    let mut items = Items::default();
    for completed in attempts {
        let given = completed.result.items.iter();
        let greatest = given.map(|item| ((item.item.clone(), item.scored_version), 1.0));
        items.greatest.extend(greatest);
        cohort.add(completed, &items);
    }
    cohort
        .compute(&[(None, None)], None)
        .expect("the scores are computed")
        .written
        .into_iter()
        .map(|written| written.value.expect("every attempt is covered"))
        .collect()
}

/// Where a wrong answer has an even index, the candidate did not answer,
/// and `SCORE` stays NULL. The search of `catR` ends up to 0.000022 from the
/// mode, as 40 digits give it, and the platform rounds to 4 decimals.
///
/// platform/cohort-scoring#Item presented and not answered
#[test]
fn abilities_agree_with_the_estimates_of_catr() {
    let computed: Computed<Pattern> =
        serde_json::from_str(include_str!("computed_scores/abilities.json"))
            .expect("the abilities read");
    for case in computed.cases {
        let answers = case.a.iter().zip(&case.b).zip(&case.x);
        let items: Vec<Value> = answers
            .enumerate()
            .map(|(index, ((a, b), &correct))| {
                let mut outcomes = json!({ "IRT_A": float(*a), "IRT_B": float(*b) });
                outcomes["SCORE"] = if correct == 0 && index % 2 == 0 {
                    json!({ "base": null })
                } else {
                    float(f64::from(correct))
                };
                json!({ "key": format!("I{index}"), "item": format!("itm_{index}"),
                    "outcomes": outcomes })
            })
            .collect();
        // A deviation of 10,000 keeps the 4 decimals of the ability.
        let score = json!({ "method": "irt_2pl", "discrimination": "IRT_A", "difficulty": "IRT_B",
            "mean": 0, "standard_deviation": 10_000, "target": "TARGET" });
        let ability = values(&score, vec![completed(1, &json!({}), &items)])[0] / 10_000.0;
        assert!(
            (ability - case.theta).abs() < 0.000_073,
            "{}: {ability} is not {}",
            case.name,
            case.theta
        );
    }
}

/// platform/cohort-scoring#Every candidate with the same raw score
#[test]
fn standardised_scores_agree_with_exact_fractions() {
    let computed: Computed<Cohort> =
        serde_json::from_str(include_str!("computed_scores/cohorts.json"))
            .expect("the cohorts read");
    for case in computed.cases {
        let (raw, expected): (Vec<f64>, Vec<f64>) = case
            .marks
            .iter()
            .zip(&case.scores)
            .flat_map(|(&(value, count), &score)| std::iter::repeat_n((value, score), count))
            .unzip();
        let attempts: Vec<Completed> = raw
            .iter()
            .enumerate()
            .map(|(number, &value)| completed(number, &json!({ "RAW": float(value) }), &[]))
            .collect();
        let score = json!({ "method": "standardised", "source": "RAW", "mean": case.mean,
            "standard_deviation": case.standard_deviation, "target": "TARGET" });
        assert_eq!(values(&score, attempts), expected, "{}", case.name);
    }
}

/// Every ability of 4 decimals on scales of up to 2 decimals, beside the
/// same sum in whole numbers.
///
/// platform/cohort-scoring#Half of a hundredth
#[test]
fn a_score_on_a_scale_is_rounded_with_its_halves_away_from_zero() {
    for (mean, deviation) in [
        (0, 1_000),
        (50_000, 10_000),
        (100_000, 15_000),
        (500_000, 50_000),
        (500_000, 100_000),
        (525_500, 68_620),
    ] {
        let scale = Scale {
            mean: f64::from(mean) / 1_000.0,
            standard_deviation: f64::from(deviation) / 1_000.0,
        };
        for ability in -40_000_i32..=40_000 {
            // In units of 0.0000001, of which a hundredth holds 100,000.
            let exact = i64::from(mean) * 10_000 + i64::from(deviation) * i64::from(ability);
            let hundredths = (exact.abs() + 50_000) / 100_000 * exact.signum();
            let expected = format!(
                "{:.2}",
                f64::from(i32::try_from(hundredths).expect("a score")) / 100.0
            );
            let written = scale.at(f64::from(ability) / 10_000.0);
            assert_eq!(
                format!("{written:.2}"),
                expected,
                "an ability of {ability} ten-thousandths on {scale:?}"
            );
        }
    }
}
