//! The decimal digits of the numbers a float code converts, in the styles f
//! and e of C's `printf`.

use std::cmp::Ordering;

use crate::expression::Number;

/// The case of the letters of a conversion: the exponent's `e`, and the
/// digits above 9.
#[derive(Clone, Copy)]
pub(super) enum Case {
    Lower,
    Upper,
}

/// What a float code writes of a number. An integer keeps its exact digits:
/// converting it to an `f64` would change the digits of a magnitude above
/// 2⁵³.
impl Number {
    /// Whether the conversion starts with a minus sign. A float takes it from
    /// its sign bit, as C writes it for "a negative zero, and … negative
    /// values that round to zero" (footnote 276).
    pub(super) fn is_negative(self) -> bool {
        match self {
            Number::Integer(value) => value < 0,
            Number::Float(value) => value.is_sign_negative(),
        }
    }

    /// The magnitude in style f with `decimals` decimal places, rounded to
    /// nearest with ties to even, as the standard library rounds a float
    /// (the test `an_integer_and_a_float_round_a_tie_alike` shows it).
    pub(super) fn fixed(self, decimals: usize) -> String {
        match self {
            Number::Integer(value) => {
                let mut text = value.unsigned_abs().to_string();
                if decimals > 0 {
                    text.push('.');
                    text.push_str(&"0".repeat(decimals));
                }
                text
            }
            Number::Float(value) => format!("{:.*}", decimals, value.abs()),
        }
    }

    /// The magnitude rounded to `decimals` + 1 significant digits.
    pub(super) fn scientific(self, decimals: usize) -> Option<SignificantDigits> {
        match self {
            Number::Integer(value) => {
                SignificantDigits::of_integer(value.unsigned_abs(), decimals.saturating_add(1))
            }
            Number::Float(value) => {
                let text = format!("{:.*e}", decimals, value.abs());
                let (mantissa, exponent) = text.split_once('e')?;
                Some(SignificantDigits {
                    digits: mantissa.replace('.', ""),
                    exponent: exponent.parse().ok()?,
                })
            }
        }
    }
}

/// A magnitude rounded to a number of significant digits: the digit
/// before the point, the digits after it, and the decimal exponent. Zero
/// has the exponent 0, as C requires of style e.
pub(super) struct SignificantDigits {
    /// ASCII digits, the first nonzero unless the value is zero.
    digits: String,
    pub(super) exponent: i32,
}

impl SignificantDigits {
    /// `value` rounded to `significant` digits, to nearest with ties to even.
    fn of_integer(value: u64, significant: usize) -> Option<SignificantDigits> {
        let length = |value: u64| value.checked_ilog10().unwrap_or(0);
        let dropped = length(value)
            .checked_add(1)?
            .saturating_sub(u32::try_from(significant).unwrap_or(u32::MAX));
        let unit = 10_u64.checked_pow(dropped)?;
        let (kept, rest) = (value / unit, value % unit);
        let up = match rest.cmp(&(unit - rest)) {
            Ordering::Greater => true,
            Ordering::Equal => kept % 2 == 1,
            Ordering::Less => false,
        };
        // Rounding 99 up gives 100, whose last 0 is one digit too many.
        let kept = kept + u64::from(up);
        let mut digits = kept.to_string();
        digits.truncate(significant);
        digits.extend(std::iter::repeat_n('0', significant - digits.len()));
        Some(SignificantDigits {
            digits,
            exponent: i32::try_from(length(kept).checked_add(dropped)?).ok()?,
        })
    }

    /// The value in style e, its trailing zeros removed when `trim`.
    pub(super) fn scientific(
        &self,
        case: Case,
        trim: bool,
        alternative: bool,
        power_form: bool,
    ) -> Option<String> {
        let (integer, fraction) = self.digits.split_at_checked(1)?;
        let mantissa = join(integer, fraction, trim, alternative);
        let exponent = if power_form {
            // Section 7.30.10: with `power-form`, "the form "e+n" is changed
            // to "x 10 to the power n"". The space before x matches the one
            // after it, n is written without the plus sign and the leading
            // zero of C's two-digit exponent, and a negative n keeps its
            // minus sign.
            format!(" x 10 to the power {}", self.exponent)
        } else {
            // C: "The exponent always contains at least two digits, and only
            // as many more digits as necessary to represent the exponent."
            let letter = match case {
                Case::Lower => 'e',
                Case::Upper => 'E',
            };
            let sign = if self.exponent < 0 { '-' } else { '+' };
            format!("{letter}{sign}{:02}", self.exponent.unsigned_abs())
        };
        Some([mantissa, exponent].concat())
    }

    /// The value in style f with every significant digit, its trailing zeros
    /// removed when `trim`. The exponent is below the number of digits.
    pub(super) fn positional(&self, trim: bool, alternative: bool) -> Option<String> {
        if let Ok(exponent) = usize::try_from(self.exponent) {
            let (integer, fraction) = self
                .digits
                .split_at_checked(exponent.saturating_add(1))
                .unwrap_or((&self.digits, ""));
            Some(join(integer, fraction, trim, alternative))
        } else {
            let zeros = usize::try_from(self.exponent.unsigned_abs().saturating_sub(1)).ok()?;
            let fraction = ["0".repeat(zeros), self.digits.clone()].concat();
            Some(join("0", &fraction, trim, alternative))
        }
    }
}

/// `integer` and `fraction` joined by a point, the fraction's trailing zeros
/// removed when `trim`. The point is left out when no fraction remains,
/// unless `alternative`, as C does for the flag `#`.
fn join(integer: &str, fraction: &str, trim: bool, alternative: bool) -> String {
    let fraction = if trim {
        fraction.trim_end_matches('0')
    } else {
        fraction
    };
    if fraction.is_empty() && !alternative {
        integer.to_owned()
    } else {
        [integer, ".", fraction].concat()
    }
}
