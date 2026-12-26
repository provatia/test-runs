//! Arithmetic on floats that stand for decimals.
//!
//! An author writes 0.1, which no binary float holds, so that adding,
//! subtracting, or multiplying the nearest floats can miss the decimal the
//! author expects by a last digit, and a score its threshold. The operations
//! of this module read each operand as the shortest decimal that reads back
//! as it:
//!
//! - Where every operand has at most 12 significant digits, a sum, a
//!   difference, a product, or a quotient is that of the decimals, rounded
//!   once, to the nearest float, unless its exact digits overflow an
//!   [`i128`], as those of four factors of 10 digits do.
//! - An operand of more digits is taken for a rounded result, such as 1 / 3.
//!   The operation, as where digits overflow, is that of the floats, and its
//!   result, as that of a root or a function, is [`settled`].
//!
//! A float holds 15 digits of any decimal. The 3 left tell what an author
//! writes from what a division leaves: 1 / 51 is a float of 15 digits.
//!
//! ```
//! use provatia_qti::decimal;
//!
//! assert_eq!(decimal::difference(1.0, 0.9), 0.1);
//! assert_eq!(decimal::product(&[1.0 / 3.0, 3.0]), 1.0);
//! assert_eq!(decimal::settled(1.1_f64.powi(2)), 1.21);
//! ```

/// The most significant digits of a decimal that is computed exactly, and of
/// one that a rounded result is taken for.
const DIGITS: usize = 12;

/// The significant digits a float holds of any decimal.
const FLOAT_DIGITS: usize = 15;

/// The sum of `values` in any order, 0 for none.
#[must_use]
pub fn sum(values: &[f64]) -> f64 {
    exact_sum(values).unwrap_or_else(|| settled(compensated_sum(&sorted(values))))
}

/// `first` less `second`.
#[must_use]
pub fn difference(first: f64, second: f64) -> f64 {
    sum(&[first, -second])
}

/// The product of `values` in any order, 1 for none.
#[must_use]
pub fn product(values: &[f64]) -> f64 {
    exact_product(values).unwrap_or_else(|| settled(sorted(values).iter().product()))
}

/// `dividend` divided by `divisor`, and for a divisor of 0 what floats give.
#[must_use]
pub fn quotient(dividend: f64, divisor: f64) -> f64 {
    exact_quotient(dividend, divisor).unwrap_or_else(|| settled(dividend / divisor))
}

/// `value`, the result of an operation that floats round, such as a root, or
/// the decimal of at most 12 significant digits that its first 15, rounded,
/// come to: 0.49999999999999994 is 0.5, while 0.3333333333333333 and any whole
/// number stay. A zero loses its sign, which would print 0 times -1 / 3 as -0.
#[must_use]
pub fn settled(value: f64) -> f64 {
    let rounded = format!("{value:.*e}", FLOAT_DIGITS - 1);
    let digits = rounded.split('e').next().map_or(0, |mantissa| {
        let mantissa = mantissa.trim_end_matches('0');
        mantissa.bytes().filter(u8::is_ascii_digit).count()
    });
    if value.is_finite() && value.fract() != 0.0 && digits <= DIGITS {
        rounded.parse().unwrap_or(value)
    } else {
        value + 0.0
    }
}

/// `values` from the least to the greatest, so that one result comes of
/// every order.
fn sorted(values: &[f64]) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

/// The sum of the floats `values`, to which what each addition rounds off is
/// added at the end (Neumaier's summation), so that 27 times 1 / 27 is no
/// further from 1 than two floats are.
fn compensated_sum(values: &[f64]) -> f64 {
    let (mut sum, mut rounded_off) = (0.0_f64, 0.0);
    for &value in values {
        let next = sum + value;
        rounded_off += if sum.abs() >= value.abs() {
            (sum - next) + value
        } else {
            (value - next) + sum
        };
        sum = next;
    }
    if sum.is_finite() {
        sum + rounded_off
    } else {
        sum
    }
}

/// The sum of the decimals of `values`, or `None` when one has too many
/// digits, or they lie too far apart for an [`i128`].
fn exact_sum(values: &[f64]) -> Option<f64> {
    let decimals = decimals(values)?;
    let scale = decimals.iter().map(|decimal| decimal.scale).min();
    let scale = scale.unwrap_or_default();
    let digits = decimals.iter().try_fold(0_i128, |total, decimal| {
        let shift = u32::try_from(decimal.scale - scale).ok()?;
        total.checked_add(decimal.digits.checked_mul(10_i128.checked_pow(shift)?)?)
    })?;
    Decimal { digits, scale }.nearest()
}

/// The product of the decimals of `values`, or `None` as for a sum.
fn exact_product(values: &[f64]) -> Option<f64> {
    let one = Decimal {
        digits: 1,
        scale: 0,
    };
    decimals(values)?
        .into_iter()
        .try_fold(one, |product, decimal| {
            Some(Decimal {
                digits: product.digits.checked_mul(decimal.digits)?,
                scale: product.scale.checked_add(decimal.scale)?,
            })
        })?
        .nearest()
}

/// The quotient of the decimals of two numbers, or `None` when one has too
/// many digits, or the divisor is 0.
fn exact_quotient(dividend: f64, divisor: f64) -> Option<f64> {
    // 12 digits raised by 26 places fit an `i128`. Divided by 12 digits they
    // give at least 15, and what remains gives 26 more: together more than
    // the nearest float depends on.
    const RAISE: i128 = 10_i128.pow(26);
    let (dividend, divisor) = (Decimal::of(dividend)?, Decimal::of(divisor)?);
    let raised = dividend.digits * RAISE;
    let first = raised.checked_div(divisor.digits)?;
    let rest = raised % divisor.digits * RAISE / divisor.digits;
    let scale = dividend.scale - divisor.scale - 2 * 26;
    format!("{first}{:026}e{scale}", rest.abs()).parse().ok()
}

/// The decimals of `values`, or `None` when one has too many digits.
fn decimals(values: &[f64]) -> Option<Vec<Decimal>> {
    values.iter().map(|value| Decimal::of(*value)).collect()
}

/// The decimal `digits` × 10^`scale`.
#[derive(Debug, Clone, Copy)]
struct Decimal {
    digits: i128,
    scale: i32,
}

impl Decimal {
    /// The shortest decimal that reads back as `value`, or `None` when it
    /// has more than [`DIGITS`] or `value` is not finite.
    fn of(value: f64) -> Option<Self> {
        let scientific = format!("{value:e}");
        let (mantissa, exponent) = scientific.split_once('e')?;
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.trim_start_matches('-').len() + fraction.len() > DIGITS {
            return None;
        }
        let places = i32::try_from(fraction.len()).ok()?;
        let exponent: i32 = exponent.parse().ok()?;
        Some(Self {
            digits: format!("{whole}{fraction}").parse().ok()?,
            scale: exponent - places,
        })
    }

    /// The float nearest to it.
    fn nearest(self) -> Option<f64> {
        format!("{}e{}", self.digits, self.scale).parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The float of `thousandths` / 1000, as an author writes it.
    fn thousandths(thousandths: i32) -> f64 {
        format!("{thousandths}e-3").parse().expect("a float")
    }

    /// Whether `result` is the float of the decimal `digits` × 10^`scale`.
    fn is(result: f64, digits: i64, scale: i32) -> bool {
        let decimal: f64 = format!("{digits}e{scale}").parse().expect("a float");
        result.to_bits() == decimal.to_bits()
    }

    /// The test of interpretation INT-119 of the conformance suite.
    #[test]
    fn decimals_as_an_author_writes_them_are_computed_exactly() {
        for a in (-1_000..=1_000).step_by(7) {
            for b in (-1_000..=1_000).step_by(11) {
                let (x, y) = (thousandths(a), thousandths(b));
                let (a, b) = (i64::from(a), i64::from(b));
                assert!(is(sum(&[x, y]), a + b, -3), "{x} + {y}");
                assert!(is(difference(x, y), a - b, -3), "{x} - {y}");
                assert!(is(product(&[x, y]), a * b, -6), "{x} * {y}");
                if b != 0 {
                    // The product divided by either factor is the other.
                    assert!(is(quotient(product(&[x, y]), y), a, -3), "{x} * {y} / {y}");
                }
            }
        }
    }

    #[test]
    fn credits_that_add_up_to_one_give_one_in_any_order() {
        for a in 0..=100 {
            for b in 0..=100 - a {
                let [x, y, z] = [a, b, 100 - a - b].map(|credit| thousandths(credit * 10));
                for order in [
                    [x, y, z],
                    [x, z, y],
                    [y, x, z],
                    [y, z, x],
                    [z, x, y],
                    [z, y, x],
                ] {
                    assert!(is(sum(&order), 1, 0), "{order:?}");
                }
            }
        }
    }

    #[test]
    fn a_number_of_twelve_digits_is_a_decimal_and_one_of_thirteen_a_result() {
        assert!(is(sum(&[0.648_013_645_773, 0.7]), 1_348_013_645_773, -12));
        // The nearest float to the sum of the decimals is another one.
        let (result, decimal) = (0.124_920_000_120_2, 0.1);
        assert_eq!(sum(&[result, decimal]), result + decimal);
        assert_ne!(sum(&[result, decimal]), 0.224_920_000_120_2);
    }

    /// 1 / 51 is a float of 15 digits, and so is 11 / 144.
    #[test]
    fn a_quotient_of_fifteen_digits_is_not_taken_for_a_decimal_as_written() {
        assert_eq!(sum(&[quotient(1.0, 51.0); 51]), 1.0);
        assert_eq!(product(&[quotient(11.0, 144.0), 9.0]), 0.6875);
    }

    /// The parts of a division, which no decimal holds, make the whole.
    #[test]
    fn the_equal_parts_of_a_whole_number_add_up_and_multiply_to_it() {
        for whole in 1..=20_u8 {
            for parts in 1..=200_u8 {
                let part = quotient(f64::from(whole), f64::from(parts));
                let (whole, parts_held) = (f64::from(whole), f64::from(parts));
                assert_eq!(product(&[part, parts_held]), whole, "{whole} / {parts}");
                assert_eq!(sum(&vec![part; parts.into()]), whole, "{whole} / {parts}");
            }
        }
    }

    #[test]
    fn a_quotient_is_the_float_nearest_to_that_of_the_decimals() {
        for (dividend, divisor, tenths) in [
            (1.0, 3.0, (0.1, 0.3)),
            (2.0, 7.0, (0.2, 0.7)),
            (7.0, 9.0, (0.7, 0.9)),
            // Cut after 26 digits, this one would be rounded down.
            (
                783_910_767_874.0,
                999_999_999_987.0,
                (78_391_076_787.4, 99_999_999_998.7),
            ),
        ] {
            // Of two whole numbers a float gives the nearest quotient.
            let nearest: f64 = dividend / divisor;
            let (dividend, divisor) = tenths;
            assert_eq!(quotient(dividend, divisor).to_bits(), nearest.to_bits());
            assert_eq!(quotient(-dividend, divisor).to_bits(), (-nearest).to_bits());
        }
        assert_eq!(quotient(1e-10, 999_999_999_999.0), 1.000_000_000_001e-22);
        assert_eq!(quotient(1.0, 0.0), f64::INFINITY);
        assert!(quotient(0.0, 0.0).is_nan());
    }

    #[test]
    fn a_decimal_of_more_digits_than_a_result_is_taken_for_is_kept() {
        // Exactly, and not 0.99999998.
        assert!(is(
            product(&[0.999_999_99, 0.999_999_99]),
            9_999_999_800_000_001,
            -16
        ));
        assert_eq!(settled(1.0 / 3.0), 1.0 / 3.0);
        assert_eq!(
            sum(&[5_081_047_071_339_601.0, 402.0]),
            5_081_047_071_340_003.0
        );
        assert_eq!(settled(0.999_999_999_999), 0.999_999_999_999);
        assert_eq!(settled(0.499_999_999_999_999_94), 0.5);
        assert_eq!(
            settled(std::f64::consts::PI.sin()),
            std::f64::consts::PI.sin()
        );
    }

    #[test]
    fn a_number_of_any_size_or_none_is_computed_as_floats_do() {
        assert_eq!(sum(&[]).to_bits(), 0.0_f64.to_bits(), "0, and not -0");
        assert_eq!(product(&[]), 1.0);
        assert_eq!(product(&[0.0, -2.0]).to_bits(), 0.0_f64.to_bits());
        assert_eq!(product(&[0.0, -1.0 / 3.0]).to_bits(), 0.0_f64.to_bits());
        assert_eq!(sum(&[1e300, 1e-300]), 1e300);
        assert_eq!(sum(&[1e300, 0.0]), 1e300);
        assert_eq!(sum(&[f64::MAX, f64::MAX]), f64::INFINITY);
        assert_eq!(product(&[1e200, 1e200]), f64::INFINITY);
        assert_eq!(product(&[1e-200, 1e-200]), 0.0);
        assert_eq!(settled(f64::INFINITY), f64::INFINITY);
        assert!(sum(&[1.0, f64::NAN]).is_nan());
        assert!(sum(&[f64::INFINITY, f64::NEG_INFINITY]).is_nan());
    }
}
