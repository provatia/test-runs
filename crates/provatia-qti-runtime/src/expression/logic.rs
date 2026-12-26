//! The logical and comparison operators, with QTI's NULL semantics.

use std::cmp::Ordering;

use provatia_qti::expression::{Equal, ToleranceMode, ToleranceValue};
use provatia_qti::{Identifier, Single, VariableValue, decimal};

use super::number::Number;
use super::rounding::Rounding;
use super::{Parameter, Scope, Variables, boolean, parameter};
use crate::unsupported::ItemSupportError;

/// `qti-and` or `qti-or`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Connective {
    /// `qti-and`: true when every operand is.
    And,
    /// `qti-or`: true when any operand is.
    Or,
}

impl Connective {
    /// The connective of `operands` (QTI 3.0.1 information model, sections
    /// 2.11.3.10 and 2.11.3.15): decided by the first operand that decides
    /// it, false for `and` and true for `or`, and otherwise NULL when an
    /// operand is NULL or not a single boolean.
    pub(crate) fn apply(self, operands: impl Iterator<Item = VariableValue>) -> VariableValue {
        let deciding = self == Connective::Or;
        let mut undecided = false;
        for operand in operands {
            match truth(&operand) {
                Some(value) if value == deciding => return boolean(deciding),
                Some(_) => {}
                None => undecided = true,
            }
        }
        if undecided {
            VariableValue::Null
        } else {
            boolean(!deciding)
        }
    }
}

/// A comparison of two single numbers or of two single durations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    /// `qti-gt`.
    Greater,
    /// `qti-gte`.
    GreaterOrEqual,
    /// `qti-lt`.
    Less,
    /// `qti-lte`.
    LessOrEqual,
    /// `qti-duration-gte`.
    DurationGreaterOrEqual,
    /// `qti-duration-lt`.
    DurationLess,
}

impl Comparison {
    /// The comparison of `first` with `second` (sections 2.11.3.20 to
    /// 2.11.3.23, 2.11.3.26, and 2.11.3.27): NULL when either is NULL or
    /// not a single value of the base type the comparison takes.
    pub(crate) fn apply(self, first: &VariableValue, second: &VariableValue) -> VariableValue {
        let ordering = match self {
            Comparison::DurationGreaterOrEqual | Comparison::DurationLess => {
                match (first, second) {
                    (
                        VariableValue::Single(Single::Duration(x)),
                        VariableValue::Single(Single::Duration(y)),
                    ) => x.partial_cmp(y),
                    _ => return VariableValue::Null,
                }
            }
            _ => {
                let (Some(x), Some(y)) = (Number::of(first), Number::of(second)) else {
                    return VariableValue::Null;
                };
                x.compare(y)
            }
        };
        // A comparison with NaN is false, as each ordering below is.
        boolean(ordering.is_some_and(|ordering| match self {
            Comparison::Greater => ordering == Ordering::Greater,
            Comparison::GreaterOrEqual | Comparison::DurationGreaterOrEqual => {
                ordering != Ordering::Less
            }
            Comparison::Less | Comparison::DurationLess => ordering == Ordering::Less,
            Comparison::LessOrEqual => ordering != Ordering::Greater,
        }))
    }
}

/// How `qti-equal` compares two numbers: exactly, or within a range around
/// the first, whose tolerances are `T`: numbers, or the parameters that give
/// them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tolerance<T> {
    /// `exact`.
    Exact,
    /// `absolute`: from `x - lower` to `x + upper`.
    Absolute(Range<T>),
    /// `relative`: from `x (1 - lower/100)` to `x (1 + upper/100)`.
    Relative(Range<T>),
}

impl Tolerance<Parameter<f64>> {
    /// The tolerance of `equal`: exact unless it says otherwise, a single
    /// tolerance standing for both ends, and each end included unless it
    /// says otherwise (QTI 3.0.1 information model, section 5.46, and the
    /// XSD's defaults). A tolerance names a template or outcome variable by
    /// an identifier, as any other number of an expression does
    /// (interpretation INT-052).
    pub(super) fn of(equal: &Equal, scope: &impl Scope) -> Result<Self, ItemSupportError> {
        let parameter = |value: &ToleranceValue| match value {
            ToleranceValue::Number(number) => Ok(Parameter::Number(*number.value())),
            ToleranceValue::Text(text) => {
                let identifier = text
                    .parse()
                    .map_err(|_| ItemSupportError::Expression("qti-equal"))?;
                Parameter::variable(identifier, scope)
            }
        };
        let mode = equal.tolerance_mode.unwrap_or(ToleranceMode::Exact);
        let values = equal
            .tolerance
            .as_ref()
            .map_or(&[][..], |tolerance| &tolerance.0[..]);
        let (lower, upper) = match (mode, values) {
            (ToleranceMode::Exact, _) => return Ok(Tolerance::Exact),
            (_, [both]) => (parameter(both)?, parameter(both)?),
            (_, [lower, upper]) => (parameter(lower)?, parameter(upper)?),
            // The binding requires a tolerance of one or two values outside
            // the exact mode.
            _ => return Err(ItemSupportError::Expression("qti-equal")),
        };
        let included =
            |bound: Option<&provatia_qti::Lexical<bool>>| bound.is_none_or(|value| *value.value());
        let range = Range {
            lower,
            upper,
            include_lower: included(equal.include_lower_bound.as_ref()),
            include_upper: included(equal.include_upper_bound.as_ref()),
        };
        Ok(if mode == ToleranceMode::Absolute {
            Tolerance::Absolute(range)
        } else {
            Tolerance::Relative(range)
        })
    }

    /// The variables that the `tolerance` names.
    pub(super) fn variables(&self) -> Vec<&Identifier> {
        match self {
            Tolerance::Exact => vec![],
            Tolerance::Absolute(range) | Tolerance::Relative(range) => {
                parameter::variables([&range.lower, &range.upper])
            }
        }
    }

    /// The tolerance with its parameters' values, or `None` when a variable
    /// holds no number.
    pub(super) fn resolve(&self, variables: &impl Variables) -> Option<Tolerance<f64>> {
        let range = |range: &Range<Parameter<f64>>| {
            Some(Range {
                lower: range.lower.value(variables)?,
                upper: range.upper.value(variables)?,
                include_lower: range.include_lower,
                include_upper: range.include_upper,
            })
        };
        Some(match self {
            Tolerance::Exact => Tolerance::Exact,
            Tolerance::Absolute(absolute) => Tolerance::Absolute(range(absolute)?),
            Tolerance::Relative(relative) => Tolerance::Relative(range(relative)?),
        })
    }
}

impl Tolerance<f64> {
    /// `qti-equal` (sections 2.11.3.3 and 5.46): whether `second` equals
    /// `first`, exactly as [`Number::compare`] compares them, or lies in the
    /// range around it, or NULL when either is NULL or not a single number.
    /// A relative range runs from the lesser of its ends to the greater
    /// (interpretation INT-034).
    pub(crate) fn apply(&self, first: &VariableValue, second: &VariableValue) -> VariableValue {
        let (Some(x), Some(y)) = (Number::of(first), Number::of(second)) else {
            return VariableValue::Null;
        };
        let (range, from, to) = match self {
            Tolerance::Exact => return boolean(x.compare(y) == Some(Ordering::Equal)),
            Tolerance::Absolute(range) => (
                range,
                decimal::difference(x.as_float(), range.lower),
                decimal::sum(&[x.as_float(), range.upper]),
            ),
            Tolerance::Relative(range) => {
                let percent =
                    |percent| decimal::quotient(decimal::product(&[x.as_float(), percent]), 100.0);
                (
                    range,
                    percent(decimal::difference(100.0, range.lower)),
                    percent(decimal::sum(&[100.0, range.upper])),
                )
            }
        };
        let y = y.as_float();
        let (low, high) = if from <= to { (from, to) } else { (to, from) };
        let above = if range.include_lower {
            y >= low
        } else {
            y > low
        };
        let below = if range.include_upper {
            y <= high
        } else {
            y < high
        };
        boolean(above && below)
    }
}

/// The tolerances of a range and whether each end belongs to it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Range<T> {
    pub(crate) lower: T,
    pub(crate) upper: T,
    pub(crate) include_lower: bool,
    pub(crate) include_upper: bool,
}

/// `qti-not` (section 2.11.3.35).
pub(crate) fn not(operand: &VariableValue) -> VariableValue {
    truth(operand).map_or(VariableValue::Null, |value| boolean(!value))
}

/// `qti-any-n` (section 2.11.3.1): true when from `min` to `max` of
/// `operands` are true whatever the NULL operands are, false when that
/// cannot hold whatever they are, and NULL otherwise, or when `min` or
/// `max` is not an integer.
pub(crate) fn any_n(
    min: Option<i64>,
    max: Option<i64>,
    operands: impl Iterator<Item = VariableValue>,
) -> VariableValue {
    let (Some(min), Some(max)) = (min, max) else {
        return VariableValue::Null;
    };
    let (mut trues, mut falses, mut total) = (0_i64, 0_i64, 0_i64);
    for operand in operands {
        total = total.saturating_add(1);
        match truth(&operand) {
            Some(true) => trues = trues.saturating_add(1),
            Some(false) => falses = falses.saturating_add(1),
            None => {}
        }
    }
    // More false than `total - min` leaves fewer than `min` that can be
    // true; `total - min` exceeds every count when it overflows.
    let too_few = total.checked_sub(min).is_some_and(|room| falses > room);
    if too_few || trues > max {
        boolean(false)
    } else if trues >= min && total - falses <= max {
        boolean(true)
    } else {
        VariableValue::Null
    }
}

/// `qti-equal-rounded` (section 2.11.3.4): whether `first` and `second`
/// are equal once rounded as `rounding` says, or NULL when either is NULL
/// or not a single number, or when the number of figures is not one
/// `rounding` takes.
pub(crate) fn equal_rounded(
    rounding: Option<Rounding>,
    first: &VariableValue,
    second: &VariableValue,
) -> VariableValue {
    let (Some(rounding), Some(x), Some(y)) = (rounding, Number::of(first), Number::of(second))
    else {
        return VariableValue::Null;
    };
    match (rounding.round(x.as_float()), rounding.round(y.as_float())) {
        #[expect(clippy::float_cmp, reason = "the rounded numbers are compared exactly")]
        (Some(x), Some(y)) => boolean(x == y),
        _ => VariableValue::Null,
    }
}

/// The truth `value` holds, or `None` when it is NULL or not a single
/// boolean.
fn truth(value: &VariableValue) -> Option<bool> {
    match value {
        VariableValue::Single(Single::Boolean(value)) => Some(*value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::expression::RoundingMode;

    use super::*;

    const NULL: VariableValue = VariableValue::Null;

    fn b(value: bool) -> VariableValue {
        boolean(value)
    }

    fn i(value: i64) -> VariableValue {
        VariableValue::Single(Single::Integer(value))
    }

    fn f(value: f64) -> VariableValue {
        VariableValue::Single(Single::Float(value))
    }

    fn d(seconds: f64) -> VariableValue {
        VariableValue::Single(Single::Duration(seconds))
    }

    #[test]
    fn and_and_or_are_decided_by_any_operand_that_decides_them_and_else_null_beside_null() {
        let cases = [
            (Connective::And, vec![b(true), b(true)], b(true)),
            (Connective::And, vec![b(true), b(false)], b(false)),
            (Connective::And, vec![NULL, b(false)], b(false)),
            (Connective::And, vec![b(true), NULL], NULL),
            (Connective::And, vec![b(true), i(1)], NULL),
            (Connective::Or, vec![b(false), b(false)], b(false)),
            (Connective::Or, vec![NULL, b(true)], b(true)),
            (Connective::Or, vec![b(false), NULL], NULL),
        ];
        for (connective, operands, result) in cases {
            assert_eq!(
                connective.apply(operands.clone().into_iter()),
                result,
                "{connective:?} {operands:?}"
            );
        }
        assert_eq!(not(&b(true)), b(false));
        assert_eq!(not(&NULL), NULL);
    }

    #[test]
    fn any_n_follows_the_examples_of_the_information_model() {
        // QTI 3.0.1 information model, section 2.11.3.1: min 3, max 4.
        let cases = [
            (vec![b(true), b(true), b(false), NULL], NULL),
            (vec![b(true), b(false), b(false), NULL], b(false)),
            (vec![b(true), b(true), b(true), NULL], b(true)),
        ];
        for (operands, result) in cases {
            assert_eq!(
                any_n(Some(3), Some(4), operands.clone().into_iter()),
                result,
                "{operands:?}"
            );
        }
        let one_or_two = [
            (vec![b(true), b(true), b(false)], b(true)),
            (vec![b(true), b(true), b(true)], b(false)),
            (vec![b(true), NULL, NULL], NULL),
        ];
        for (operands, result) in one_or_two {
            assert_eq!(
                any_n(Some(1), Some(2), operands.clone().into_iter()),
                result,
                "{operands:?}"
            );
        }
        assert_eq!(any_n(None, Some(4), std::iter::once(b(true))), NULL);
        assert_eq!(
            any_n(Some(i64::MIN), Some(4), [b(false), b(true)].into_iter()),
            b(true),
            "a minimum below any count is met"
        );
    }

    #[test]
    fn comparisons_compare_numbers_or_durations_and_are_null_beside_null() {
        let cases = [
            (Comparison::Greater, i(3), f(2.5), b(true)),
            (Comparison::Greater, i(3), i(3), b(false)),
            (Comparison::Greater, NULL, i(3), NULL),
            (
                Comparison::Greater,
                i(9_007_199_254_740_993),
                f(9_007_199_254_740_992.0),
                b(true),
            ),
            (Comparison::Less, f(1e300), i(i64::MAX), b(false)),
            (Comparison::Less, i(i64::MAX), f(2.0_f64.powi(63)), b(true)),
            (Comparison::Less, i(2), f(2.5), b(true)),
            (Comparison::Less, f(-1e300), i(i64::MIN), b(true)),
            (Comparison::GreaterOrEqual, i(3), i(3), b(true)),
            (Comparison::GreaterOrEqual, i(3), NULL, NULL),
            (Comparison::Less, f(f64::NAN), i(3), b(false)),
            (Comparison::LessOrEqual, i(3), i(4), b(true)),
            (Comparison::LessOrEqual, NULL, NULL, NULL),
            (Comparison::Less, NULL, i(4), NULL),
            (Comparison::Less, d(1.0), d(2.0), NULL),
            (Comparison::DurationLess, d(9.9), d(10.0), b(true)),
            (
                Comparison::DurationGreaterOrEqual,
                d(10.0),
                d(10.0),
                b(true),
            ),
            (Comparison::DurationLess, i(1), d(10.0), NULL),
            (Comparison::DurationLess, NULL, d(10.0), NULL),
            (Comparison::DurationGreaterOrEqual, d(10.0), NULL, NULL),
        ];
        for (comparison, first, second, result) in cases {
            assert_eq!(
                comparison.apply(&first, &second),
                result,
                "{comparison:?} {first:?} {second:?}"
            );
        }
    }

    /// The test of interpretation INT-034 of the conformance suite.
    #[test]
    fn equal_compares_exactly_or_within_a_range_around_the_first_number() {
        let range = |lower, upper, include_lower, include_upper| Range {
            lower,
            upper,
            include_lower,
            include_upper,
        };
        let cases = [
            (Tolerance::Exact, i(2), f(2.0), b(true)),
            (Tolerance::Exact, i(2), NULL, NULL),
            (
                Tolerance::Exact,
                i(9_007_199_254_740_993),
                i(9_007_199_254_740_992),
                b(false),
            ),
            (
                Tolerance::Absolute(range(0.1, 0.2, true, true)),
                f(1.0),
                f(1.2),
                b(true),
            ),
            (
                Tolerance::Absolute(range(0.1, 0.2, true, false)),
                f(1.0),
                f(1.25),
                b(false),
            ),
            (
                Tolerance::Absolute(range(0.5, 0.5, false, true)),
                i(1),
                f(0.5),
                b(false),
            ),
            (
                Tolerance::Absolute(range(0.5, 0.5, false, true)),
                i(1),
                f(0.75),
                b(true),
            ),
            (
                Tolerance::Relative(range(10.0, 20.0, true, true)),
                f(200.0),
                f(239.0),
                b(true),
            ),
            (
                Tolerance::Relative(range(10.0, 20.0, true, true)),
                f(200.0),
                f(181.0),
                b(true),
            ),
            (
                Tolerance::Relative(range(10.0, 20.0, true, true)),
                f(200.0),
                f(179.0),
                b(false),
            ),
            (
                Tolerance::Relative(range(10.0, 10.0, true, true)),
                f(-200.0),
                f(-219.0),
                b(true),
            ),
            (
                Tolerance::Relative(range(10.0, 10.0, true, true)),
                f(-200.0),
                f(-230.0),
                b(false),
            ),
        ];
        for (tolerance, first, second, result) in cases {
            assert_eq!(
                tolerance.apply(&first, &second),
                result,
                "{tolerance:?} {first:?} {second:?}"
            );
        }
    }

    #[test]
    fn equal_rounded_follows_the_examples_of_the_information_model() {
        // QTI 3.0.1 information model, section 5.47.2.
        let figures = Rounding::new(RoundingMode::SignificantFigures, 3);
        let places = Rounding::new(RoundingMode::DecimalPlaces, 2);
        assert_eq!(equal_rounded(figures, &f(3.175), &f(3.183)), b(true));
        assert_eq!(equal_rounded(figures, &f(3.175), &f(3.1749)), b(false));
        assert_eq!(equal_rounded(places, &f(1.68572), &f(1.69)), b(true));
        assert_eq!(equal_rounded(places, &f(1.68572), &f(1.68432)), b(false));
        assert_eq!(equal_rounded(places, &NULL, &f(1.69)), NULL);
        assert_eq!(equal_rounded(None, &f(1.0), &f(1.0)), NULL);
    }
}
