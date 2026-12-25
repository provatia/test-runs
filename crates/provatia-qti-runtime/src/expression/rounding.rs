//! Rounding to a number of significant figures or decimal places, as
//! `qti-round-to` and `qti-equal-rounded` round.

use provatia_qti::expression::RoundingMode;

/// How a number is rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rounding {
    mode: RoundingMode,
    figures: i64,
}

impl Rounding {
    /// Rounding to `figures` of `mode`, or `None` when `figures` is not a
    /// count the mode takes: at least 1 significant figure, or at least 0
    /// decimal places (QTI 3.0.1 information model, section 5.47.2).
    pub(crate) fn new(mode: RoundingMode, figures: i64) -> Option<Self> {
        let least = match mode {
            RoundingMode::SignificantFigures => 1,
            RoundingMode::DecimalPlaces => 0,
        };
        (figures >= least).then_some(Self { mode, figures })
    }

    /// `value` rounded (section 2.11.3.43): the digits right of the last
    /// one kept are dropped, and the last kept is raised by 1 when the
    /// first dropped, the deciding digit, is 5 or more. The digits are
    /// those of the shortest decimal that reads back as `value`. An infinity
    /// rounds to itself, and NaN, and a value whose last digit kept rises
    /// beyond the floats, to `None` (interpretation INT-033).
    pub(crate) fn round(self, value: f64) -> Option<f64> {
        if value.is_nan() {
            return None;
        }
        if value.is_infinite() || value == 0.0 {
            return Some(value);
        }
        // The magnitude is d₁.d₂d₃… × 10^exponent, of at most 17 digits.
        let scientific = format!("{:e}", value.abs());
        let (mantissa, exponent) = scientific.split_once('e')?;
        let digits = mantissa.replace('.', "");
        let exponent: i64 = exponent.parse().ok()?;
        let kept = match self.mode {
            RoundingMode::SignificantFigures => self.figures,
            RoundingMode::DecimalPlaces => exponent.saturating_add(1).saturating_add(self.figures),
        };
        let Ok(kept_digits) = usize::try_from(kept) else {
            return Some(0.0_f64.copysign(value));
        };
        let Some(dropped) = digits.len().checked_sub(kept_digits) else {
            return Some(value);
        };
        // Half of the last digit kept is 5 in the place of the deciding one.
        let unit = 10_u64.checked_pow(u32::try_from(dropped).ok()?)?;
        let rounded = (digits.parse::<u64>().ok()? + unit / 2) / unit;
        let scale = exponent + 1 - kept;
        let magnitude: f64 = format!("{rounded}e{scale}").parse().ok()?;
        magnitude.is_finite().then(|| magnitude.copysign(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test of interpretation INT-051 of the conformance suite.
    #[test]
    fn rounding_follows_the_deciding_digit_of_the_examples() {
        let figures = |count| {
            Rounding::new(RoundingMode::SignificantFigures, count).expect("the count is taken")
        };
        let places =
            |count| Rounding::new(RoundingMode::DecimalPlaces, count).expect("the count is taken");
        // QTI 3.0.1 information model, section 5.47.2.
        assert_eq!(figures(3).round(3.175), Some(3.18));
        assert_eq!(figures(3).round(3.183), Some(3.18));
        assert_eq!(figures(3).round(3.1749), Some(3.17));
        assert_eq!(places(2).round(1.68572), Some(1.69));
        assert_eq!(places(2).round(1.68432), Some(1.68));
        assert_eq!(places(2).round(-1.68572), Some(-1.69));
        assert_eq!(figures(1).round(96.0), Some(100.0));
        assert_eq!(places(0).round(0.4), Some(0.0));
        assert_eq!(places(1).round(0.004), Some(0.0));
        assert_eq!(places(1).round(0.05), Some(0.1));
        assert_eq!(figures(2).round(f64::INFINITY), Some(f64::INFINITY));
        assert_eq!(figures(2).round(f64::NAN), None);
        assert_eq!(figures(1).round(f64::MAX), None);
        assert_eq!(figures(1).round(1.2e308), Some(1e308));
    }

    #[test]
    fn a_count_of_figures_the_mode_does_not_take_is_refused() {
        assert_eq!(Rounding::new(RoundingMode::SignificantFigures, 0), None);
        assert_eq!(Rounding::new(RoundingMode::DecimalPlaces, -1), None);
        assert!(Rounding::new(RoundingMode::DecimalPlaces, 0).is_some());
    }
}
