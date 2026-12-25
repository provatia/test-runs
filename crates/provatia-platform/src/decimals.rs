//! Scores as the decimals they stand for. A float seldom holds a decimal
//! exactly, and one score computed in two ways can end as two floats, such
//! as 4.2 and 4.199999999999999.
//!
//! What the platform computes from scores, a sum or a difference, it takes
//! from [`provatia_qti::decimal`], as the kernel's engine does, which is
//! exact for the decimals an author wrote. The functions here round what
//! comes of divisions and estimates, whose digits depend on the way there.
//! Two values that the engine finds equal are equal here too, since each
//! function depends on the value alone, and gives 0 for -0.

use serde_json::Value;

/// `value` rounded to 8 decimals, which gives one float to every way of
/// computing one score; 0 for a negative value that rounds to none.
#[must_use]
pub fn settled(value: f64) -> f64 {
    let scaled = value * 1e8;
    if scaled.is_finite() {
        scaled.round() / 1e8 + 0.0
    } else {
        value
    }
}

/// `value` rounded to 2 decimals, halves away from zero, also where the
/// float of a half lies a little below it; 0 for a negative value that
/// rounds to none.
#[must_use]
pub fn hundredths(value: f64) -> f64 {
    settled(value * 100.0).round() / 100.0 + 0.0
}

/// The number that `value` holds, of at most 2 decimals, and 0 for -0.
///
/// # Errors
///
/// Returns what the value must be.
pub fn of_hundredths(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .map(|number| number + 0.0)
        .filter(|number| hundredths(*number).total_cmp(number).is_eq())
        .ok_or_else(|| "must be a number of at most 2 decimals".to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn two_floats_of_one_score_are_one() {
        assert_eq!(settled(4.199_999_999_999_999).to_bits(), 4.2_f64.to_bits());
        assert_eq!(settled(-1e-17).to_bits(), 0.0_f64.to_bits());
        assert_eq!(settled(f64::MAX), f64::MAX);
        assert_ne!(settled(4.2), settled(4.200_000_1));
    }

    #[test]
    fn a_half_that_a_float_holds_low_rounds_away_from_zero() {
        // 2.445 times 100 is the float 244.49999999999997.
        assert_eq!(hundredths(2.445), 2.45);
        assert_eq!(hundredths(-2.445), -2.45);
        assert_eq!(hundredths(2.444_9), 2.44);
        assert_eq!(hundredths(-0.004).to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn a_number_of_2_decimals_is_read_and_minus_0_as_0() {
        assert_eq!(of_hundredths(&json!(-1.25)), Ok(-1.25));
        assert_eq!(
            of_hundredths(&json!(-0.0)).map(f64::to_bits),
            Ok(0.0_f64.to_bits())
        );
        assert!(of_hundredths(&json!(1.255)).is_err());
    }
}
