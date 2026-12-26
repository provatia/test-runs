//! The arithmetic of cohort scores (`specs/platform/cohort-scoring`): a
//! standardised score, and the ability a two-parameter logistic model
//! estimates, each on the scale an examination states.

use provatia_authoring::CohortScore;

use crate::decimals::hundredths;

/// The ability an estimate is sought within, at either end.
const MAX_ABILITY: f64 = 4.0;

/// How close to the most probable ability the search comes before the
/// estimate is rounded to 4 decimals: halving the interval of 8 40 times
/// gives 8 / 2^40, far below the 0.00005 of the rounding.
const HALVINGS: u32 = 40;

/// A scale: the mean and the standard deviation scores are written on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// Its mean.
    pub mean: f64,
    /// Its standard deviation, greater than 0.
    pub standard_deviation: f64,
}

impl From<&CohortScore> for Scale {
    fn from(score: &CohortScore) -> Self {
        Self {
            mean: score.mean,
            standard_deviation: score.standard_deviation,
        }
    }
}

impl Scale {
    /// The value at `deviations` standard deviations from the mean, rounded
    /// to 2 decimals with halves away from zero.
    #[must_use]
    pub fn at(self, deviations: f64) -> f64 {
        hundredths(self.standard_deviation.mul_add(deviations, self.mean))
    }
}

/// The mean of `cohort` and its standard deviation, computed dividing by the
/// number in the cohort; `None` when its scores are equal, as of a cohort of
/// one, or it is empty. The scores are compared, since the mean of equal
/// scores that a float rounds, such as of 0.1, is not always theirs, which
/// leaves a deviation above 0.
pub(crate) fn mean_and_deviation(cohort: &[f64]) -> Option<(f64, f64)> {
    let (first, others) = cohort.split_first()?;
    #[expect(clippy::float_cmp, reason = "only equal scores leave no deviation")]
    let all_equal = others.iter().all(|other| other == first);
    if all_equal {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a cohort holds far fewer than 2^52 attempts"
    )]
    let count = cohort.len() as f64;
    let mean = cohort.iter().sum::<f64>() / count;
    let variance = cohort
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / count;
    let deviation = variance.sqrt();
    (deviation > 0.0).then_some((mean, deviation))
}

/// An item of an ability, with its parameters and whether the attempt
/// answered it correctly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AnsweredItem {
    /// Its discrimination a.
    pub(crate) discrimination: f64,
    /// Its difficulty b.
    pub(crate) difficulty: f64,
    /// Whether it counts as correct.
    pub(crate) correct: bool,
}

/// The ability θ from −4 to 4 that makes greatest the standard normal
/// density at θ times the probability of `items` as answered, each correct
/// with the probability 1 / (1 + e^(−a(θ − b))), rounded to 4 decimals: the
/// mode of the posterior, which is finite where every item is correct or
/// every one wrong.
///
/// The logarithm of that product is concave, the normal's and each item's
/// being so, so its slope, −θ + Σ a(u − P(θ)), falls as θ grows and is 0 at
/// the one greatest value; halving the interval finds where.
pub(crate) fn ability(items: &[AnsweredItem]) -> f64 {
    let slope = |theta: f64| {
        items.iter().fold(-theta, |slope, item| {
            let answered = if item.correct { 1.0 } else { 0.0 };
            let probability =
                1.0 / (1.0 + (-item.discrimination * (theta - item.difficulty)).exp());
            item.discrimination.mul_add(answered - probability, slope)
        })
    };
    let (mut low, mut high) = (-MAX_ABILITY, MAX_ABILITY);
    for _ in 0..HALVINGS {
        let middle = f64::midpoint(low, high);
        if slope(middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    (f64::midpoint(low, high) * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item((discrimination, difficulty): (f64, f64), correct: bool) -> AnsweredItem {
        AnsweredItem {
            discrimination,
            difficulty,
            correct,
        }
    }

    /// The mode of the posterior found as `specs/platform/cohort-scoring`
    /// states it, apart from [`ability`]: the greatest of its logarithm over
    /// the grid from −4 to 4 in steps of 0.0001.
    fn grid_search(items: &[AnsweredItem]) -> f64 {
        let log_posterior = |theta: f64| {
            items.iter().fold(-theta * theta / 2.0, |sum, item| {
                let p = 1.0 / (1.0 + (-item.discrimination * (theta - item.difficulty)).exp());
                sum + if item.correct { p.ln() } else { (1.0 - p).ln() }
            })
        };
        (-40_000..=40_000)
            .map(|step| f64::from(step) / 10_000.0)
            .map(|theta| (theta, log_posterior(theta)))
            .fold((0.0, f64::NEG_INFINITY), |best, next| {
                if next.1 > best.1 { next } else { best }
            })
            .0
    }

    #[test]
    fn abilities_agree_with_a_grid_search_of_the_posterior_mode_on_100_patterns() {
        const PARAMETERS: [(f64, f64); 8] = [
            (0.6, -2.1),
            (1.4, -1.3),
            (0.9, -0.6),
            (2.0, -0.1),
            (1.1, 0.4),
            (0.7, 0.9),
            (1.7, 1.5),
            (1.2, 2.3),
        ];
        // The 100 patterns are those of the numbers 0, 2, 5, 7, ..., each
        // 2.55 after the last and rounded down, read as 8 bits, every
        // pattern of 8 answers but one in 2.55.
        for number in 0..100_u32 {
            let bits = number * 255 / 100;
            let items: Vec<AnsweredItem> = PARAMETERS
                .iter()
                .enumerate()
                .map(|(place, &parameters)| item(parameters, bits >> place & 1 == 1))
                .collect();
            let (estimate, searched) = (ability(&items), grid_search(&items));
            assert!(
                (estimate - searched).abs() < 1e-9,
                "{bits:08b}: {estimate}, searched {searched}"
            );
        }
    }

    // platform/cohort-scoring#Every item correct
    #[test]
    fn every_item_correct_gives_a_finite_ability() {
        let items = [item((1.0, 0.0), true); 3];
        let theta = ability(&items);
        assert_eq!(theta, 0.8797);
        let scale = Scale {
            mean: 500.0,
            standard_deviation: 100.0,
        };
        assert_eq!(scale.at(theta), 587.97);
    }

    #[test]
    fn an_ability_of_no_item_is_the_mode_of_the_prior() {
        assert_eq!(ability(&[]), 0.0);
    }
}
